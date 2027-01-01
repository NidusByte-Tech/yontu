mod decoder;
#[cfg(feature = "embedded")]
mod embedded;
#[cfg(windows)]
mod windows;
use yontu_core::Decoder;
use yontu_core::i18n::Message as Msg;
mod hardware;
pub use hardware::{Device, devices};
use yontu_core::{Backend, Rate};
mod progress;
pub use progress::{Control, Progress};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};
use yontu_core::{
    JobSpec, MediaInfo, Plan, Target, plan,
    tracks::{Kind, Track},
};
use yontu_core::{Profile, edit::Range, video_bps};
type Result<T> = std::result::Result<T, String>;
fn err(e: io::Error) -> String {
    e.to_string()
}
include!("digests.rs");
fn check_tool(path: &Path, hash: &str, probe: bool) -> Result<()> {
    #[cfg(windows)]
    return windows::verify(path, hash, probe);
    #[cfg(not(windows))]
    {
        let _ = probe;
        check_digest(&mut fs::File::open(path).map_err(err)?, hash)
    }
}
fn verified(probe: bool) -> Result<Command> {
    let (stem, hash) = if probe {
        ("ffprobe", option_env!("YONTU_FFPROBE_SHA256"))
    } else {
        ("ffmpeg", option_env!("YONTU_FFMPEG_SHA256"))
    };
    let name = format!("{stem}{}", std::env::consts::EXE_SUFFIX);
    let hash = hash
        .or_else(|| {
            cfg!(all(windows, target_arch = "x86_64")).then_some(WINDOWS_X64[usize::from(probe)])
        })
        .ok_or(Msg::Digest.text())?;
    #[cfg(feature = "embedded")]
    let path = embedded::tool(&name, |p| check_tool(p, hash, probe))?;
    #[cfg(not(feature = "embedded"))]
    let path = {
        let path = std::env::current_exe()
            .map_err(err)?
            .with_file_name("bin")
            .join(name);
        check_tool(&path, hash, probe)?;
        path
    };
    let mut c = Command::new(path);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x08000000);
    }
    c.stdin(Stdio::null()).args(["-v", "error"]);
    Ok(c)
}
fn check_digest(file: &mut fs::File, hash: &str) -> Result<()> {
    let mut h = Sha256::new();
    io::copy(file, &mut h).map_err(err)?;
    if !format!("{:x}", h.finalize()).eq_ignore_ascii_case(hash) {
        return Err(Msg::VerifyTool.text().into());
    }
    Ok(())
}
fn wait_interval(child: &std::process::Child, ms: u32) {
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle;
        // SAFETY: the borrowed Child owns the process handle throughout the wait.
        unsafe {
            windows_sys::Win32::System::Threading::WaitForSingleObject(child.as_raw_handle(), ms);
        }
    }
    #[cfg(not(windows))]
    {
        let _ = child;
        thread::sleep(Duration::from_millis(ms.into()));
    }
}
fn tool(probe: bool) -> Result<Command> {
    let mut c = verified(probe)?;
    c.args([
        "-v",
        "error",
        "-protocol_whitelist",
        "file",
        "-format_whitelist",
        "matroska,webm,mov,mp4,m4a,3gp,3g2,mj2,avi,asf,flv,mpeg,mpegts,mp3",
    ]);
    Ok(c)
}
pub fn probe(p: &Path) -> Result<Value> {
    inspect(p, &Control::default())
}
fn inspect(p: &Path, control: &Control) -> Result<Value> {
    ffprobe(
        p,
        control,
        &["-show_format", "-show_streams", "-show_chapters"],
    )
}
fn ffprobe(p: &Path, control: &Control, show: &[&str]) -> Result<Value> {
    control.check()?;
    let p = p.canonicalize().map_err(err)?;
    if !p.is_file() || p.to_string_lossy().starts_with(r"\\?\UNC\") {
        return Err(Msg::Local.text().into());
    }
    let mut child = tool(true)?
        .args(show)
        .args(["-of", "json", "-i"])
        .arg(p)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(err)?;
    let out = child.stdout.take().unwrap();
    let reader = thread::spawn(move || {
        let mut buf = Vec::new();
        out.take(4194305).read_to_end(&mut buf).map_err(err)?;
        Ok::<_, String>(buf)
    });
    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait().map_err(err)? {
            if !status.success() {
                return Err(Msg::BadVideo.text().into());
            }
            break;
        }
        if control.cancelled() || start.elapsed() > Duration::from_secs(20) {
            let _ = child.kill();
            let _ = child.wait();
            control.check()?;
            return Err(Msg::Timeout.text().into());
        }
        wait_interval(&child, 25);
    }
    let buf = reader.join().map_err(|_| Msg::AnalysisFailed.text())??;
    if buf.len() > 4194304 {
        return Err(Msg::Oversize.text().into());
    }
    serde_json::from_slice(&buf).map_err(|e| e.to_string())
}
fn number(v: &Value) -> Option<u64> {
    v.as_u64().or_else(|| v.as_str()?.parse().ok())
}
/// Stream length from the container, or from the Matroska DURATION tag.
fn stream_seconds(s: &Value) -> Option<f64> {
    if let Some(d) = s["duration"].as_str().and_then(|d| d.parse().ok()) {
        return Some(d);
    }
    s["tags"]["DURATION"]
        .as_str()?
        .split(':')
        .try_fold(0., |sum, part| Some(sum * 60. + part.parse::<f64>().ok()?))
}
fn track(s: &Value) -> Track {
    let cover = s["disposition"]["attached_pic"] == 1;
    let kind = match s["codec_type"].as_str() {
        Some("audio") => Kind::Audio,
        Some("subtitle") => Kind::Subtitle,
        Some("attachment") => Kind::Attachment,
        Some("video") if cover => Kind::Cover,
        Some("video") => Kind::Video,
        _ => Kind::Data,
    };
    let codec = s["codec_name"].as_str().filter(|c| *c != "unknown");
    let tag = s["codec_tag_string"]
        .as_str()
        .filter(|t| !t.starts_with('['));
    Track {
        index: number(&s["index"]).unwrap_or_default() as usize,
        kind,
        codec: if kind == Kind::Data {
            tag.or(codec)
        } else {
            codec
        }
        .unwrap_or_default()
        .into(),
        language: s["tags"]["language"]
            .as_str()
            .filter(|l| !l.is_empty() && *l != "und")
            .map(Into::into),
        channels: number(&s["channels"]),
        bytes: s["tags"]
            .as_object()
            .and_then(|t| t.iter().find(|(k, _)| k.starts_with("NUMBER_OF_BYTES")))
            .and_then(|(_, v)| number(v))
            .or_else(|| {
                (kind == Kind::Attachment)
                    .then(|| number(&s["extradata_size"]))
                    .flatten()
            })
            .unwrap_or_default(),
    }
}
/// Shown and decoded times of the last keyframe at or before `start`, from the file's beginning.
fn keyframe(src: &Path, m: &MediaInfo, start: f64, control: &Control) -> Result<(f64, f64)> {
    // An indexed file is read from the keyframe itself.
    let early = if indexed(&m.container) { 0. } else { PREROLL };
    let from = m.offset + (start - early).max(0.);
    let j = ffprobe(
        src,
        control,
        &[
            "-select_streams",
            &m.video_index.to_string(),
            "-show_entries",
            "packet=pts_time,dts_time,flags",
            "-read_intervals",
            &format!("{from:.6}%{:.6}", m.offset + start + ROUNDING),
        ],
    )?;
    let time = |v: &Value| Some((v.as_str()?.parse::<f64>().ok()? - m.offset).max(0.));
    let packets = j["packets"].as_array().map_or(&[][..], Vec::as_slice);
    Ok(packets
        .iter()
        .filter(|p| p["flags"].as_str().is_some_and(|f| f.starts_with('K')))
        .filter_map(|p| {
            let shown = time(&p["pts_time"])?;
            Some((shown, time(&p["dts_time"]).unwrap_or(shown).min(shown)))
        })
        .filter(|(shown, _)| *shown <= start + ROUNDING)
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .unwrap_or_default())
}
pub fn info(j: &Value) -> Result<MediaInfo> {
    let m = streams(j)?;
    if m.video.is_empty() {
        return Err(Msg::NoPicture.text().into());
    }
    Ok(m)
}
/// Like `info`, but also accepts files that only hold sound.
fn streams(j: &Value) -> Result<MediaInfo> {
    let none = Value::Null;
    let streams = j["streams"].as_array().ok_or(Msg::NoStream.text())?;
    let v = streams
        .iter()
        .find(|s| s["codec_type"] == "video" && s["disposition"]["attached_pic"] != 1)
        .unwrap_or(&none);
    let a = streams.iter().find(|s| s["codec_type"] == "audio");
    let second = |v: &Value| v.as_str().and_then(|s| s.parse::<f64>().ok());
    let chapters: Vec<_> = j["chapters"]
        .as_array()
        .map_or(&[][..], Vec::as_slice)
        .iter()
        .map(|c| {
            let time = |key: &str| second(&c[key]).unwrap_or_default();
            (time("start_time"), time("end_time"))
        })
        .collect();
    let index = |s: &Value| number(&s["index"]).unwrap_or_default() as usize;
    Ok(MediaInfo {
        container: j["format"]["format_name"]
            .as_str()
            .unwrap_or_default()
            .into(),
        video: v["codec_name"].as_str().unwrap_or_default().into(),
        video_index: index(v),
        video_seconds: stream_seconds(v),
        audio: a.map(|s| s["codec_name"].as_str().unwrap_or_default().into()),
        audio_index: a.map(index).unwrap_or_default(),
        audio_channels: a.and_then(|s| number(&s["channels"])),
        audio_seconds: a.and_then(stream_seconds),
        reordered: streams
            .iter()
            .any(|s| number(&s["has_b_frames"]).is_some_and(|n| n > 0)),
        offset: second(&j["format"]["start_time"]).unwrap_or_default(),
        tracks: streams
            .iter()
            .filter(|s| !std::ptr::eq(*s, v) && !a.is_some_and(|a| std::ptr::eq(*s, a)))
            .map(track)
            // MP4 and MOV store chapter titles in a text track that is already counted as chapters.
            .filter(|t| !(!chapters.is_empty() && t.kind == Kind::Data && t.codec == "text"))
            .collect(),
        chapters,
        sdr: matches!(
            v["pix_fmt"].as_str(),
            Some("yuv420p" | "yuv422p" | "yuv444p" | "yuvj420p" | "yuvj422p" | "nv12")
        ) && v["tags"]["alpha_mode"].is_null()
            && v["tags"]["ALPHA_MODE"].is_null()
            && matches!(
                v["color_transfer"].as_str(),
                None | Some("bt709" | "smpte170m")
            ),
        seconds: second(&j["format"]["duration"]),
    })
}
pub trait Engine {
    fn run(&self, job: &JobSpec) -> Result<PathBuf>;
}
#[derive(Default)]
pub struct Local(pub Control);
impl Engine for Local {
    fn run(&self, job: &JobSpec) -> Result<PathBuf> {
        self.0.check()?;
        self.0.reset_notice();
        self.0.phase(Msg::Analyze.text());
        let src = job.source.canonicalize().map_err(err)?;
        let input = inspect(&src, &self.0)?;
        let m = info(&input)?;
        let target = job.target;
        let force_audio = job.compress && job.profile.encodes_audio();
        let mut mode = plan(
            &m,
            target,
            job.compress,
            job.copy_only,
            force_audio,
            &job.edit,
        )?;
        if mode.already(&m, &src, target) {
            return Err(format!(
                "{} {}",
                Msg::Already.text(),
                target.ext.to_uppercase()
            ));
        }
        if !mode.extras.lossless() {
            let lost = mode.extras.losses().join("; ");
            if !job.allow_loss {
                return Err(format!("{} · {lost}", Msg::Extra.text()));
            }
            eprintln!("{} · {lost}", Msg::Extra.text());
        }
        let cut = match &mut mode.range {
            Some(range) if mode.fast => {
                let (shown, decoded) = keyframe(&src, &m, range.start, &self.0)?;
                range.start = shown;
                Some(Cut::copied(*range, decoded, &m))
            }
            range => range.map(|r| Cut::exact(r, &m)),
        };
        let extras = &mode.extras.keep;
        let length = mode.range.map_or(m.seconds, Range::seconds);
        let custom = if let Profile::Custom(options) = job.profile {
            if !job.compress {
                return Err(Msg::NeedCompress.text().into());
            }
            options.validate(target)?;
            if options.hevc {
                mode.video = "hevc";
            }
            Some(options)
        } else {
            None
        };
        let mut budget = None;
        if let Profile::Size { mb, strict } = job.profile {
            if !job.compress || !target.size_enabled() {
                return Err(Msg::SizeFormats.text().into());
            }
            let bytes = u64::from(mb) * 1_000_000;
            let tracks = usize::from(mode.audio.is_some())
                + extras.iter().filter(|k| k.kind == Kind::Audio).count();
            let other = extras
                .iter()
                .filter(|k| k.kind != Kind::Audio)
                .map(|k| k.bytes)
                .sum();
            let rate = video_bps(
                bytes,
                length.ok_or(Msg::UnknownDuration.text())?,
                tracks as u64 * 128_000,
                other,
            )
            .filter(|r| *r >= 1000)
            .ok_or(Msg::IncreaseSize.text())?;
            budget = Some((bytes, strict, rate));
        } else if job.profile != Profile::Balanced && target.video != "h264" {
            return Err(Msg::NeedH264.text().into());
        }
        if mode.encode_audio && m.audio_channels.is_none_or(|n| n > 2) {
            return Err(Msg::Multichannel.text().into());
        }
        let requested = custom.map_or(Backend::Cpu, |a| a.backend);
        self.0.phase(Msg::CheckEncoder.text());
        let mut backend = hardware::choose(requested)?;
        let mut decode = if mode.encode_video && job.compress {
            self.0.phase(Msg::CheckDecoder.text());
            decoder::select(job.decoder, backend, &m.video, &src, &self.0)?
        } else {
            Decoder::Cpu
        };
        self.0.check()?;
        if requested == Backend::Auto && backend == Backend::Cpu {
            self.0.notice(Msg::NoGpu.text());
        }
        let dir = job
            .out_dir
            .clone()
            .unwrap_or_else(|| src.with_file_name("YONTU"));
        fs::create_dir_all(&dir).map_err(err)?;
        let dir = dir.canonicalize().map_err(err)?;
        let temp = tempfile::Builder::new()
            .prefix(".yontu-")
            .tempdir_in(&dir)
            .map_err(err)?;
        let part = temp.path().join(format!("video.part.{}", target.ext));
        let mut retry = false;
        let mut cpu_retry = false;
        'encode: loop {
            let encoder = if target.sound_only() && mode.encode_audio {
                target.audio_encoder()
            } else if !mode.encode_video {
                Msg::Copy.text()
            } else {
                match mode.video {
                    "h264" => backend.encoder(),
                    "hevc" => "libx265",
                    "vp9" => "libvpx-vp9",
                    v => v,
                }
            };
            let label = if mode.encode_video {
                format!("{} → {encoder}", decode.name())
            } else {
                encoder.into()
            };
            if job.compress {
                eprintln!(
                    "{}: {} · {}: {encoder}",
                    Msg::Decoder.text(),
                    decode.name(),
                    Msg::Encoder.text()
                );
            }
            for pass in if budget.is_some() { 1..=2 } else { 0..=0 } {
                self.0.check()?;
                let mut c = tool(false)?;
                c.current_dir(temp.path());
                if backend == Backend::Vaapi {
                    c.args(["-vaapi_device", "/dev/dri/renderD128"]);
                }
                if let Some(a) = custom
                    && a.threads > 0
                {
                    c.arg("-threads")
                        .arg(a.threads.to_string())
                        .args(["-filter_threads", "1"]);
                }
                decoder::apply(&mut c, decode, &m.video);
                c.args(["-nostdin", "-nostats", "-progress", "pipe:1", "-n"]);
                if let Some(cut) = &cut {
                    c.args(["-ss", &seconds(cut.seek)]);
                }
                c.arg("-i").arg(&src);
                if let Some(cut) = &cut {
                    c.args(&cut.output);
                }
                if !target.sound_only() {
                    c.arg("-map").arg(format!("0:{}", m.video_index));
                }
                c.args(["-c", "copy"]);
                if pass != 1 {
                    if mode.audio.is_some() {
                        c.arg("-map").arg(format!("0:{}", m.audio_index));
                    }
                    // The muxer writes data tracks itself, so they are not mapped.
                    for k in extras.iter().filter(|k| k.kind != Kind::Data) {
                        c.arg("-map").arg(format!("0:{}", k.index));
                    }
                    c.args([
                        "-map_chapters",
                        if mode.extras.keep_chapters { "0" } else { "-1" },
                    ]);
                    if !m.chapters.is_empty() && matches!(target.mux, "mp4" | "mov") {
                        // Nanosecond chapter times would overflow the QuickTime clock.
                        c.args(["-movie_timescale", "90000"]);
                    }
                }
                if mode.encode_video {
                    c.args(["-c:v:0", encoder, "-fps_mode", "passthrough"]);
                    let mut filters: Vec<String> =
                        mode.turn.filter().map(Into::into).into_iter().collect();
                    if let Some(a) = custom {
                        if a.max_height != 0 {
                            filters.push(format!(r"scale=-2:trunc(min(ih\,{})/2)*2", a.max_height));
                        }
                        if a.fps != 0 {
                            filters.push(format!("fps={}", a.fps));
                        }
                        if a.threads != 0 {
                            c.arg("-threads:v").arg(a.threads.to_string());
                            if a.hevc {
                                c.arg("-x265-params")
                                    .arg(format!("pools={}:frame-threads=1", a.threads));
                            }
                        }
                        match a.rate {
                            Rate::Kbps(k) => {
                                c.arg("-b:v").arg(format!("{k}k"));
                            }
                            Rate::Crf(q) => {
                                c.arg("-crf").arg(q.to_string());
                            }
                        }
                    }
                    if backend == Backend::Vaapi {
                        filters.push("format=nv12,hwupload".into());
                    } else {
                        c.args([
                            "-pix_fmt",
                            if backend == Backend::Cpu {
                                "yuv420p"
                            } else {
                                "nv12"
                            },
                        ]);
                    }
                    if !filters.is_empty() {
                        c.arg("-filter:v:0").arg(filters.join(","));
                    }
                    if custom.is_none() {
                        match mode.video {
                            "h264" => {
                                c.args(["-preset", "medium"]);
                                if let Some((_, _, rate)) = budget {
                                    c.arg("-b:v")
                                        .arg(rate.to_string())
                                        .arg("-pass")
                                        .arg(pass.to_string())
                                        .args(["-passlogfile", "stats", "-fastfirstpass", "0"]);
                                } else {
                                    // Converting promises the original look, so an edit
                                    // may not cost visible quality.
                                    let profile = if job.compress || !mode.edited {
                                        job.profile
                                    } else {
                                        Profile::Quality
                                    };
                                    c.arg("-crf").arg(profile.crf().to_string());
                                }
                            }
                            "vp9" => {
                                c.args(["-crf", "32", "-b:v", "0", "-row-mt", "1"]);
                            }
                            _ => {
                                c.args(["-q:v", "5"]);
                            }
                        }
                    }
                }
                if pass == 1 {
                    c.args(["-an", "-f", "null", "-"]);
                } else {
                    let bitrate = format!(
                        "{}k",
                        custom
                            .map(|a| a.audio_kbps)
                            .filter(|k| *k != 0)
                            .unwrap_or(if target.sound_only() { 192 } else { 128 })
                    );
                    let main = mode
                        .audio
                        .is_some()
                        .then(|| mode.encode_audio.then(|| target.audio_encoder()));
                    let others = extras.iter().filter(|k| k.kind == Kind::Audio);
                    for (i, encoder) in main
                        .into_iter()
                        .chain(others.map(|k| k.encoder))
                        .enumerate()
                    {
                        let Some(encoder) = encoder else { continue };
                        c.arg(format!("-c:a:{i}")).arg(encoder);
                        c.arg(format!("-b:a:{i}")).arg(&bitrate);
                        if matches!(target.audio, "ac3" | "mp2" | "opus") {
                            c.arg(format!("-ar:a:{i}")).arg("48000");
                        }
                    }
                    let subtitles = extras.iter().filter(|k| k.kind == Kind::Subtitle);
                    for (i, k) in subtitles.enumerate() {
                        if let Some(encoder) = k.encoder {
                            c.arg(format!("-c:s:{i}")).arg(encoder);
                        }
                        if let Some(length) = mode.range.and_then(Range::seconds) {
                            // A line shown past the cut would make the file longer.
                            c.arg(format!("-bsf:s:{i}")).arg(format!(
                                r"setts=duration=max(1\,min(DURATION\,{length:.3}/TB-PTS))"
                            ));
                        }
                    }
                    let covers = extras.iter().filter(|k| k.kind == Kind::Cover);
                    for (i, _) in covers.enumerate() {
                        c.arg(format!("-disposition:v:{}", i + 1))
                            .arg("attached_pic");
                    }
                    if matches!(target.ext, "mts" | "m2ts") {
                        c.args(["-mpegts_m2ts_mode", "1"]);
                    }
                    c.args(["-f", target.mux]);
                    c.arg(&part);
                }
                if let Err(e) = self.0.execute(&mut c, length, pass, &label) {
                    self.0.check()?;
                    if e == progress::device_message()
                        && !cpu_retry
                        && (decode != Decoder::Cpu || backend != Backend::Cpu)
                        && (decode == Decoder::Cpu || job.decoder == Decoder::Auto)
                        && (backend == Backend::Cpu || requested == Backend::Auto)
                    {
                        self.0.notice(Msg::Fallback.text());
                        backend = Backend::Cpu;
                        decode = Decoder::Cpu;
                        cpu_retry = true;
                        if part.exists() {
                            fs::remove_file(&part).map_err(err)?;
                        }
                        continue 'encode;
                    }
                    return Err(e);
                }
            }
            self.0.check()?;
            self.0.phase(Msg::Verifying.text());
            let actual = part.metadata().map_err(err)?.len();
            if actual == 0 {
                return Err(Msg::Empty.text().into());
            }
            if let Some((bytes, true, rate)) = budget
                && actual > bytes
            {
                if retry {
                    return Err(Msg::Limit.text().into());
                }
                let duration = length.unwrap();
                let reduced = (rate as f64 - 8. * (actual - bytes) as f64 / duration) * 0.97;
                if reduced < 1000. {
                    return Err(Msg::IncreaseSize.text().into());
                }
                budget = Some((bytes, true, reduced as u64));
                retry = true;
                fs::remove_file(&part).map_err(err)?;
                continue;
            }
            break;
        }
        let check = streams(&inspect(&part, &self.0)?)?;
        self.0.check()?;
        if check.video != mode.video
            || check.audio.as_deref() != mode.audio
            || !kept(&check, &mode, &m.chapters)
            || !same_length(&m, &check, &mode, target)
        {
            return Err(Msg::Verification.text().into());
        }
        for i in 0..10000 {
            let mut name = src.file_stem().ok_or(Msg::NoName.text())?.to_owned();
            if i > 0 {
                name.push(format!(" ({i})"))
            }
            name.push(format!(".{}", target.ext));
            let dest = dir.join(name);
            match fs::hard_link(&part, &dest) {
                Ok(()) => return Ok(plain(dest)),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(err(e)),
            }
        }
        Err(Msg::UnavailableName.text().into())
    }
}
/// Every planned stream and chapter is in the output, and nothing else.
fn kept(out: &MediaInfo, mode: &Plan, chapters: &[(f64, f64)]) -> bool {
    let sorted = |mut list: Vec<(Kind, String)>| {
        list.sort();
        list
    };
    let (data, streams): (Vec<_>, Vec<_>) = out
        .tracks
        .iter()
        .map(|t| (t.kind, t.codec.clone()))
        .partition(|(kind, _)| *kind == Kind::Data);
    let (planned_data, planned): (Vec<_>, Vec<_>) = mode
        .extras
        .keep
        .iter()
        .map(|k| (k.kind, k.codec.clone()))
        .partition(|(kind, _)| *kind == Kind::Data);
    // A timecode tag on the video can add a timecode track the source did not have.
    sorted(streams) == sorted(planned)
        && planned_data.iter().all(|d| data.contains(d))
        && match mode.range {
            _ if !mode.extras.keep_chapters => out.chapters.is_empty(),
            None => out.chapters.len() == chapters.len(),
            // A chapter that only touches the cut may or may not survive.
            Some(r) => (r.chapters(chapters)..=chapters.len()).contains(&out.chapters.len()),
        }
}
/// Dropping a stream that outlasts the picture may shorten the file, but never below the picture.
fn same_length(source: &MediaInfo, out: &MediaInfo, mode: &Plan, target: Target) -> bool {
    let end = mode.range.map_or(source.seconds, |r| r.end);
    let (Some(end), Some(actual)) = (end, out.seconds) else {
        return end.is_none();
    };
    let start = mode.range.map_or(0., |r| r.start);
    let main = if target.sound_only() {
        source.audio_seconds.or(Some(0.))
    } else {
        source
            .video_seconds
            .filter(|_| mode.edited || !mode.extras.lossless())
    };
    let shortest = main.map_or(end, |v| v.min(end)) - start;
    actual >= shortest - 1. && actual <= end - start + 1.
}
/// How FFmpeg reaches the part to keep.
struct Cut {
    seek: f64,
    output: Vec<String>,
}
/// Files without an index are read from this much earlier to be sure of finding a keyframe.
const PREROLL: f64 = 30.;
/// Containers store times in ticks, so nearly equal times count as equal.
const ROUNDING: f64 = 0.001;
fn indexed(container: &str) -> bool {
    !matches!(container, "mpegts" | "mpeg")
}
impl Cut {
    /// Decodes up to the exact start and encodes from there.
    fn exact(range: Range, m: &MediaInfo) -> Self {
        let early = if indexed(&m.container) { 0. } else { PREROLL }.min(range.start);
        let mut output = Vec::new();
        if early > 0. {
            output.extend(["-ss".into(), seconds(early)]);
        }
        output.extend(limit(range.seconds()));
        // Copied packets from before the cut would delay the picture.
        output.extend(["-copypriorss:a", "0", "-copypriorss:s", "0"].map(Into::into));
        Self {
            seek: range.start - early,
            output,
        }
    }
    /// Copies packets from the keyframe that `range` starts at, decoded at `decoded`.
    fn copied(range: Range, decoded: f64, m: &MediaInfo) -> Self {
        let mut from = if indexed(&m.container) {
            range.start + ROUNDING
        } else {
            // Copying begins at the next keyframe, so stop just short of it.
            (decoded - 0.02).max(0.)
        };
        // Except in MP4 and MOV, FFmpeg seeks this much earlier when frames are reordered.
        if m.reordered && !m.container.starts_with("mov") {
            from += 3. / 23.;
        }
        let mut output = limit(range.end.map(|e| e - from));
        output.extend(["-avoid_negative_ts", "make_zero"].map(Into::into));
        if !indexed(&m.container) {
            // Transport streams carry sound well ahead of the picture.
            output.extend(["-copypriorss:a", "0"].map(Into::into));
        }
        Self { seek: from, output }
    }
}
fn limit(length: Option<f64>) -> Vec<String> {
    length.map_or_else(Vec::new, |l| vec!["-t".into(), seconds(l)])
}
fn seconds(value: f64) -> String {
    format!("{value:.6}")
}
/// Removes the Windows verbatim prefix that `canonicalize` adds, so returned
/// paths display normally and work with Explorer. Other platforms are unchanged.
fn plain(path: PathBuf) -> PathBuf {
    #[cfg(windows)]
    if let Some(s) = path.to_str() {
        if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
            return PathBuf::from(format!(r"\\{rest}"));
        }
        if let Some(rest) = s.strip_prefix(r"\\?\")
            && rest.as_bytes().get(1) == Some(&b':')
        {
            return PathBuf::from(rest);
        }
    }
    path
}
#[cfg(windows)]
#[test]
fn plain_paths() {
    assert_eq!(
        plain(r"\\?\C:\a\b.mp4".into()),
        PathBuf::from(r"C:\a\b.mp4")
    );
    assert_eq!(
        plain(r"\\?\UNC\srv\s\b.mp4".into()),
        PathBuf::from(r"\\srv\s\b.mp4")
    );
    assert_eq!(plain(r"C:\a.mp4".into()), PathBuf::from(r"C:\a.mp4"));
    assert_eq!(
        plain(r"\\?\Volume{x}\a".into()),
        PathBuf::from(r"\\?\Volume{x}\a")
    );
}
