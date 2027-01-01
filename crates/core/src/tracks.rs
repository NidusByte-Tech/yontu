//! Rules for everything besides the main picture and sound: which streams a
//! container can keep, how they are converted, and what would be lost.
use crate::{Target, i18n::Message as Msg};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Audio,
    Subtitle,
    Cover,
    Attachment,
    Video,
    Data,
}
/// A stream other than the main video and the first audio stream.
#[derive(Debug, Clone, PartialEq)]
pub struct Track {
    pub index: usize,
    pub kind: Kind,
    pub codec: String,
    pub language: Option<String>,
    pub channels: Option<u64>,
    /// Stored size when the container reports it, otherwise 0.
    pub bytes: u64,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Keep {
    pub index: usize,
    pub kind: Kind,
    /// Codec expected in the output.
    pub codec: String,
    /// FFmpeg encoder, or `None` to copy.
    pub encoder: Option<&'static str>,
    pub bytes: u64,
}
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Extras {
    pub keep: Vec<Keep>,
    pub lost: Vec<Track>,
    pub keep_chapters: bool,
    pub lost_chapters: usize,
}
impl Extras {
    pub fn new(tracks: &[Track], chapters: usize, target: Target, encode_audio: bool) -> Self {
        let keep_chapters = matches!(
            target.ext,
            "mp4" | "m4v" | "mov" | "mkv" | "webm" | "mp3" | "m4a"
        );
        let mut out = Self {
            keep_chapters,
            lost_chapters: if keep_chapters { 0 } else { chapters },
            ..Default::default()
        };
        for t in tracks {
            // Asking for the sound alone already means leaving the rest behind.
            if target.sound_only() && t.kind != Kind::Audio {
                continue;
            }
            match route(t, target, encode_audio) {
                Some((codec, encoder)) => out.keep.push(Keep {
                    index: t.index,
                    kind: t.kind,
                    codec: codec.into(),
                    encoder,
                    bytes: t.bytes,
                }),
                None => out.lost.push(t.clone()),
            }
        }
        out.keep.sort_by_key(|k| (k.kind, k.index));
        out
    }
    pub fn lossless(&self) -> bool {
        self.lost.is_empty() && self.lost_chapters == 0
    }
    /// One line per kind of lost content, for example "Subtitles: ENG PGS, GER PGS".
    pub fn losses(&self) -> Vec<String> {
        let mut lines: Vec<String> = [
            (Kind::Audio, Msg::LostAudio),
            (Kind::Subtitle, Msg::LostSubtitle),
            (Kind::Cover, Msg::LostCover),
            (Kind::Attachment, Msg::LostAttachment),
            (Kind::Video, Msg::LostVideo),
            (Kind::Data, Msg::LostData),
        ]
        .into_iter()
        .filter_map(|(kind, label)| {
            let names: Vec<_> = self
                .lost
                .iter()
                .filter(|t| t.kind == kind)
                .map(name)
                .collect();
            (!names.is_empty()).then(|| format!("{}: {}", label.text(), names.join(", ")))
        })
        .collect();
        if self.lost_chapters > 0 {
            lines.push(format!(
                "{}: {}",
                Msg::LostChapters.text(),
                self.lost_chapters
            ));
        }
        lines
    }
}
fn name(t: &Track) -> String {
    let codec = match t.codec.as_str() {
        "hdmv_pgs_subtitle" => "PGS".into(),
        "dvd_subtitle" => "VobSub".into(),
        "dvb_subtitle" => "DVB".into(),
        "subrip" => "SRT".into(),
        "" => "?".into(),
        c => c.to_uppercase(),
    };
    match &t.language {
        Some(l) => format!("{} {codec}", l.to_uppercase()),
        None => codec,
    }
}
/// The output codec and encoder for a track, or `None` when the target cannot hold it.
fn route(t: &Track, target: Target, encode_audio: bool) -> Option<(&str, Option<&'static str>)> {
    let codec = t.codec.as_str();
    let copy = Some((codec, None));
    let mov = matches!(target.ext, "mp4" | "m4v" | "mov");
    match t.kind {
        Kind::Audio => {
            if !mov && !matches!(target.ext, "mkv" | "webm" | "ts" | "mts" | "m2ts") {
                None
            } else if codec == target.audio && !encode_audio {
                copy
            } else {
                // Multichannel sound is never downmixed silently.
                matches!(t.channels, Some(1 | 2))
                    .then_some((target.audio, Some(target.audio_encoder())))
            }
        }
        Kind::Subtitle => {
            let text = matches!(
                codec,
                "subrip" | "ass" | "ssa" | "webvtt" | "mov_text" | "text"
            );
            match (target.ext, codec) {
                ("mp4" | "m4v" | "mov", "mov_text") | ("webm", "webvtt") => copy,
                ("mkv", "mov_text" | "text") => Some(("subrip", Some("srt"))),
                (
                    "mkv",
                    "subrip" | "ass" | "ssa" | "webvtt" | "hdmv_pgs_subtitle" | "dvd_subtitle"
                    | "dvb_subtitle",
                ) => copy,
                ("mp4" | "m4v" | "mov", _) if text => Some(("mov_text", Some("mov_text"))),
                ("webm", _) if text => Some(("webvtt", Some("webvtt"))),
                _ => None,
            }
        }
        // Other muxers store the picture as an ordinary video track or drop it.
        Kind::Cover => {
            (target.mux == "mp4" && matches!(codec, "mjpeg" | "png")).then_some((codec, None))
        }
        Kind::Attachment => (target.ext == "mkv").then_some((codec, None)),
        // The MP4 and MOV muxers rebuild the timecode track from the video's metadata.
        Kind::Data => (mov && codec == "tmcd").then_some((codec, None)),
        Kind::Video => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn track(index: usize, kind: Kind, codec: &str, channels: Option<u64>) -> Track {
        Track {
            index,
            kind,
            codec: codec.into(),
            language: Some("eng".into()),
            channels,
            bytes: 0,
        }
    }
    fn target(ext: &str) -> Target {
        *crate::TARGETS.iter().find(|t| t.ext == ext).unwrap()
    }
    #[test]
    fn containers() {
        let film = [
            track(2, Kind::Audio, "opus", Some(2)),
            track(3, Kind::Audio, "ac3", Some(6)),
            track(4, Kind::Subtitle, "subrip", None),
            track(5, Kind::Subtitle, "hdmv_pgs_subtitle", None),
            track(6, Kind::Attachment, "ttf", None),
            track(7, Kind::Cover, "mjpeg", None),
        ];
        let kept = |ext| {
            let e = Extras::new(&film, 2, target(ext), false);
            assert_eq!(e.keep.len() + e.lost.len(), film.len());
            e.keep.iter().map(|k| k.index).collect::<Vec<_>>()
        };
        assert_eq!(kept("mp4"), [2, 4, 7]);
        assert_eq!(kept("mov"), [2, 4]);
        assert_eq!(kept("mkv"), [2, 4, 5, 6]);
        assert_eq!(kept("webm"), [2, 4]);
        assert_eq!(kept("ts"), [2]);
        assert!(kept("avi").is_empty());
        assert_eq!(Extras::new(&film, 2, target("avi"), false).lost_chapters, 2);
        assert!(Extras::new(&film[..1], 2, target("mkv"), false).lossless());
    }
    #[test]
    fn iphone() {
        let tracks = [
            track(2, Kind::Audio, "", Some(4)),
            track(3, Kind::Data, "mebx", None),
            track(4, Kind::Data, "tmcd", None),
        ];
        let e = Extras::new(&tracks, 0, target("mp4"), false);
        assert_eq!(e.lost.len(), 2);
        assert_eq!(e.losses().len(), 2);
        assert!(e.losses()[1].ends_with("ENG MEBX"));
    }
    #[test]
    fn forced_audio() {
        let tracks = [
            track(2, Kind::Audio, "aac", Some(2)),
            track(3, Kind::Audio, "aac", Some(6)),
        ];
        assert!(Extras::new(&tracks, 0, target("mp4"), false).lossless());
        let e = Extras::new(&tracks, 0, target("mp4"), true);
        assert_eq!(e.keep[0].encoder, Some("aac"));
        assert_eq!(e.lost[0].index, 3);
    }
}
