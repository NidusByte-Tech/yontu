use clap::{Parser, Subcommand};
use std::path::PathBuf;
use yontu_core::i18n::Message as Msg;
use yontu_engine::{Engine, Local, probe};
#[derive(Parser)]
struct Cli {
    #[arg(long,global=true,value_parser=["tr","en"],default_value="tr")]
    lang: String,
    #[command(subcommand)]
    action: Action,
}
#[derive(Subcommand)]
enum Action {
    Hardware,
    Probe {
        source: PathBuf,
        #[arg(long)]
        json: bool,
    },
    Convert {
        source: PathBuf,
        #[arg(long,default_value="mp4",value_parser=clap::builder::PossibleValuesParser::new(yontu_core::EXTENSIONS.iter().copied()))]
        format: String,
        #[arg(long)]
        copy_only: bool,
        /// Continue even when some streams or chapters cannot be kept
        #[arg(long)]
        allow_loss: bool,
        #[arg(long)]
        out_dir: Option<PathBuf>,
    },
    Compress {
        source: PathBuf,
        #[arg(long,default_value="mp4",value_parser=clap::builder::PossibleValuesParser::new(yontu_core::EXTENSIONS.iter().copied()))]
        format: String,
        #[arg(long,default_value="balanced",value_parser=["balanced","quality","small","custom"],conflicts_with="target_mb")]
        profile: String,
        #[arg(long,value_parser=clap::value_parser!(u32).range(1..))]
        target_mb: Option<u32>,
        #[arg(long, requires = "target_mb")]
        strict_max: bool,
        #[arg(long,default_value="auto",value_parser=["auto","cpu","nvdec","qsv","vaapi","videotoolbox"])]
        decoder: String,
        #[command(flatten)]
        advanced: Options,
        /// Continue even when some streams or chapters cannot be kept
        #[arg(long)]
        allow_loss: bool,
        #[arg(long)]
        out_dir: Option<PathBuf>,
    },
}
use yontu_core::{Advanced, Backend, Profile, Rate};
#[derive(clap::Args)]
struct Options {
    #[arg(long,value_parser=["auto","cpu","nvenc","qsv","amf","vaapi","videotoolbox"])]
    engine: Option<String>,
    #[arg(long,value_parser=["h264","hevc"])]
    codec: Option<String>,
    #[arg(long, conflicts_with = "crf")]
    video_kbps: Option<u32>,
    #[arg(long)]
    crf: Option<u8>,
    #[arg(long)]
    max_height: Option<u16>,
    #[arg(long)]
    fps: Option<u16>,
    #[arg(long)]
    audio_kbps: Option<u16>,
    #[arg(long)]
    threads: Option<u8>,
}
impl Options {
    fn specified(&self) -> bool {
        self.engine.is_some()
            || self.codec.is_some()
            || self.video_kbps.is_some()
            || self.crf.is_some()
            || self.max_height.is_some()
            || self.fps.is_some()
            || self.audio_kbps.is_some()
            || self.threads.is_some()
    }
    fn build(&self) -> Advanced {
        let hevc = self.codec.as_deref() == Some("hevc");
        Advanced {
            backend: match self.engine.as_deref() {
                Some("cpu") => Backend::Cpu,
                Some("nvenc") => Backend::Nvenc,
                Some("qsv") => Backend::Qsv,
                Some("amf") => Backend::Amf,
                Some("vaapi") => Backend::Vaapi,
                Some("videotoolbox") => Backend::VideoToolbox,
                None if self.crf.is_some() || hevc => Backend::Cpu,
                _ => Backend::Auto,
            },
            hevc,
            rate: self
                .crf
                .map_or(Rate::Kbps(self.video_kbps.unwrap_or(4000)), Rate::Crf),
            max_height: self.max_height.unwrap_or(0),
            fps: self.fps.unwrap_or(0),
            audio_kbps: self.audio_kbps.unwrap_or(0),
            threads: self.threads.unwrap_or(0),
        }
    }
}
fn main() {
    let cli = Cli::parse();
    yontu_core::i18n::init(&cli.lang);
    let action = cli.action;
    let compress = matches!(action, Action::Compress { .. });
    let copy_only = matches!(
        action,
        Action::Convert {
            copy_only: true,
            ..
        }
    );

    let profile = match &action {
        Action::Compress {
            advanced,
            profile,
            target_mb,
            ..
        } if advanced.specified() || profile == "custom" => {
            if target_mb.is_some() || !matches!(profile.as_str(), "custom" | "balanced") {
                eprintln!("{}", Msg::CustomOnly.text());
                std::process::exit(2)
            }
            Profile::Custom(advanced.build())
        }
        Action::Compress {
            target_mb: Some(mb),
            strict_max,
            ..
        } => Profile::Size {
            mb: *mb,
            strict: *strict_max,
        },
        Action::Compress { profile, .. } if profile == "quality" => Profile::Quality,
        Action::Compress { profile, .. } if profile == "small" => Profile::Small,
        _ => Profile::Balanced,
    };
    use yontu_core::Decoder;
    let decoder = match &action {
        Action::Compress { decoder, .. } => match decoder.as_str() {
            "cpu" => Decoder::Cpu,
            "nvdec" => Decoder::Nvdec,
            "qsv" => Decoder::Qsv,
            "vaapi" => Decoder::Vaapi,
            "videotoolbox" => Decoder::VideoToolbox,
            _ => Decoder::Auto,
        },
        _ => Decoder::Cpu,
    };
    if let Action::Probe { source, .. }
    | Action::Convert { source, .. }
    | Action::Compress { source, .. } = &action
        && let Err(e) = source.metadata()
    {
        eprintln!("{e}");
        std::process::exit(2)
    }
    let control = yontu_engine::Control::default();
    let stop = control.clone();
    ctrlc::set_handler(move || stop.cancel()).expect("Ctrl+C");
    let result = match action {
        Action::Hardware => yontu_engine::devices().map(|list| {
            list.iter()
                .map(|d| {
                    format!(
                        "{} | H.264 encode={} decode={}",
                        d.backend.name(),
                        d.encode,
                        d.decode
                    )
                })
                .collect::<Vec<_>>()
                .join("\n")
        }),
        Action::Probe { source, .. } => probe(&source).map(|v| v.to_string()),
        Action::Convert {
            source,
            out_dir,
            format,
            allow_loss,
            ..
        }
        | Action::Compress {
            source,
            out_dir,
            format,
            allow_loss,
            ..
        } => Local(control.clone())
            .run(&yontu_core::JobSpec {
                source,
                out_dir,
                compress,
                copy_only,
                decoder,
                profile,
                allow_loss,
                target: *yontu_core::TARGETS
                    .iter()
                    .find(|t| t.ext == format)
                    .unwrap(),
            })
            .map(|p| p.display().to_string()),
    };
    match result {
        Ok(s) => println!("{s}"),
        Err(e) => {
            eprintln!("{e}");
            if e.starts_with(Msg::Extra.text()) {
                eprintln!("{}", Msg::AllowLoss.text());
            }
            std::process::exit(if control.cancelled() {
                130
            } else {
                exit_code(&e)
            })
        }
    }
}
/// Maps engine errors to the exit codes in PROJECT_SPEC.md section 8:
/// 2 invalid request, 3 unsupported media, 4 processing error, 5 verification error.
fn exit_code(error: &str) -> i32 {
    use Msg::*;
    let matches = |list: &[Msg]| list.iter().any(|m| error.starts_with(m.text()));
    if matches(&[
        Hevc,
        NeedCpu,
        Invalid,
        NeedCompress,
        SizeFormats,
        IncreaseSize,
        NeedH264,
        CustomOnly,
        Local,
        Already,
    ]) {
        2
    } else if matches(&[
        Extra,
        NeedEncode,
        Hdr,
        Multichannel,
        BadVideo,
        NoStream,
        NoPicture,
        UnknownDuration,
        Oversize,
    ]) {
        3
    } else if matches(&[Verification, Empty, Limit]) {
        5
    } else {
        4
    }
}
#[test]
fn exit_codes() {
    for lang in ["tr", "en"] {
        yontu_core::i18n::init(lang);
        assert_eq!(exit_code(&format!("{} MKV", Msg::Already.text())), 2);
        assert_eq!(exit_code(Msg::Extra.text()), 3);
        assert_eq!(exit_code(Msg::Limit.text()), 5);
        assert_eq!(exit_code(Msg::Ffmpeg.text()), 4);
    }
}
