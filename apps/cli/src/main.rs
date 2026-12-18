use clap::{Parser, Subcommand};
use std::path::PathBuf;
use yontu_engine::{Engine, Local, probe};
#[derive(Parser)]
struct Cli {
    #[command(subcommand)]
    action: Action,
}
#[derive(Subcommand)]
enum Action {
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
        #[arg(long)]
        out_dir: Option<PathBuf>,
    },
    Compress {
        source: PathBuf,
        #[arg(long,default_value="mp4",value_parser=clap::builder::PossibleValuesParser::new(yontu_core::EXTENSIONS.iter().copied()))]
        format: String,
        #[arg(long,default_value="balanced",value_parser=["balanced","quality","small"],conflicts_with="target_mb")]
        profile: String,
        #[arg(long,value_parser=clap::value_parser!(u32).range(1..))]
        target_mb: Option<u32>,
        #[arg(long, requires = "target_mb")]
        strict_max: bool,
        #[arg(long)]
        out_dir: Option<PathBuf>,
    },
}
fn main() {
    let action = Cli::parse().action;
    let compress = matches!(action, Action::Compress { .. });
    let copy_only = matches!(
        action,
        Action::Convert {
            copy_only: true,
            ..
        }
    );
    use yontu_core::Profile;
    let profile = match &action {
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
    let control = yontu_engine::Control::default();
    let stop = control.clone();
    ctrlc::set_handler(move || stop.cancel()).expect("Ctrl+C");
    let result = match action {
        Action::Probe { source, .. } => probe(&source).map(|v| v.to_string()),
        Action::Convert {
            source,
            out_dir,
            format,
            ..
        }
        | Action::Compress {
            source,
            out_dir,
            format,
            ..
        } => Local(control.clone())
            .run(&yontu_core::JobSpec {
                source,
                out_dir,
                compress,
                copy_only,
                profile,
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
            std::process::exit(if control.cancelled() { 130 } else { 4 })
        }
    }
}
