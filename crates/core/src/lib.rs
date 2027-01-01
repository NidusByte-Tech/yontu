pub mod edit;
pub mod i18n;
pub mod tracks;
use crate::i18n::Message as Msg;
use edit::{Edit, Range, Turn};
use std::path::{Path, PathBuf};
use tracks::{Extras, Kind, Track};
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
    pub edit: Edit,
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
    pub audio_seconds: Option<f64>,
    pub tracks: Vec<Track>,
    /// Start and end seconds.
    pub chapters: Vec<(f64, f64)>,
    pub sdr: bool,
    pub seconds: Option<f64>,
    /// Timestamp of the first packet. Transport streams rarely start at zero.
    pub offset: f64,
    /// Frames are stored in a different order than they are shown.
    pub reordered: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Target {
    pub ext: &'static str,
    pub mux: &'static str,
    /// Empty for targets that only hold sound.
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
/// Targets that save only the sound of a video.
pub const SOUNDS: &[Target] = &[
    Target {
        ext: "mp3",
        mux: "mp3",
        video: "",
        audio: "mp3",
    },
    Target {
        ext: "m4a",
        mux: "ipod",
        video: "",
        audio: "aac",
    },
];
#[derive(Debug, PartialEq)]
pub struct Plan {
    pub video: &'static str,
    pub audio: Option<&'static str>,
    pub encode_video: bool,
    pub encode_audio: bool,
    pub extras: Extras,
    /// The part to keep, or `None` for the whole video.
    pub range: Option<Range>,
    /// Cut at the previous keyframe instead of re-encoding.
    pub fast: bool,
    pub turn: Turn,
    /// The user's own changes alter the output.
    pub edited: bool,
}
impl Plan {
    /// Nothing would change: same streams in the same container.
    pub fn already(&self, m: &MediaInfo, source: &Path, target: Target) -> bool {
        !self.edited
            && !self.encode_video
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
    edit: &Edit,
) -> Result<Plan, String> {
    let sound_only = target.sound_only();
    if sound_only && edit.mute {
        return Err(Msg::MuteSound.text().into());
    }
    if sound_only && m.audio.is_none() {
        return Err(Msg::NoSound.text().into());
    }
    let range = edit.range(m.seconds)?;
    let picture = if sound_only {
        m.audio_seconds
    } else {
        m.video_seconds
    };
    if range.is_some_and(|r| picture.is_some_and(|end| r.start >= end)) {
        return Err(Msg::BadRange.text().into());
    }
    let turn = if sound_only { Turn::None } else { edit.turn };
    // Pictures between keyframes cannot be copied, so an exact cut is encoded again.
    let exact = range.is_some() && !edit.fast;
    let copied = !compress && turn == Turn::None;
    let video = if target.ext == "mkv" && m.video == "hevc" && copied && !exact {
        "hevc"
    } else {
        target.video
    };
    let same = copied && (m.video == video || target.ext == "mkv" && m.video == "hevc");
    let encode_video = !sound_only && (exact || !same);
    let audio = m.audio.as_deref().filter(|_| !edit.mute);
    let encode_audio = audio.is_some_and(|a| force_audio || a != target.audio);
    let tracks: Vec<_> = m
        .tracks
        .iter()
        .filter(|t| !(edit.mute && t.kind == Kind::Audio))
        .cloned()
        .collect();
    let chapters = range.map_or(m.chapters.len(), |r| r.chapters(&m.chapters));
    let extras = Extras::new(&tracks, chapters, target, force_audio);
    if copy_only
        && (encode_video || encode_audio || extras.keep.iter().any(|k| k.encoder.is_some()))
    {
        return Err(Msg::NeedEncode.text().into());
    }
    if encode_video && !m.sdr {
        return Err(if same { Msg::HdrCut } else { Msg::Hdr }.text().into());
    }
    let muted = edit.mute && (m.audio.is_some() || tracks.len() < m.tracks.len());
    Ok(Plan {
        video,
        audio: audio.map(|_| target.audio),
        encode_video,
        encode_audio,
        extras,
        range,
        fast: range.is_some() && edit.fast && !encode_video,
        turn,
        edited: range.is_some() || turn != Turn::None || muted,
    })
}
/// What a job would drop. Empty when nothing is lost or the job cannot start anyway.
pub fn losses(
    m: &MediaInfo,
    source: &Path,
    target: Target,
    compress: bool,
    profile: Profile,
    edit: &Edit,
) -> Vec<String> {
    plan(
        m,
        target,
        compress,
        false,
        compress && profile.encodes_audio(),
        edit,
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
        !plan(&m, TARGETS[0], false, true, false, &Edit::default())
            .unwrap()
            .encode_video
    );
    assert!(plan(&m, TARGETS[0], true, false, false, &Edit::default()).is_err());
    m.audio = Some("opus".into());
    let a = plan(&m, TARGETS[0], false, false, false, &Edit::default()).unwrap();
    assert!(a.encode_audio && !a.encode_video);
    assert!(plan(&m, TARGETS[0], false, true, false, &Edit::default()).is_err());
    m.audio = Some("aac".into());
    assert!(plan(&m, TARGETS[0], false, true, true, &Edit::default()).is_err());
}
#[test]
fn edits() {
    let mut m = MediaInfo {
        container: "matroska,webm".into(),
        video: "hevc".into(),
        audio: Some("aac".into()),
        seconds: Some(20.),
        sdr: true,
        chapters: vec![(0., 5.), (5., 20.)],
        ..Default::default()
    };
    let target = |ext| Target::find(ext).unwrap();
    let run = |m: &MediaInfo, ext, edit: Edit| plan(m, target(ext), false, false, false, &edit);
    let none = Edit::default();
    let source = Path::new("a.mkv");
    assert!(
        run(&m, "mkv", none)
            .unwrap()
            .already(&m, source, target("mkv"))
    );
    // Sound can be removed without touching the picture.
    let mute = Edit { mute: true, ..none };
    let p = run(&m, "mkv", mute).unwrap();
    assert!(!p.encode_video && p.audio.is_none() && !p.already(&m, source, target("mkv")));
    // An exact cut is encoded as H.264, a fast one keeps HEVC.
    let cut = Edit {
        start: Some(6.),
        ..none
    };
    let p = run(&m, "mkv", cut).unwrap();
    assert!(p.encode_video && !p.encode_audio && !p.fast && p.video == "h264");
    assert!(plan(&m, target("mkv"), false, true, false, &cut).is_err());
    let fast = Edit { fast: true, ..cut };
    let p = run(&m, "mkv", fast).unwrap();
    assert!(!p.encode_video && p.fast && p.video == "hevc");
    // The picture is encoded for MP4 anyway, so the cut is exact.
    assert!(!run(&m, "mp4", fast).unwrap().fast);
    assert_eq!(run(&m, "avi", cut).unwrap().extras.lost_chapters, 1);
    let turned = Edit {
        turn: Turn::Left,
        ..none
    };
    assert!(run(&m, "mkv", turned).unwrap().encode_video);
    m.sdr = false;
    assert!(run(&m, "mkv", fast).is_ok());
    assert_eq!(run(&m, "mkv", cut), Err(Msg::HdrCut.text().into()));
    assert_eq!(run(&m, "mkv", turned), Err(Msg::Hdr.text().into()));
    // Sound-only targets ignore the picture and do not report it as lost.
    m.tracks = vec![Track {
        index: 2,
        kind: Kind::Subtitle,
        codec: "subrip".into(),
        language: None,
        channels: None,
        bytes: 0,
    }];
    let p = run(&m, "m4a", turned).unwrap();
    assert!(!p.encode_video && !p.encode_audio && p.extras.lossless() && !p.edited);
    assert!(run(&m, "mp3", cut).unwrap().encode_audio);
    assert!(run(&m, "mp3", mute).is_err());
    m.audio = None;
    assert!(run(&m, "mp3", none).is_err());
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
    pub fn find(ext: &str) -> Option<Self> {
        TARGETS.iter().chain(SOUNDS).copied().find(|t| t.ext == ext)
    }
    pub fn sound_only(self) -> bool {
        self.video.is_empty()
    }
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
