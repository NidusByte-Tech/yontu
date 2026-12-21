pub mod i18n;
pub mod tracks;
use crate::i18n::Message as Msg;
use std::path::{Path, PathBuf};
use tracks::{Extras, Track};
#[derive(Debug, Clone)]
pub struct JobSpec {
    pub source: PathBuf,
    pub out_dir: Option<PathBuf>,
    pub compress: bool,
    pub target: Target,
    pub copy_only: bool,
    pub profile: Profile,
    pub decoder: Decoder,
    /// Continue even when some streams or chapters cannot be kept.
    pub allow_loss: bool,
}
#[derive(Debug, Default, PartialEq)]
pub struct MediaInfo {
    /// FFprobe format names, comma separated.
    pub container: String,
    pub video: String,
    pub video_index: usize,
    pub video_seconds: Option<f64>,
    pub audio: Option<String>,
    pub audio_index: usize,
    pub audio_channels: Option<u64>,
    pub tracks: Vec<Track>,
    pub chapters: usize,
    pub sdr: bool,
    pub seconds: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Target {
    pub ext: &'static str,
    pub mux: &'static str,
    pub video: &'static str,
    pub audio: &'static str,
}
macro_rules! profiles{
 ($(($ext:literal,$mux:literal,$v:literal,$a:literal)),+ $(,)?)=>{
 pub const TARGETS:&[Target]=&[$(Target{ext:$ext,mux:$mux,video:$v,audio:$a}),+];
 pub const EXTENSIONS:&[&str]=&[$($ext),+];
 }
}
profiles!(
    ("mp4", "mp4", "h264", "aac"),
    ("mkv", "matroska", "h264", "aac"),
    ("mov", "mov", "h264", "aac"),
    ("avi", "avi", "mpeg4", "mp3"),
    ("webm", "webm", "vp9", "opus"),
    ("wmv", "asf", "wmv2", "wmav2"),
    ("flv", "flv", "h264", "aac"),
    ("mpeg", "mpeg", "mpeg2video", "mp2"),
    ("mpg", "mpeg", "mpeg2video", "mp2"),
    ("m4v", "mp4", "h264", "aac"),
    ("ts", "mpegts", "h264", "aac"),
    ("mts", "mpegts", "h264", "ac3"),
    ("m2ts", "mpegts", "h264", "ac3"),
    ("3gp", "3gp", "h264", "aac"),
);
#[derive(Debug, PartialEq)]
pub struct Plan {
    pub video: &'static str,
    pub audio: Option<&'static str>,
    pub encode_video: bool,
    pub encode_audio: bool,
    pub extras: Extras,
}
impl Plan {
    /// Nothing would change: same streams in the same container.
    pub fn already(&self, m: &MediaInfo, source: &Path, target: Target) -> bool {
        !self.encode_video
            && !self.encode_audio
            && source
                .extension()
                .is_some_and(|s| s.eq_ignore_ascii_case(target.ext))
            && m.container.split(',').any(|n| n == target.mux)
    }
}
pub fn plan(
    m: &MediaInfo,
    target: Target,
    compress: bool,
    copy_only: bool,
    force_audio: bool,
) -> Result<Plan, String> {
    let video = if target.ext == "mkv" && m.video == "hevc" && !compress {
        "hevc"
    } else {
        target.video
    };
    let encode_video = compress || m.video != video;
    let encode_audio = m
        .audio
        .as_deref()
        .is_some_and(|a| force_audio || a != target.audio);
    let extras = Extras::new(&m.tracks, m.chapters, target, force_audio);
    if copy_only
        && (encode_video || encode_audio || extras.keep.iter().any(|k| k.encoder.is_some()))
    {
        return Err(Msg::NeedEncode.text().into());
    }
    if encode_video && !m.sdr {
        return Err(Msg::Hdr.text().into());
    }
    Ok(Plan {
        video,
        audio: m.audio.as_ref().map(|_| target.audio),
        encode_video,
        encode_audio,
        extras,
    })
}
/// What a job would drop. Empty when nothing is lost or the job cannot start anyway.
pub fn losses(
    m: &MediaInfo,
    source: &Path,
    target: Target,
    compress: bool,
    profile: Profile,
) -> Vec<String> {
    plan(
        m,
        target,
        compress,
        false,
        compress && profile.encodes_audio(),
    )
    .ok()
    .filter(|p| !p.already(m, source, target))
    .map(|p| p.extras.losses())
    .unwrap_or_default()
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
        ..Default::default()
    };

