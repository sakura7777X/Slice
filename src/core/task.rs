//! 后台线程：按顺序执行任务队列，通过消息把进度送回界面。

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::config::{Config, OutputLocation};
use crate::detect::Job;
use crate::merge::{MergeOptions, Verified, merge};
use crate::split::{SplitOptions, part_count, split};
use crate::{Phase, ProgressTick, SliceError, timestamp, unique_dir};

pub type JobKind = Phase;

#[derive(Debug, Clone)]
pub struct JobSummary {
    pub kind: JobKind,
    pub out_dir: PathBuf,
    /// 切割：第一个分片；拼装：拼好的文件。
    pub main_file: PathBuf,
    pub total_bytes: u64,
    pub part_count: u32,
    pub elapsed: Duration,
    pub verified: Option<Verified>,
}

#[derive(Debug)]
pub enum WorkerMsg {
    JobStarted {
        job_index: usize,
        job_total: usize,
        kind: JobKind,
        display_name: String,
        total_bytes: u64,
        part_total: u32,
    },
    Tick(ProgressTick),
    JobFinished(JobSummary),
    JobFailed(SliceError),
    Cancelled,
    AllDone,
}

pub struct WorkerHandle {
    pub rx: Receiver<WorkerMsg>,
    cancel: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl WorkerHandle {
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    /// 取消并等清理做完（程序退出时用）。
    pub fn cancel_and_wait(&mut self) {
        self.cancel();
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// `app_root` 是程序目录（或回退目录）；`notify` 在每条消息发出后调用，用来唤醒界面。
pub fn spawn(
    jobs: Vec<Job>,
    config: Config,
    app_root: PathBuf,
    notify: impl Fn() + Send + 'static,
) -> WorkerHandle {
    let (tx, rx) = channel();
    let cancel = Arc::new(AtomicBool::new(false));
    let flag = cancel.clone();
    let thread = std::thread::spawn(move || {
        let send = |msg| {
            let _ = tx.send(msg);
            notify();
        };
        let job_total = jobs.len();
        for (job_index, job) in jobs.iter().enumerate() {
            let (kind, total_bytes, part_total) = match job {
                Job::Split { size, .. } => (
                    Phase::Splitting,
                    *size,
                    part_count(*size, config.chunk_bytes()).unwrap_or(0),
                ),
                Job::Merge(set) => (Phase::Merging, set.total, set.part_count()),
            };
            send(WorkerMsg::JobStarted {
                job_index,
                job_total,
                kind,
                display_name: job.display_name(),
                total_bytes,
                part_total,
            });
            let started = Instant::now();
            let mut on_progress = |tick| send(WorkerMsg::Tick(tick));
            let result = run(job, &config, &app_root, &flag, &mut on_progress);
            match result {
                Ok(mut summary) => {
                    summary.elapsed = started.elapsed();
                    send(WorkerMsg::JobFinished(summary));
                }
                Err(SliceError::Cancelled) => return send(WorkerMsg::Cancelled),
                Err(e) => return send(WorkerMsg::JobFailed(e)),
            }
        }
        send(WorkerMsg::AllDone);
    });
    WorkerHandle {
        rx,
        cancel,
        thread: Some(thread),
    }
}

/// 输出根目录下的 `Split/…` 或 `Merged/…`。
pub fn output_dir(
    config: &Config,
    app_root: &Path,
    source_dir: &Path,
    category: &str,
    name: &str,
) -> PathBuf {
    let root = match config.output_location {
        OutputLocation::App => app_root,
        OutputLocation::Source => source_dir,
    };
    unique_dir(&root.join(category), name, &timestamp())
}

fn run(
    job: &Job,
    config: &Config,
    app_root: &Path,
    cancel: &AtomicBool,
    on_progress: &mut dyn FnMut(ProgressTick),
) -> Result<JobSummary, SliceError> {
    if cancel.load(Ordering::Relaxed) {
        return Err(SliceError::Cancelled);
    }
    match job {
        Job::Split { src, .. } => {
            let source_dir = src.parent().unwrap_or(Path::new("."));
            let dir = output_dir(config, app_root, source_dir, "Split", &job.display_name());
            let opts = SplitOptions {
                full_file_hash: config.full_file_hash,
            };
            let s = split(src, &dir, config.chunk_bytes(), opts, cancel, on_progress)?;
            Ok(JobSummary {
                kind: Phase::Splitting,
                out_dir: s.out_dir,
                main_file: s.first_part,
                total_bytes: s.total_bytes,
                part_count: s.part_count,
                elapsed: Duration::ZERO,
                verified: None,
            })
        }
        Job::Merge(set) => {
            let dir = output_dir(config, app_root, &set.dir, "Merged", set.output_name());
            let opts = MergeOptions {
                verify: config.verify_on_merge,
            };
            let s = merge(set, &dir, opts, cancel, on_progress)?;
            Ok(JobSummary {
                kind: Phase::Merging,
                out_dir: s.out_dir,
                main_file: s.file,
                total_bytes: s.total_bytes,
                part_count: s.part_count,
                elapsed: Duration::ZERO,
                verified: Some(s.verified),
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detect::detect;
    use std::fs;

    #[test]
    fn worker_runs_queue_and_reports() {
        let t = tempfile::tempdir().unwrap();
        let src = t.path().join("data.bin");
        fs::write(&src, vec![7u8; 5000]).unwrap();
        let config = Config {
            chunk_size: "1KB".into(),
            ..Config::default()
        };
        let jobs = detect(&[src]).unwrap().jobs;
        let worker = spawn(jobs, config, t.path().join("root"), || {});
        let mut finished = None;
        loop {
            match worker.rx.recv_timeout(Duration::from_secs(10)).unwrap() {
                WorkerMsg::JobFinished(s) => finished = Some(s),
                WorkerMsg::AllDone => break,
                WorkerMsg::JobFailed(e) => panic!("{e}"),
                _ => {}
            }
        }
        let s = finished.unwrap();
        assert_eq!(s.part_count, 5);
        assert!(s.out_dir.starts_with(t.path().join("root").join("Split")));
    }

    #[test]
    fn output_folder_names_do_not_collide() {
        let t = tempfile::tempdir().unwrap();
        let a = unique_dir(t.path(), "v.mp4", "20261226-212233");
        assert_eq!(a, t.path().join("v.mp4_20261226-212233"));
        fs::create_dir(&a).unwrap();
        let b = unique_dir(t.path(), "v.mp4", "20261226-212233");
        assert_eq!(b, t.path().join("v.mp4_20261226-212233_2"));
        fs::create_dir(&b).unwrap();
        assert!(
            unique_dir(t.path(), "v.mp4", "20261226-212233").ends_with("v.mp4_20261226-212233_3")
        );
    }
}
