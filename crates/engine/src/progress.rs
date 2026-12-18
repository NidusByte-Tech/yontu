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
#[derive(Default, Clone)]
pub struct Control {
    cancel: Arc<AtomicBool>,
    status: Arc<Mutex<Option<Progress>>>,
}
#[derive(Clone, Default)]
pub struct Progress {
    pub fraction: Option<f32>,
    pub text: String,
}
impl Control {
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
    pub fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }
    pub fn check(&self) -> Result<()> {
        if self.cancelled() {
            Err("İptal edildi".into())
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
        encoder: &'static str,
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
                            text.push_str(&format!(" · {:.0} sn kaldı", remaining / rate));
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
                        Err("FFmpeg işlemi başarısız".into())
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
        let _ = errors.join();
        result
    }
}
