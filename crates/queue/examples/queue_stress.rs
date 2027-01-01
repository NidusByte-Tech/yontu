use std::path::PathBuf;
use yontu_core::{Decoder, JobSpec, TARGETS};
use yontu_queue::{Control, start};

fn main() {
    let source = PathBuf::from(std::env::args_os().nth(1).expect("test clip"));
    let jobs = (0..100)
        .map(|i| JobSpec {
            source: source.clone(),
            out_dir: Some(source.with_file_name(format!("job-{i}"))),
            compress: true,
            target: TARGETS.iter().find(|t| t.ext == "mp4").copied().unwrap(),
            copy_only: false,
            profile: Default::default(),
            decoder: Decoder::Cpu,
            allow_loss: false,
            edit: Default::default(),
        })
        .collect();
    let mut count = 0;
    for (id, result) in start(jobs, Control::default(), || {}) {
        assert_eq!(id, count);
        assert!(result.unwrap().metadata().unwrap().len() > 0);
        count += 1;
    }
    assert_eq!(count, 100);
}
