//! Changes the user asks for on one video: cut, mute and rotate.
use crate::i18n::Message as Msg;

/// The shortest clip a cut may leave, in seconds.
const SHORTEST: f64 = 0.1;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Edit {
    /// First kept second, or `None` for the beginning.
    pub start: Option<f64>,
    /// Last kept second, or `None` for the end.
    pub end: Option<f64>,
    /// Cut without re-encoding. The clip then begins at the keyframe before `start`.
    pub fast: bool,
    pub mute: bool,
    pub turn: Turn,
}
/// Clockwise rotation.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Turn {
    #[default]
    None,
    Right,
    Half,
    Left,
}
impl Turn {
    pub const ALL: [Self; 4] = [Self::None, Self::Right, Self::Half, Self::Left];
    pub fn filter(self) -> Option<&'static str> {
        match self {
            Self::None => None,
            Self::Right => Some("transpose=1"),
            Self::Half => Some("hflip,vflip"),
            Self::Left => Some("transpose=2"),
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::None => Msg::TurnNone,
            Self::Right => Msg::TurnRight,
            Self::Half => Msg::TurnHalf,
            Self::Left => Msg::TurnLeft,
        }
        .text()
    }
}
/// The part of the source to keep. An unknown duration leaves `end` empty.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Range {
    pub start: f64,
    pub end: Option<f64>,
}
impl Range {
    pub fn seconds(self) -> Option<f64> {
        self.end.map(|e| e - self.start)
    }
    /// How many chapters the kept part clearly overlaps.
    pub fn chapters(self, list: &[(f64, f64)]) -> usize {
        let end = self.end.unwrap_or(f64::INFINITY);
        list.iter()
            .filter(|(from, to)| to.min(end) - from.max(self.start) > SHORTEST)
            .count()
    }
}
impl Edit {
    /// The kept part, or `None` when the whole video stays.
    pub fn range(&self, total: Option<f64>) -> Result<Option<Range>, String> {
        let total = total.filter(|t| t.is_finite() && *t > 0.);
        let start = self.start.unwrap_or_default();
        let end = match (self.end, total) {
            (Some(e), Some(t)) => Some(e.min(t)),
            (e, t) => e.or(t),
        };
        let valid = start.is_finite() && start >= 0. && self.end.is_none_or(f64::is_finite);
        if !valid || end.is_some_and(|e| e - start < SHORTEST) {
            return Err(Msg::BadRange.text().into());
        }
        let whole = start == 0. && (self.end.is_none() || total.is_some_and(|t| end == Some(t)));
        Ok((!whole).then_some(Range { start, end }))
    }
    /// A short description such as "00:05 – 00:20 · Muted · 90° right". Empty without changes.
    pub fn summary(&self) -> String {
        let mut parts = Vec::new();
        if self.start.is_some() || self.end.is_some() {
            let end = self.end.map_or(Msg::ClipEnd.text().into(), clock);
            parts.push(format!("{} – {end}", clock(self.start.unwrap_or_default())));
        }
        if self.mute {
            parts.push(Msg::Muted.text().into());
        }
        if self.turn != Turn::None {
            parts.push(self.turn.name().into());
        }
        parts.join(" · ")
    }
}
/// Reads seconds, MM:SS or HH:MM:SS, with optional decimals.
pub fn parse_time(text: &str) -> Option<f64> {
    let text = text.trim().replace(',', ".");
    let parts: Vec<_> = text.split(':').collect();
    if parts.len() > 3 {
        return None;
    }
    let mut total = 0.;
    for (i, part) in parts.iter().enumerate() {
        let last = i + 1 == parts.len();
        let digits = |c: char| c.is_ascii_digit() || (last && c == '.');
        if !part.chars().all(digits) {
            return None;
        }
        let value: f64 = part.parse().ok()?;
        if i > 0 && value >= 60. {
            return None;
        }
        total = total * 60. + value;
    }
    Some(total)
}
/// MM:SS or HH:MM:SS, with milliseconds only when they are needed.
pub fn clock(seconds: f64) -> String {
    let ms = (seconds.max(0.) * 1000.).round() as u64;
    let (h, m, s) = (ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60);
    let mut out = if h > 0 {
        format!("{h:02}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    };
    if !ms.is_multiple_of(1000) {
        out.push_str(&format!(".{:03}", ms % 1000));
    }
    out
}

#[test]
fn times() {
    for (text, seconds) in [
        ("90", 90.),
        ("1:30", 90.),
        (" 01:01:01,5 ", 3661.5),
        ("0.25", 0.25),
        ("75:00", 4500.),
    ] {
        assert_eq!(parse_time(text), Some(seconds), "{text}");
    }
    for text in [
        "", "a", "1:75", "-5", "1:2:3:4", "1.5:00", "inf", "1e3", ":",
    ] {
        assert_eq!(parse_time(text), None, "{text}");
    }
    for seconds in [0., 90., 3661.5, 12.345] {
        assert_eq!(parse_time(&clock(seconds)), Some(seconds));
    }
    assert_eq!(clock(59.9996), "01:00");
}
#[test]
fn ranges() {
    let cut = |start, end| Edit {
        start,
        end,
        ..Default::default()
    };
    assert_eq!(cut(None, None).range(Some(10.)), Ok(None));
    assert_eq!(cut(Some(0.), Some(10.)).range(Some(10.)), Ok(None));
    assert_eq!(cut(Some(0.), Some(99.)).range(Some(10.)), Ok(None));
    let range = cut(Some(2.), Some(99.)).range(Some(10.)).unwrap().unwrap();
    assert_eq!((range.start, range.seconds()), (2., Some(8.)));
    let open = cut(Some(2.), None).range(None).unwrap().unwrap();
    assert_eq!(open.seconds(), None);
    assert!(cut(None, Some(4.)).range(None).unwrap().is_some());
    for (start, end) in [
        (Some(10.), None),
        (Some(5.), Some(5.)),
        (Some(6.), Some(5.)),
        (Some(-1.), None),
        (None, Some(f64::NAN)),
    ] {
        assert!(
            cut(start, end).range(Some(10.)).is_err(),
            "{start:?} {end:?}"
        );
    }
}
