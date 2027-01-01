use std::{
    path::PathBuf,
    sync::mpsc::{Receiver, sync_channel},
    thread,
};
use yontu_core::JobSpec;
pub use yontu_engine::Control;
use yontu_engine::Engine;
pub use yontu_engine::{Device, devices};
pub type Event = (usize, Result<PathBuf, String>);
pub fn start(
    jobs: Vec<JobSpec>,
    control: Control,
    wake: impl Fn() + Send + 'static,
) -> Receiver<Event> {
    run(jobs, yontu_engine::Local(control), wake)
}
fn run(
    jobs: Vec<JobSpec>,
    engine: impl Engine + Send + 'static,
    wake: impl Fn() + Send + 'static,
) -> Receiver<Event> {
    let (tx, rx) = sync_channel(8);
    thread::spawn(move || {
        for (id, job) in jobs.iter().enumerate() {
            if tx.send((id, engine.run(job))).is_err() {
                break;
            }
            wake();
        }
    });
    rx
}
#[test]
fn continues_after_error() {
    struct Fake;
    impl Engine for Fake {
        fn run(&self, j: &JobSpec) -> Result<PathBuf, String> {
            if j.compress {
                Err("error".into())
            } else {
                Ok(j.source.clone())
            }
        }
    }
    let jobs = (0..100)
        .map(|i| JobSpec {
            source: "video".into(),
            out_dir: None,
            compress: i == 0,
            target: yontu_core::TARGETS[0],
            copy_only: false,
            profile: Default::default(),
            decoder: Default::default(),
            allow_loss: false,
            edit: Default::default(),
        })
        .collect();
    let events: Vec<_> = run(jobs, Fake, || {}).iter().collect();
    assert_eq!(events.len(), 100);
    assert!(events[0].1.is_err());
    assert_eq!(events[99], (99, Ok("video".into())));
}

pub type JobResult = (u64, Result<(PathBuf, u64), String>);
pub fn start_one(
    id: u64,
    job: JobSpec,
    control: Control,
    wake: impl FnOnce() + Send + 'static,
) -> Receiver<JobResult> {
    let (tx, rx) = sync_channel(1);
    thread::spawn(move || {
        let result = yontu_engine::Local(control).run(&job).and_then(|p| {
            p.metadata()
                .map(|m| (p, m.len()))
                .map_err(|e| e.to_string())
        });
        let _ = tx.send((id, result));
        wake();
    });
    rx
}
