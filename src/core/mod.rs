//! Slice 的核心逻辑：不依赖任何界面代码。

pub mod config;
pub mod detect;
pub mod error;
pub mod manifest;
pub mod merge;
pub mod paste;
pub mod size;
pub mod split;
pub mod task;

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub use error::{Result, SliceError};

/// 读写缓冲区上限。
pub const MAX_BUFFER: u64 = 8 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Splitting,
    Merging,
}

#[derive(Debug, Clone, Copy)]
pub struct ProgressTick {
    pub done_bytes: u64,
    pub total_bytes: u64,
    pub part_index: u32,
    pub part_total: u32,
    pub phase: Phase,
}

/// 进度回调节流：第一次立即发出，之后最多每 50 ms 一次。
pub(crate) struct Throttle {
    last: Option<Instant>,
}

impl Throttle {
    pub(crate) fn new() -> Self {
        Self { last: None }
    }

    pub(crate) fn ready(&mut self) -> bool {
        let now = Instant::now();
        match self.last {
            Some(last) if now.duration_since(last) < Duration::from_millis(50) => false,
            _ => {
                self.last = Some(now);
                true
            }
        }
    }
}

/// 分片编号位数：至少 3 位。
pub fn index_width(part_count: u64) -> usize {
    part_count.to_string().len().max(3)
}

/// 清单或分片里出现的文件名必须是单纯的文件名，不能带路径。
pub fn is_plain_file_name(name: &str) -> bool {
    !name.is_empty()
        && name != "."
        && name != ".."
        && !name.contains(['/', '\\', '\0'])
        && !(cfg!(windows) && name.contains(':'))
}

/// 把超长的名字按字节截短（不切断汉字）。
fn truncate_utf8(s: &str, max: usize) -> &str {
    if s.len() <= max {
        return s;
    }
    let mut end = max;
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

/// 在 `parent` 下找一个还不存在的 `文件名_时间` 目录名（不创建）。
pub fn unique_dir(parent: &Path, file_name: &str, stamp: &str) -> PathBuf {
    // 文件名最长 255 字节，给时间戳和序号留出余量。
    let stem = format!("{}_{stamp}", truncate_utf8(file_name, 200));
    let mut candidate = parent.join(&stem);
    let mut n = 2;
    while candidate.symlink_metadata().is_ok() {
        candidate = parent.join(format!("{stem}_{n}"));
        n += 1;
    }
    candidate
}

/// 本地时间戳，用于输出文件夹名。
pub fn timestamp() -> String {
    chrono::Local::now().format("%Y%m%d-%H%M%S").to_string()
}

/// 新建输出目录。只有本函数真正建出来的目录才会在失败时被删除。
pub(crate) fn create_out_dir(out_dir: &Path) -> Result<()> {
    if let Some(parent) = out_dir.parent() {
        fs::create_dir_all(parent).map_err(|e| SliceError::io(parent, e))?;
    }
    fs::create_dir(out_dir).map_err(|e| SliceError::io(out_dir, e))
}

/// 检查 `target` 所在磁盘是否放得下 `need` 字节。查询失败时不拦截。
pub(crate) fn ensure_space(target: &Path, need: u64) -> Result<()> {
    let Some(existing) = target.ancestors().find(|p| p.is_dir()) else {
        return Ok(());
    };
    match fs4::available_space(existing) {
        Ok(have) if have < need => Err(SliceError::NoSpace { need, have }),
        _ => Ok(()),
    }
}

/// `read`，自动重试被信号打断的情况。
pub(crate) fn read_retry(r: &mut impl io::Read, buf: &mut [u8]) -> io::Result<usize> {
    loop {
        match r.read(buf) {
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            other => return other,
        }
    }
}