    assert!(
        !plan(&m, TARGETS[0], false, true, false)
            .unwrap()
            .encode_video
    );
    assert!(plan(&m, TARGETS[0], true, false, false).is_err());
    m.audio = Some("opus".into());
    let a = plan(&m, TARGETS[0], false, false, false).unwrap();
    assert!(a.encode_audio && !a.encode_video);
    assert!(plan(&m, TARGETS[0], false, true, false).is_err());
    m.audio = Some("aac".into());
    assert!(plan(&m, TARGETS[0], false, true, true).is_err());
}

#[derive(Default, Debug, Copy, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Profile {
    Quality,
    #[default]
    Balanced,
    Small,
    Custom(Advanced),
    Size {
        mb: u32,
        strict: bool,
    },
}
impl Profile {
    /// Profiles that set the audio bitrate cannot copy existing sound.
    pub fn encodes_audio(self) -> bool {
        match self {
            Self::Custom(a) => a.audio_kbps > 0,
            Self::Size { .. } => true,
            _ => false,
        }
    }
    pub fn crf(self) -> u8 {
        match self {
            Self::Quality => 18,
            Self::Small => 28,
            _ => 23,
        }
    }
}
impl Target {
    pub fn audio_encoder(self) -> &'static str {
        match self.audio {
            "opus" => "libopus",
            "mp3" => "libmp3lame",
            a => a,
        }
    }
    pub fn size_enabled(self) -> bool {
        matches!(self.ext, "mp4" | "mkv" | "mov")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum Backend {
    #[default]
    Auto,
    Cpu,
    Nvenc,
    Qsv,
    Amf,
    Vaapi,
    VideoToolbox,
}
impl Backend {
    pub fn encoder(self) -> &'static str {
        match self {
            Self::Nvenc => "h264_nvenc",
            Self::Qsv => "h264_qsv",
            Self::Amf => "h264_amf",
            Self::Vaapi => "h264_vaapi",
            Self::VideoToolbox => "h264_videotoolbox",
            _ => "libx264",
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Auto => Msg::Auto.text(),
            Self::Cpu => "CPU",
            Self::Nvenc => "NVIDIA NVENC",
            Self::Qsv => "Intel QSV",
            Self::Amf => "AMD AMF",
            Self::Vaapi => "VAAPI",
            Self::VideoToolbox => "VideoToolbox",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Rate {
    Crf(u8),
    Kbps(u32),
}
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Advanced {
    pub backend: Backend,
    pub hevc: bool,
    pub rate: Rate,
    pub max_height: u16,
    pub fps: u16,
    pub audio_kbps: u16,
    pub threads: u8,
}
impl Default for Advanced {
    fn default() -> Self {
        Self {
            backend: Backend::Auto,
            hevc: false,
            rate: Rate::Kbps(4000),
            max_height: 0,
            fps: 0,
            audio_kbps: 0,
            threads: 0,
        }
    }
}
impl Advanced {
    pub fn validate(self, target: Target) -> Result<(), String> {
        if target.video != "h264" || (self.hevc && target.ext != "mkv") {
            return Err(Msg::Hevc.text().into());
        }
        if (self.hevc || matches!(self.rate, Rate::Crf(_))) && self.backend != Backend::Cpu {
            return Err(Msg::NeedCpu.text().into());
        }
        if !matches!(self.rate, Rate::Kbps(32..=200000) | Rate::Crf(0..=51))
            || self.max_height > 8640
            || (self.max_height != 0
                && (self.max_height < 16 || !self.max_height.is_multiple_of(2)))
            || self.fps > 240
            || self.threads > 128
            || !matches!(self.audio_kbps, 0 | 32..=320)
        {
            return Err(Msg::Invalid.text().into());
        }
        Ok(())
    }
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Decoder {
    #[default]
    Auto,
    Cpu,
    Nvdec,
    Qsv,
    Vaapi,
    VideoToolbox,
}
impl Decoder {
    pub fn name(self) -> &'static str {
        match self {
            Self::Auto => Msg::Auto.text(),
            Self::Cpu => "CPU",
            Self::Nvdec => "NVIDIA NVDEC",
            Self::Qsv => "Intel QSV",
            Self::Vaapi => "VAAPI",
            Self::VideoToolbox => "VideoToolbox",
        }
    }
}
