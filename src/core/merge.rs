//! 把一组分片拼回原文件。

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use sha2::{Digest, Sha256};

use crate::detect::PartSet;
use crate::{
    MAX_BUFFER, Phase, ProgressTick, Result, SliceError, Throttle, create_out_dir, ensure_space,
    index_width, is_plain_file_name, read_retry,
};

#[derive(Debug, Clone, Copy)]
pub struct MergeOptions {
    pub verify: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verified {
    Verified,
    NoManifest,
    Disabled,
}

#[derive(Debug, Clone)]
pub struct MergeSummary {
    pub out_dir: PathBuf,
    pub file: PathBuf,
    pub total_bytes: u64,
    pub part_count: u32,
    pub verified: Verified,
}

struct Source {
    path: PathBuf,
    size: u64,
    sha256: Option<String>,
}

/// 开始前的快速检查：编号、大小。返回按顺序排好的分片。
fn plan(set: &PartSet) -> Result<Vec<Source>> {
    let size_of = |path: &Path| {
        fs::metadata(path)
            .map(|m| m.len())
            .map_err(|e| SliceError::io(path, e))
    };
    let mut sources = Vec::new();
    if let Some(m) = &set.manifest {
        for part in &m.parts {
            let path = set.dir.join(&part.file);
            if !path.is_file() {
                return Err(SliceError::MissingPart {
                    index: part.index,
                    expected_name: part.file.clone(),
                });
            }
            if size_of(&path)? != part.size {
                return Err(SliceError::PartSizeMismatch { index: part.index });
            }
            sources.push(Source {
                path,
                size: part.size,
                sha256: Some(part.sha256.clone()),
            });
        }
        // 多出来的分片说明清单和文件对不上。
        if let Some((index, _)) = set
            .parts
            .iter()
            .find(|(_, p)| !sources.iter().any(|s| s.path == *p))
        {
            return Err(SliceError::PartSizeMismatch { index: *index });
        }
        return Ok(sources);
    }

    // 没有清单：编号必须从 1（或 0）开始连续。
    let width = set
        .parts
        .first()
        .and_then(|(_, p)| p.extension())
        .map_or_else(|| index_width(set.parts.len() as u64), |e| e.len());
    let mut expected = u32::from(set.parts.first().is_none_or(|p| p.0 != 0));
    #[allow(clippy::explicit_counter_loop)]
    for (index, path) in &set.parts {
        if *index > expected {
            return Err(SliceError::MissingPart {
                index: expected,
                expected_name: format!("{}.{expected:0width$}", set.base),
            });
        }
        if *index < expected {
            return Err(SliceError::DuplicatePart { index: *index });
        }
        expected += 1;
        sources.push(Source {
            path: path.clone(),
            size: size_of(path)?,
            sha256: None,
        });
    }
    if sources.is_empty() {
        return Err(SliceError::MissingPart {
            index: 1,
            expected_name: format!("{}.001", set.base),
        });
    }
    Ok(sources)
}

/// 拼到新目录 `out_dir` 里。失败或取消时临时文件和目录都会删掉。
pub fn merge(
    set: &PartSet,
    out_dir: &Path,
    opts: MergeOptions,
    cancel: &AtomicBool,
    on_progress: &mut dyn FnMut(ProgressTick),
) -> Result<MergeSummary> {
    let sources = plan(set)?;
    let name = set.output_name();
    if !is_plain_file_name(name) {
        return Err(SliceError::ManifestInvalid {
            reason: "原文件名不安全".into(),
        });
    }
    let total: u64 = sources.iter().map(|s| s.size).sum();
    ensure_space(out_dir, total)?;
    create_out_dir(out_dir)?;

    let partial = out_dir.join(format!("{name}.slice-partial"));
    let target = out_dir.join(name);
    let verify = opts.verify && set.manifest.is_some();
    let result = copy_parts(&sources, &partial, total, verify, cancel, on_progress)
        .and_then(|()| fs::rename(&partial, &target).map_err(|e| SliceError::io(&target, e)));

    if let Err(e) = result {
        let _ = fs::remove_file(&partial);
        let _ = fs::remove_dir(out_dir); // 只删空目录
        return Err(e);
    }
    Ok(MergeSummary {
        out_dir: out_dir.to_path_buf(),
        file: target,
        total_bytes: total,
        part_count: sources.len() as u32,
        verified: match (&set.manifest, opts.verify) {
            (None, _) => Verified::NoManifest,
            (Some(_), false) => Verified::Disabled,
            (Some(_), true) => Verified::Verified,
        },
    })
}

fn copy_parts(
    sources: &[Source],
    partial: &Path,
    total: u64,
    verify: bool,
    cancel: &AtomicBool,
    on_progress: &mut dyn FnMut(ProgressTick),
) -> Result<()> {
    let largest = sources.iter().map(|s| s.size).max().unwrap_or(1);
    let mut buf = vec![0u8; largest.clamp(1, MAX_BUFFER) as usize];
    let mut out = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(partial)
        .map_err(|e| SliceError::io(partial, e))?;
    let mut throttle = Throttle::new();
    let mut tick = ProgressTick {
        done_bytes: 0,
        total_bytes: total,
        part_index: 1,
        part_total: sources.len() as u32,
        phase: Phase::Merging,
    };

    for (i, source) in sources.iter().enumerate() {
        let index = i as u32 + 1;
        let mut input = File::open(&source.path).map_err(|e| SliceError::io(&source.path, e))?;
        let mut hash = Sha256::new();
        let mut read = 0u64;
        loop {
            if cancel.load(Ordering::Relaxed) {
                return Err(SliceError::Cancelled);
            }
            let n =
                read_retry(&mut input, &mut buf).map_err(|e| SliceError::io(&source.path, e))?;
            if n == 0 {
                break;
            }
            read += n as u64;
            if read > source.size {
                return Err(SliceError::PartSizeMismatch { index });
            }
            out.write_all(&buf[..n])
                .map_err(|e| SliceError::io(partial, e))?;
            if verify {
                hash.update(&buf[..n]);
            }
            tick.done_bytes += n as u64;
            tick.part_index = index;
            if throttle.ready() {
                on_progress(tick);
            }
        }
        if read != source.size {
            return Err(SliceError::PartSizeMismatch { index });
        }
        if verify {
            let actual = hex::encode(hash.finalize());
            if !source
                .sha256
                .as_deref()
                .is_some_and(|want| want.eq_ignore_ascii_case(&actual))
            {
                return Err(SliceError::PartCorrupted {
                    index,
                    file: source
                        .path
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default(),
                });
            }
        }
    }
    if cancel.load(Ordering::Relaxed) {
        return Err(SliceError::Cancelled);
    }
    out.flush()
        .and_then(|()| out.sync_all())
        .map_err(|e| SliceError::io(partial, e))?;
    on_progress(tick);
    Ok(())
}
