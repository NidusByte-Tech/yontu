use eframe::egui::Context;
use serde_json::Value;
use std::{
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, Sender},
    thread,
};
use yontu_core::i18n::Message as Msg;
#[derive(Debug)]
pub struct Details {
    pub bytes: u64,
    pub text: String,
    pub summary: String,
    pub media: Box<yontu_core::MediaInfo>,
}
fn fps(v: &Value) -> Option<f64> {
    let (n, d) = v.as_str()?.split_once('/')?;
    let rate = n.parse::<f64>().ok()? / d.parse::<f64>().ok()?;
    (rate.is_finite() && rate > 0.).then_some(rate)
}
fn show(n: Option<&str>) -> String {
    n.filter(|s| !s.is_empty()).unwrap_or("—").to_uppercase()
}
fn describe(j: &Value, bytes: u64) -> Result<Details, String> {
    let streams = j["streams"].as_array().ok_or(Msg::NoStreams.text())?;
    let v = streams
        .iter()
        .find(|s| s["codec_type"] == "video" && s["disposition"]["attached_pic"] != 1)
        .ok_or(Msg::NoVideo.text())?;
    let audio = streams
        .iter()
        .filter(|s| s["codec_type"] == "audio")
        .map(|s| show(s["codec_name"].as_str()))
        .collect::<Vec<_>>();
    let audio = if audio.is_empty() {
        Msg::Silent.text().into()
    } else {
        audio.join(" + ")
    };
    let f = &j["format"];
    let duration = f["duration"]
        .as_str()
        .and_then(|s| s.parse::<f64>().ok())
        .filter(|s| s.is_finite() && *s >= 0.)
        .map(|d| {
            let t = d.round() as u64;
            format!("{:02}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60)
        })
        .unwrap_or("—".into());
    let size = match (v["width"].as_u64(), v["height"].as_u64()) {
        (Some(w), Some(h)) => format!("{w}×{h}"),
        _ => "—".into(),
    };
    let rate = fps(&v["avg_frame_rate"])
        .or_else(|| fps(&v["r_frame_rate"]))
        .map(|n| format!("{n:.2} FPS"))
        .unwrap_or("—".into());
    let container = match f["format_name"].as_str() {
        Some("mov,mp4,m4a,3gp,3g2,mj2") => match f["tags"]["major_brand"].as_str().map(str::trim) {
            Some("qt") => "MOV".into(),
            Some(b) if b.starts_with("3g") => "3GP".into(),
            Some(_) => "MP4".into(),
            None => "MOV/MP4".into(),
        },
        Some("matroska,webm") => "MKV/WebM".into(),
        n => show(n),
    };
    let short_duration = duration.strip_prefix("00:").unwrap_or(&duration);
    let short_size = match size.as_str() {
        "3840×2160" => "4K",
        "1920×1080" => "1080p",
        "1280×720" => "720p",
        other => other,
    };
    let short_rate = rate.replace(".00 FPS", " FPS");
    let mb = bytes as f64 / 1e6;
    let weight = if mb >= 1000. {
        format!("{:.2} GB", mb / 1000.)
    } else if mb >= 1. {
        format!("{mb:.0} MB")
    } else {
        format!("{:.0} KB", mb * 1000.)
    };
    Ok(Details {
        bytes,
        media: yontu_engine::info(j)?.into(),
        summary: format!("{weight} · {short_duration} · {short_size} · {short_rate}"),
        text: format!(
            "{:.2} MB  ·  {duration}  ·  {size}  ·  {rate}  ·  {container}  ·  {} / {audio}",
            bytes as f64 / 1e6,
            show(v["codec_name"].as_str())
        ),
    })
}
fn inspect(p: &Path) -> Result<Details, String> {
    let bytes = p.metadata().map_err(|e| e.to_string())?.len();
    describe(&yontu_engine::probe(p)?, bytes)
}
pub enum Update {
    File(PathBuf),
    Info(u64, Result<Details, String>),
    End,
    Error(String),
}
pub struct Library {
    scan: Sender<Vec<PathBuf>>,
    probe: Sender<(u64, PathBuf)>,
    pub updates: Receiver<Update>,
    pub pending: usize,
    pub warning: Option<String>,
}
fn scan_dir(p: &Path, mut emit: impl FnMut(PathBuf) -> bool) -> std::io::Result<()> {
    for item in std::fs::read_dir(p)? {
        let entry = item?;
        if !entry.file_type()?.is_file() {
            continue;
        }
        let path = entry.path();
        if path.extension().is_some_and(|ext| {
            yontu_core::EXTENSIONS
                .iter()
                .any(|e| ext.eq_ignore_ascii_case(e))
        }) && !emit(path)
        {
            break;
        }
    }
    Ok(())
}
impl Library {
    pub fn new(ctx: Context) -> Self {
        let (tx, updates) = mpsc::sync_channel(32);
        let (scan, inputs) = mpsc::channel::<Vec<PathBuf>>();
        let (probe, requests) = mpsc::channel::<(u64, PathBuf)>();
        let notify = move |event| {
            let ok = tx.send(event).is_ok();
            ctx.request_repaint();
            ok
        };
        let send = notify.clone();
        thread::spawn(move || {
            for paths in inputs {
                for p in paths {
                    let file =
                        |path: PathBuf| send(Update::File(path.canonicalize().unwrap_or(path)));
                    if p.is_dir() {
                        if let Err(e) = scan_dir(&p, file) {
                            send(Update::Error(format!("{} · {e}", Msg::FolderError.text())));
                        }
                    } else if !file(p) {
                        return;
                    }
                }
                if !send(Update::End) {
                    return;
                }
            }
        });
        thread::spawn(move || {
            for (id, path) in requests {
                if !notify(Update::Info(id, inspect(&path))) {
                    return;
                }
            }
        });
        Self {
            scan,
            probe,
            updates,
            pending: 0,
            warning: None,
        }
    }
    pub fn add(&mut self, paths: Vec<PathBuf>) {
        if !paths.is_empty() && self.scan.send(paths).is_ok() {
            self.pending += 1;
            self.warning = None;
        }
    }
    pub fn analyze(&self, id: u64, path: PathBuf) {
        let _ = self.probe.send((id, path));
    }
}
#[test]
fn metadata() {
    let j = serde_json::json!({"format":{"duration":"61.02"},"streams":[{"codec_type":"video","disposition":{"attached_pic":1}},{"codec_type":"video","width":1080,"height":1920,"avg_frame_rate":"30000/1001","codec_name":"h264"}]});
    let details = describe(&j, 123).unwrap();
    for expected in [
        "00:01:01",
        "29.97 FPS",
        "1080×1920",
        "H264",
        Msg::Silent.text(),
    ] {
        assert!(details.text.contains(expected))
    }
    assert!(fps(&serde_json::json!("0/0")).is_none());
}
#[test]
fn flat_scan() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    std::fs::create_dir(p.join("sub")).unwrap();
    for file in ["test.MP4", "sub/deep.mkv", "text.txt"] {
        std::fs::write(p.join(file), []).unwrap();
    }
    let mut found = vec![];
    scan_dir(p, |p| {
        found.push(p);
        true
    })
    .unwrap();
    assert_eq!(found, [p.join("test.MP4")]);
}
