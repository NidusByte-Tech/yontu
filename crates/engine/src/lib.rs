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
use yontu_core::{JobSpec, MediaInfo, plan};
use yontu_core::{Profile, video_bps};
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
        "matroska,webm,mov,mp4,m4a,3gp,3g2,mj2,avi,asf,flv,mpeg,mpegts",
    ]);
    Ok(c)
}
pub fn probe(p: &Path) -> Result<Value> {
    inspect(p, &Control::default())
}
fn inspect(p: &Path, control: &Control) -> Result<Value> {
    control.check()?;
    let p = p.canonicalize().map_err(err)?;
    if !p.is_file() || p.to_string_lossy().starts_with(r"\\?\UNC\") {
        return Err(Msg::Local.text().into());
    }
    let mut child = tool(true)?
        .args([
            "-show_format",
            "-show_streams",
            "-show_chapters",
            "-of",
            "json",
            "-i",
        ])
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
fn info(j: &Value) -> Result<MediaInfo> {
    let streams = j["streams"].as_array().ok_or(Msg::NoStream.text())?;
    let v = streams
        .iter()
        .find(|s| s["codec_type"] == "video" && s["disposition"]["attached_pic"] != 1)
        .ok_or(Msg::NoPicture.text())?;
    let a = streams.iter().find(|s| s["codec_type"] == "audio");
    Ok(MediaInfo {
        video: v["codec_name"].as_str().unwrap_or_default().into(),
        audio: a.map(|s| s["codec_name"].as_str().unwrap_or_default().into()),
        extra: streams.len() != 1 + usize::from(a.is_some())
            || j["chapters"].as_array().is_some_and(|c| !c.is_empty()),
        sdr: matches!(
            v["pix_fmt"].as_str(),
            Some("yuv420p" | "yuv422p" | "yuv444p" | "yuvj420p" | "yuvj422p" | "nv12")
        ) && v["tags"]["alpha_mode"].is_null()
            && v["tags"]["ALPHA_MODE"].is_null()
            && matches!(
                v["color_transfer"].as_str(),
                None | Some("bt709" | "smpte170m")
            ),
        seconds: j["format"]["duration"]
            .as_str()
            .and_then(|s| s.parse().ok()),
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
        let mut mode = plan(&m, target, job.compress, job.copy_only)?;
        if !mode.encode_video
            && !mode.encode_audio
            && src
                .extension()
                .is_some_and(|s| s.eq_ignore_ascii_case(target.ext))
            && input["format"]["format_name"]
                .as_str()
                .is_some_and(|f| f.split(',').any(|n| n == target.mux))
        {
            return Err(format!(
                "{} {}",
                Msg::Already.text(),
                target.ext.to_uppercase()
            ));
        }
        let custom = if let Profile::Custom(options) = job.profile {
            if !job.compress {
                return Err(Msg::NeedCompress.text().into());
            }
            options.validate(target)?;
            if options.hevc {
                mode.video = "hevc";
            }
            if options.audio_kbps > 0 && m.audio.is_some() {
                mode.encode_audio = true;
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
            let audio = if m.audio.is_some() { 128000 } else { 0 };
            let rate = video_bps(
                bytes,
                m.seconds.ok_or(Msg::UnknownDuration.text())?,
                audio,
                0,
            )
            .filter(|r| *r >= 1000)
            .ok_or(Msg::IncreaseSize.text())?;
            mode.encode_audio = m.audio.is_some();
            budget = Some((bytes, strict, rate));
        } else if job.profile != Profile::Balanced && target.video != "h264" {
            return Err(Msg::NeedH264.text().into());
        }
        if mode.encode_audio
            && input["streams"]
                .as_array()
                .unwrap()
                .iter()
                .any(|s| s["codec_type"] == "audio" && s["channels"].as_u64().is_none_or(|n| n > 2))
        {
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
            let encoder = if !mode.encode_video {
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
                c.args(["-nostdin", "-nostats", "-progress", "pipe:1", "-n", "-i"])
                    .arg(&src)
                    .args(["-map", "0:v:0", "-c:v", "copy"]);
                if pass != 1 {
                    c.args(["-map", "0:a:0?", "-c:a", "copy"]);
                }
                if mode.encode_video {
                    c.args(["-c:v", encoder, "-fps_mode", "passthrough"]);
                    let mut filters = Vec::new();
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
                        c.arg("-vf").arg(filters.join(","));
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
                                    c.arg("-crf").arg(job.profile.crf().to_string());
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
                    if mode.encode_audio {
                        c.args([
                            "-c:a",
                            match target.audio {
                                "opus" => "libopus",
                                "mp3" => "libmp3lame",
                                a => a,
                            },
                            "-b:a",
                            &format!(
                                "{}k",
                                custom
                                    .map(|a| a.audio_kbps)
                                    .filter(|k| *k != 0)
                                    .unwrap_or(128)
                            ),
                        ]);
                        if matches!(target.audio, "ac3" | "mp2" | "opus") {
                            c.args(["-ar", "48000"]);
                        }
                    }
                    if matches!(target.ext, "mts" | "m2ts") {
                        c.args(["-mpegts_m2ts_mode", "1"]);
                    }
                    c.args(["-f", target.mux]);
                    c.arg(&part);
                }
                if let Err(e) = self.0.execute(&mut c, m.seconds, pass, &label) {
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
                let duration = m.seconds.unwrap();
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
        let check = info(&inspect(&part, &self.0)?)?;
        self.0.check()?;
        if check.video != mode.video
            || check.audio.as_deref() != mode.audio
            || check.extra
            || m.seconds
                .is_some_and(|s| check.seconds.is_none_or(|t| (t - s).abs() > 1.))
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
