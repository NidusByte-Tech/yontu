use std::path::PathBuf;
#[derive(Debug, Clone)]
pub struct JobSpec {
    pub source: PathBuf,
    pub out_dir: Option<PathBuf>,
    pub compress: bool,
}
#[derive(Debug, PartialEq)]
pub struct MediaInfo {
    pub video: String,
    pub audio: Option<String>,
    pub extra: bool,
    pub sdr: bool,
    pub seconds: Option<f64>,
}
#[derive(Debug, PartialEq)]
pub enum Plan {
    Copy,
    Balanced,
}
pub fn plan(m: &MediaInfo, compress: bool) -> Result<Plan, String> {
    if m.extra || m.video != "h264" || m.audio.as_deref().is_some_and(|a| a != "aac") {
        return Err("Yalnız tek H.264 görüntü ve isteğe bağlı tek AAC ses destekleniyor".into());
    }
    if compress && !m.sdr {
        return Err("Renk bilgisi veya piksel biçimi sıkıştırmaya uygun değil".into());
    }
    Ok(if compress { Plan::Balanced } else { Plan::Copy })
}
pub fn video_bps(bytes: u64, seconds: f64, audio: u64, other: u64) -> Option<u64> {
    let b = (8.0 * (0.98 * bytes as f64 - other as f64) / seconds - audio as f64).floor();
    (seconds > 0.0 && b >= 1.0 && b.is_finite()).then_some(b as u64)
}
#[test]
fn budget() {
    assert_eq!(video_bps(100_000_000, 600., 128000, 0), Some(1178666));
    assert_eq!(video_bps(100, 0., 0, 0), None);
    assert_eq!(video_bps(100, 1., 1000, 0), None);
}
#[test]
fn preserve() {
    let mut m = MediaInfo {
        video: "h264".into(),
        audio: None,
        extra: false,
        sdr: false,
        seconds: None,
    };
    assert_eq!(plan(&m, false), Ok(Plan::Copy));
    assert!(plan(&m, true).is_err());
    m.extra = true;
    assert!(plan(&m, false).is_err());
}
