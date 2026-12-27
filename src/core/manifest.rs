//! `*.manifest.json`：分片清单。

use std::fs;
use std::io::Write;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::{Result, SliceError, is_plain_file_name};

pub const SUFFIX: &str = ".manifest.json";
pub const FORMAT_VERSION: u32 = 1;
/// 清单本身的大小上限，防止拖进来一个超大的假清单把内存吃光。
const MAX_BYTES: u64 = 64 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    #[serde(default)]
    pub tool: String,
    pub format_version: u32,
    pub original_name: String,
    pub original_size: u64,
    pub chunk_size: u64,
    pub part_count: u32,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub sha256: Option<String>,
    pub parts: Vec<Part>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Part {
    pub index: u32,
    pub file: String,
    pub size: u64,
    pub sha256: String,
}

fn invalid(reason: &str) -> SliceError {
    SliceError::ManifestInvalid {
        reason: reason.into(),
    }
}

pub fn read(path: &Path) -> Result<Manifest> {
    let meta = fs::metadata(path).map_err(|e| SliceError::io(path, e))?;
    if meta.len() > MAX_BYTES {
        return Err(invalid("文件过大"));
    }
    let bytes = fs::read(path).map_err(|e| SliceError::io(path, e))?;

    #[derive(Deserialize)]
    struct Version {
        format_version: u32,
    }
    let version: Version = serde_json::from_slice(&bytes).map_err(|_| invalid("格式不对"))?;
    if version.format_version > FORMAT_VERSION {
        return Err(SliceError::ManifestTooNew);
    }

    let m: Manifest = serde_json::from_slice(&bytes).map_err(|_| invalid("缺少必要内容"))?;
    if m.parts.len() != m.part_count as usize || m.part_count == 0 {
        return Err(invalid("分片数量前后矛盾"));
    }
    let mut total = 0u64;
    for (i, part) in m.parts.iter().enumerate() {
        if part.index as usize != i + 1 {
            return Err(invalid("分片编号不连续"));
        }
        if !is_plain_file_name(&part.file) {
            return Err(invalid("分片文件名不安全"));
        }
        total = total
            .checked_add(part.size)
            .ok_or_else(|| invalid("大小不对"))?;
    }
    if total != m.original_size {
        return Err(invalid("分片大小加起来和原文件不一致"));
    }
    if !is_plain_file_name(&m.original_name) {
        return Err(invalid("原文件名不安全"));
    }
    Ok(m)
}

/// 先写临时文件再改名，保证不会留下半截清单。
pub fn write(path: &Path, manifest: &Manifest) -> Result<()> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = Path::new(&tmp);
    let json = serde_json::to_vec_pretty(manifest).map_err(|_| invalid("无法生成"))?;
    let mut file = fs::File::create(tmp).map_err(|e| SliceError::io(tmp, e))?;
    file.write_all(&json)
        .and_then(|()| file.sync_all())
        .map_err(|e| SliceError::io(tmp, e))?;
    drop(file);
    fs::rename(tmp, path).map_err(|e| SliceError::io(path, e))
}
