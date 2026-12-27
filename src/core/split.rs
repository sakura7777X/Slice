//! 按字节切割。

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use sha2::{Digest, Sha256};

use crate::manifest::{self, Manifest, Part};
use crate::{
    MAX_BUFFER, Phase, ProgressTick, Result, SliceError, Throttle, create_out_dir, ensure_space,
    index_width,
};

#[derive(Debug, Clone, Copy)]
pub struct SplitOptions {
    pub full_file_hash: bool,
}

#[derive(Debug, Clone)]
pub struct SplitSummary {
    pub out_dir: PathBuf,
    pub first_part: PathBuf,
    pub total_bytes: u64,
    pub part_count: u32,
    pub sha256: Option<String>,
}

/// 会切成几片；不需要切时返回错误。
pub fn part_count(total: u64, chunk: u64) -> Result<u32> {
    if total <= chunk {
        return Err(SliceError::NoNeedToSplit { limit: chunk });
    }
    u32::try_from(total.div_ceil(chunk.max(1))).map_err(|_| SliceError::TooManyParts)
}

/// 把 `src` 切进新目录 `out_dir`。失败或取消时整个目录会被删掉。
pub fn split(
    src: &Path,
    out_dir: &Path,
    chunk: u64,
    opts: SplitOptions,
    cancel: &AtomicBool,
    on_progress: &mut dyn FnMut(ProgressTick),
) -> Result<SplitSummary> {
    let chunk = chunk.max(1);
    let file = File::open(src).map_err(|e| SliceError::io(src, e))?;
    let total = file.metadata().map_err(|e| SliceError::io(src, e))?.len();
    let n = part_count(total, chunk)?;
    ensure_space(out_dir, total)?;
    create_out_dir(out_dir)?;

    let result = write_parts(
        file,
        src,
        out_dir,
        total,
        chunk,
        n,
        opts,
        cancel,
        on_progress,
    );
    if result.is_err() {
        let _ = fs::remove_dir_all(out_dir);
    }
    result
}

/// 整文件哈希和分片哈希并行算，免得两遍哈希拖慢速度。
fn hash_block(part: &mut Sha256, full: Option<&mut Sha256>, block: &[u8]) {
    match full {
        Some(full) if block.len() >= 256 * 1024 => std::thread::scope(|s| {
            s.spawn(|| full.update(block));
            part.update(block);
        }),
        Some(full) => {
            full.update(block);
            part.update(block);
        }
        None => part.update(block),
    }
}

#[allow(clippy::too_many_arguments)]
fn write_parts(
    mut input: File,
    src: &Path,
    out_dir: &Path,
    total: u64,
    chunk: u64,
    n: u32,
    opts: SplitOptions,
    cancel: &AtomicBool,
    on_progress: &mut dyn FnMut(ProgressTick),
) -> Result<SplitSummary> {
    let name = src
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| SliceError::io(src, io::Error::from(io::ErrorKind::InvalidFilename)))?;
    let width = index_width(u64::from(n));
    let mut buf = vec![0u8; chunk.min(MAX_BUFFER) as usize];
    let mut full = opts.full_file_hash.then(Sha256::new);
    let mut parts = Vec::new();
    let mut done = 0u64;
    let mut throttle = Throttle::new();
    let mut tick = ProgressTick {
        done_bytes: 0,
        total_bytes: total,
        part_index: 1,
        part_total: n,
        phase: Phase::Splitting,
    };

    for index in 1..=n {
        let file_name = format!("{name}.{index:0width$}");
        let path = out_dir.join(&file_name);
        let mut out = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(|e| SliceError::io(&path, e))?;
        let part_len = chunk.min(total - u64::from(index - 1) * chunk);
        let mut left = part_len;
        let mut hash = Sha256::new();
        while left > 0 {
            if cancel.load(Ordering::Relaxed) {
                return Err(SliceError::Cancelled);
            }
            let want = left.min(buf.len() as u64) as usize;
            let block = &mut buf[..want];
            input.read_exact(block).map_err(|e| {
                if e.kind() == io::ErrorKind::UnexpectedEof {
                    SliceError::SourceChanged
                } else {
                    SliceError::io(src, e)
                }
            })?;
            out.write_all(block).map_err(|e| SliceError::io(&path, e))?;
            hash_block(&mut hash, full.as_mut(), block);
            left -= want as u64;
            done += want as u64;
            tick.done_bytes = done;
            tick.part_index = index;
            if throttle.ready() {
                on_progress(tick);
            }
        }
        out.flush().map_err(|e| SliceError::io(&path, e))?;
        parts.push(Part {
            index,
            file: file_name,
            size: part_len,
            sha256: hex::encode(hash.finalize()),
        });
    }

    if cancel.load(Ordering::Relaxed) {
        return Err(SliceError::Cancelled);
    }
    let after = fs::metadata(src).map_err(|e| SliceError::io(src, e))?.len();
    if after != total {
        return Err(SliceError::SourceChanged);
    }
    on_progress(tick);

    let sha256 = full.map(|h| hex::encode(h.finalize()));
    let first_part = out_dir.join(&parts[0].file);
    manifest::write(
        &out_dir.join(format!("{name}{}", manifest::SUFFIX)),
        &Manifest {
            tool: "Slice".into(),
            format_version: manifest::FORMAT_VERSION,
            original_name: name.to_string(),
            original_size: total,
            chunk_size: chunk,
            part_count: n,
            created_at: chrono::Local::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, false),
            sha256: sha256.clone(),
            parts,
        },
    )?;
    Ok(SplitSummary {
        out_dir: out_dir.to_path_buf(),
        first_part,
        total_bytes: total,
        part_count: n,
        sha256,
    })
}
