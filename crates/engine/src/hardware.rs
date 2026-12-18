use super::{Result, err, verified};
use std::{
    process::{Command, Stdio},
    sync::OnceLock,
    thread,
    time::{Duration, Instant},
};
use yontu_core::Backend;

#[derive(Debug, Clone)]
pub struct Device {
    pub backend: Backend,
    pub encode: bool,
    pub decode: bool,
}
pub(super) fn trial(cmd: &mut Command) -> bool {
    let Ok(mut child) = cmd.stdout(Stdio::null()).stderr(Stdio::null()).spawn() else {
        return false;
    };
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(s)) => return s.success(),
            Ok(None) if start.elapsed() < Duration::from_secs(6) => {
                thread::sleep(Duration::from_millis(30))
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return false;
            }
        }
    }
}
fn scan() -> Result<Vec<Device>> {
    let dir = tempfile::tempdir().map_err(err)?;
    let sample = dir.path().join("sample.mp4");
    let mut generator = verified(false)?;
    if !trial(
        generator
            .args([
                "-nostdin",
                "-n",
                "-f",
                "lavfi",
                "-i",
                "testsrc2=s=640x360:r=25",
                "-frames:v",
                "8",
                "-c:v",
                "libx264",
                "-preset",
                "ultrafast",
            ])
            .arg(&sample),
    ) {
        return Err("Donanım test videosu üretilemedi".into());
    }
    use Backend::*;
    let candidates: &[Backend] = if cfg!(target_os = "macos") {
        &[VideoToolbox]
    } else if cfg!(windows) {
        &[Nvenc, Qsv, Amf]
    } else {
        &[Nvenc, Qsv, Vaapi]
    };
    let mut devices = vec![];
    for &backend in candidates {
        let mut enc = verified(false)?;
        if backend == Vaapi {
            enc.args(["-vaapi_device", "/dev/dri/renderD128"]);
        }
        enc.arg("-i").arg(&sample);
        if backend == Vaapi {
            enc.args(["-vf", "format=nv12,hwupload"]);
        } else {
            enc.args(["-pix_fmt", "nv12"]);
        }
        let encode = trial(enc.args([
            "-frames:v",
            "6",
            "-c:v",
            backend.encoder(),
            "-b:v",
            "1500k",
            "-f",
            "null",
            "-",
        ]));
        let mut dec = verified(false)?;
        let args: &[&str] = match backend {
            Nvenc => &["-c:v", "h264_cuvid"],
            Qsv => &["-c:v", "h264_qsv"],
            Vaapi => &[
                "-hwaccel",
                "vaapi",
                "-hwaccel_device",
                "/dev/dri/renderD128",
            ],
            VideoToolbox => &["-hwaccel", "videotoolbox"],
            _ => &[],
        };
        let decode = !args.is_empty()
            && trial(dec.args(args).arg("-i").arg(&sample).args([
                "-frames:v",
                "6",
                "-f",
                "null",
                "-",
            ]));
        devices.push(Device {
            backend,
            encode,
            decode,
        });
    }
    Ok(devices)
}
pub fn devices() -> Result<Vec<Device>> {
    static CACHE: OnceLock<Result<Vec<Device>>> = OnceLock::new();
    CACHE.get_or_init(scan).clone()
}
pub fn choose(request: Backend) -> Result<Backend> {
    if request == Backend::Cpu {
        return Ok(request);
    }
    let available = devices();
    if request == Backend::Auto {
        return Ok(available
            .unwrap_or_default()
            .into_iter()
            .find(|d| d.encode)
            .map_or(Backend::Cpu, |d| d.backend));
    }
    if available?.iter().any(|d| d.backend == request && d.encode) {
        Ok(request)
    } else {
        Err(format!(
            "{} kullanılamıyor. CPU veya Otomatik seçin.",
            request.name()
        ))
    }
}
