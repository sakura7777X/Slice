use std::io;
use std::path::{Path, PathBuf};

use crate::size;

pub type Result<T, E = SliceError> = std::result::Result<T, E>;

#[derive(Debug, thiserror::Error)]
pub enum SliceError {
    #[error("文件不超过 {}，无需切割", size::exact(*limit))]
    NoNeedToSplit { limit: u64 },
    #[error("找不到第 {index} 片：{expected_name}")]
    MissingPart { index: u32, expected_name: String },
    #[error("第 {index} 片大小不对，可能没有下载完整")]
    PartSizeMismatch { index: u32 },
    #[error("第 {index} 片内容已损坏：{file}")]
    PartCorrupted { index: u32, file: String },
    #[error("第 {index} 片出现了两次，请只保留一份")]
    DuplicatePart { index: u32 },
    #[error("需要 {}，可用 {}", size::format(*need), size::format(*have))]
    NoSpace { need: u64, have: u64 },
    #[error("切割过程中文件发生了变化，请重试")]
    SourceChanged,
    #[error("请直接拖入其中一组的任意一个分片")]
    MultipleSets,
    #[error("请拖入单个文件")]
    DirNotSplittable,
    #[error("分片数量过多，请把分片大小调大")]
    TooManyParts,
    #[error("{}：{}", path.display(), describe_io(source))]
    Io { path: PathBuf, source: io::Error },
    #[error("清单版本过新，请更新 Slice")]
    ManifestTooNew,
    #[error("清单文件已损坏：{reason}")]
    ManifestInvalid { reason: String },
    #[error("已取消")]
    Cancelled,
}

impl SliceError {
    pub fn io(path: impl AsRef<Path>, source: io::Error) -> Self {
        Self::Io {
            path: path.as_ref().to_path_buf(),
            source,
        }
    }

    /// 错误屏的大标题。
    pub fn title(&self) -> &'static str {
        match self {
            Self::NoNeedToSplit { .. } => "无需切割",
            Self::MissingPart { .. } => "缺少分片",
            Self::PartSizeMismatch { .. } => "分片不完整",
            Self::PartCorrupted { .. } => "校验失败",
            Self::DuplicatePart { .. } => "分片重复",
            Self::NoSpace { .. } => "磁盘空间不足",
            Self::SourceChanged => "源文件被修改",
            Self::MultipleSets => "有多组分片",
            Self::DirNotSplittable => "不能切割文件夹",
            Self::TooManyParts => "分片太多",
            Self::Io { .. } => "读写失败",
            Self::ManifestTooNew | Self::ManifestInvalid { .. } => "清单无法读取",
            Self::Cancelled => "已取消",
        }
    }
}

/// 把系统错误翻成普通人看得懂的中文。
pub fn describe_io(e: &io::Error) -> String {
    use io::ErrorKind as K;
    // Windows：32 = 被别的程序占用，33 = 被锁定。
    if cfg!(windows) && matches!(e.raw_os_error(), Some(32 | 33)) {
        return "文件被占用".into();
    }
    match e.kind() {
        K::NotFound => "找不到这个文件或文件夹".into(),
        K::PermissionDenied => "权限不足".into(),
        K::AlreadyExists => "同名文件已存在".into(),
        K::StorageFull | K::QuotaExceeded => "磁盘空间不足".into(),
        K::FileTooLarge => "文件太大，目标磁盘的格式放不下".into(),
        K::ReadOnlyFilesystem => "磁盘是只读的".into(),
        K::ResourceBusy => "文件被占用".into(),
        K::InvalidFilename => "文件名太长或含有不支持的字符".into(),
        K::UnexpectedEof => "文件提前结束".into(),
        _ => match e.raw_os_error() {
            Some(code) => format!("系统错误（代码 {code}）"),
            None => "系统错误".into(),
        },
    }
}
