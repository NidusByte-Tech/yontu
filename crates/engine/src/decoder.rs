use super::{Control, Result, hardware, tool};
use std::{path::Path, process::Command};
use yontu_core::i18n::Message as Msg;
use yontu_core::{Backend, Decoder};

fn supported(codec: &str) -> bool {
    matches!(codec, "h264" | "hevc" | "vp9" | "av1" | "mpeg2video")
}
pub fn apply(c: &mut Command, d: Decoder, codec: &str) {
    let stem = if codec == "mpeg2video" {
        "mpeg2"
    } else {
        codec
    };
    match d {
        Decoder::Nvdec if matches!(codec, "vp9" | "mpeg2video") => {
            // CUVID can tag NV12 frames as RGB. Native parsing keeps
            // the stream's color metadata while NVDEC decodes the frames.
            c.args(["-hwaccel:v:0", "cuda", "-c:v:0", codec]);
        }
        Decoder::Nvdec => {
            c.arg("-c:v:0").arg(format!("{stem}_cuvid"));
        }
        Decoder::Qsv => {
            c.arg("-c:v:0").arg(format!("{stem}_qsv"));
        }
        Decoder::Vaapi => {
            c.args([
                "-hwaccel",
                "vaapi",
                "-hwaccel_device",
                "/dev/dri/renderD128",
                "-hwaccel_output_format",
                "nv12",
            ]);
        }
        Decoder::VideoToolbox => {
            c.args(["-hwaccel", "videotoolbox", "-hwaccel_output_format", "nv12"]);
        }
        Decoder::Cpu => {}
        Decoder::Auto => unreachable!("decoder must be resolved before launching FFmpeg"),
    }
}
fn candidates(encoder: Backend) -> Vec<Decoder> {
    use Decoder::*;
    if cfg!(target_os = "macos") {
        return vec![VideoToolbox];
    }
    let mut choices = vec![Nvdec, Qsv];
    if cfg!(target_os = "linux") {
        choices.push(Vaapi);
    }
    let preferred = match encoder {
        Backend::Qsv => Qsv,
        Backend::Vaapi => Vaapi,
        _ => Nvdec,
    };
    choices.sort_by_key(|d| *d != preferred);
    choices
}
pub fn select(
    request: Decoder,
    encoder: Backend,
    codec: &str,
    src: &Path,
    control: &Control,
) -> Result<Decoder> {
    use Decoder::*;
    if request == Cpu {
        return Ok(Cpu);
    }
    if supported(codec) {
        let mut choices = candidates(encoder);
        if request != Auto {
            choices.retain(|&d| d == request)
        }
        for d in choices {
            control.check()?;
            let mut c = tool(false)?;
            apply(&mut c, d, codec);
            // Only decode the actual source video. Never infer support from the GPU name.
            if hardware::trial(c.args(["-nostdin", "-xerror", "-i"]).arg(src).args([
                "-map",
                "0:v:0",
                "-an",
                "-frames:v",
                "4",
                "-abort_on",
                "empty_output",
                "-f",
                "null",
                "-",
            ])) {
                return Ok(d);
            }
        }
    }
    if request == Auto {
        Ok(Cpu)
    } else {
        Err(format!(
            "{} · {codec} {}",
            request.name(),
            Msg::CannotDecode.text(),
        ))
    }
}
#[test]
fn video_only_options() {
    for (d, codec, expected) in [
        (Decoder::Nvdec, "hevc", "hevc_cuvid"),
        (Decoder::Qsv, "mpeg2video", "mpeg2_qsv"),
    ] {
        let mut c = Command::new("ffmpeg");
        apply(&mut c, d, codec);
        assert_eq!(c.get_args().collect::<Vec<_>>(), ["-c:v:0", expected]);
    }
    let mut c = Command::new("ffmpeg");
    apply(&mut c, Decoder::Nvdec, "vp9");
    assert_eq!(
        c.get_args().collect::<Vec<_>>(),
        ["-hwaccel:v:0", "cuda", "-c:v:0", "vp9"]
    );
    assert!(!supported("wmv2"));
}
