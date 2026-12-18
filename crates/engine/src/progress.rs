use super::{Result, err};
use std::{
    io::{BufRead, BufReader},
    process::{Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};
use yontu_core::i18n::Message as Msg;
#[derive(Default, Clone)]
pub struct Control {
    cancel: Arc<AtomicBool>,
    notice: Arc<Mutex<String>>,
    status: Arc<Mutex<Option<Progress>>>,
}
#[derive(Clone, Default)]
pub struct Progress {
    pub fraction: Option<f32>,
    pub text: String,
}
pub fn device_message() -> &'static str {
    Msg::Driver.text()
}
impl Control {
    pub fn reset_notice(&self) {
        self.notice.lock().unwrap().clear();
    }
    pub fn notice(&self, msg: &str) {
        eprintln!("{msg}");
        *self.notice.lock().unwrap() = msg.into();
    }
    pub fn message(&self) -> String {
        self.notice.lock().unwrap().clone()
    }

    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
    pub fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }
    pub fn check(&self) -> Result<()> {
        if self.cancelled() {
            Err(Msg::Cancelled.text().into())
        } else {
            Ok(())
        }
    }
    pub fn progress(&self) -> Option<Progress> {
        self.status.lock().unwrap().clone()
    }
    pub fn phase(&self, text: &str) {
        *self.status.lock().unwrap() = Some(Progress {
            fraction: None,
            text: text.into(),
        });
    }
    pub fn execute(
        &self,
        c: &mut Command,
        seconds: Option<f64>,
        pass: u8,
        encoder: &str,
    ) -> Result<()> {
        self.check()?;
        let label = if pass == 0 {
            encoder.to_string()
        } else {
            format!("{encoder} · {pass}/2")
        };
        self.phase(&label);
        let mut child = c
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(err)?;
        let stdout = child.stdout.take().unwrap();
        let stderr = child.stderr.take().unwrap();
        let errors = thread::spawn(move || {
            use std::io::Read;
            let mut tail = Vec::new();
            let mut buf = [0; 8192];
            let mut stream = stderr;
            while let Ok(n) = stream.read(&mut buf) {
                if n == 0 {
                    break;
                }
                tail.extend_from_slice(&buf[..n]);
                if tail.len() > 65536 {
                    tail.drain(..tail.len() - 65536);
                }
            }
            tail
        });
        let state = self.clone();
        let reader = thread::spawn(move || {
            let mut elapsed = 0.;
            let mut last = Instant::now() - Duration::from_secs(1);
            for line in BufReader::new(stdout)
                .lines()
                .map_while(std::result::Result::ok)
            {
                if let Some(us) = line.strip_prefix("out_time_us=") {
                    elapsed = us.parse::<f64>().unwrap_or(0.).max(0.) / 1e6;
                }
                if let Some(speed) = line.strip_prefix("speed=")
                    && last.elapsed() >= Duration::from_millis(250)
                {
                    last = Instant::now();
                    let mut text = format!("{label} · {}", speed.trim());
                    let fraction = seconds.filter(|s| *s > 0.).map(|s| {
                        let remaining = (s - elapsed).max(0.) + if pass == 1 { s } else { 0. };
                        if let Ok(rate) = speed.trim().trim_end_matches('x').parse::<f64>()
                            && rate > 0.
                        {
                            text.push_str(&format!(
                                " · {:.0} {}",
                                remaining / rate,
                                Msg::Remaining.text()
                            ));
                        }
                        let ratio = (elapsed / s).clamp(0., 1.);
                        (if pass == 0 {
                            ratio
                        } else {
                            (ratio + f64::from(pass - 1)) / 2.
                        })
                        .min(0.99) as f32
                    });
                    *state.status.lock().unwrap() = Some(Progress { fraction, text });
                }
            }
        });
        let result = loop {
            if self.cancelled() {
                let _ = child.kill();
                let _ = child.wait();
                break self.check();
            }
            match child.try_wait() {
                Ok(Some(s)) => {
                    break if s.success() {
                        Ok(())
                    } else {
                        Err(Msg::Ffmpeg.text().into())
                    };
                }
                Ok(None) => thread::sleep(Duration::from_millis(50)),
                Err(e) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    break Err(err(e));
                }
            }
        };
        let _ = reader.join();
        let tail = errors.join().unwrap_or_default();
        if result.is_err() && !self.cancelled() && device_error(&String::from_utf8_lossy(&tail)) {
            return Err(device_message().into());
        }
        result
    }
}

fn device_error(log: &str) -> bool {
    let text = log.to_ascii_lowercase();
    ![
        "no space left",
        "permission denied",
        "invalid data",
        "error during demuxing",
        "error submitting packet",
    ]
    .iter()
    .any(|s| text.contains(s))
        && [
            "device lost",
            "device failed",
            "device removed",
            "device_failed",
            "device_lost",
            "driver does not support",
            "no capable devices",
            "failed to initialise vaapi",
            "error initializing an internal mfx session",
            "cuda_error",
            "cuvidcreatedecoder",
            "cannot load libcuda",
            "failed to initialise vaapi connection",
            "no device available for decoder",
            "failed to create a qsv",
            "failed to create amf",
            "cannot load nvcuda",
            "failed to create compression session",
        ]
        .iter()
        .any(|s| text.contains(s))
}
#[test]
fn fallback_reasons() {
    assert!(device_error("MFX_ERR_DEVICE_LOST"));
    assert!(!device_error("device lost: No space left on device"));
    assert!(!device_error("Invalid data found when processing input"));
}
