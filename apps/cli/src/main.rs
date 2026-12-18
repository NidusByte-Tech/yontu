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
        #[arg(long,default_value="mp4",value_parser=["mp4"])]
        format: String,
        #[arg(long)]
        copy_only: bool,
        #[arg(long)]
        out_dir: Option<PathBuf>,
    },
    Compress {
        source: PathBuf,
        #[arg(long,default_value="balanced",value_parser=["balanced"])]
        profile: String,
        #[arg(long)]
        out_dir: Option<PathBuf>,
    },
}
fn main() {
    let action = Cli::parse().action;
    let compress = matches!(action, Action::Compress { .. });
    let result = match action {
        Action::Probe { source, .. } => probe(&source).map(|v| v.to_string()),
        Action::Convert {
            source, out_dir, ..
        }
        | Action::Compress {
            source, out_dir, ..
        } => Local
            .run(&yontu_core::JobSpec {
                source,
                out_dir,
                compress,
            })
            .map(|p| p.display().to_string()),
    };
    match result {
        Ok(s) => println!("{s}"),
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(4)
        }
    }
}
