//! config.toml 的读取、写入与模板。

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::size;

pub const FILE_NAME: &str = "config.toml";
pub const MIN_CHUNK: u64 = size::KB;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OutputLocation {
    #[default]
    App,
    Source,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub chunk_size: String,
    pub output_location: OutputLocation,
    pub verify_on_merge: bool,
    pub full_file_hash: bool,
    pub open_folder_when_done: bool,
    pub confirm_parts_over: u64,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            chunk_size: "100MB".into(),
            output_location: OutputLocation::App,
            verify_on_merge: true,
            full_file_hash: true,
            open_folder_when_done: false,
            confirm_parts_over: 1000,
        }
    }
}

impl Config {
    /// 分片大小（字节）。内容无效时退回 100 MB。
    pub fn chunk_bytes(&self) -> u64 {
        size::parse(&self.chunk_size)
            .filter(|n| *n >= MIN_CHUNK)
            .unwrap_or(100 * size::MB)
    }

    /// 解析文件内容；格式或数值有问题时返回 `None`。
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text); // 记事本可能写入 BOM
        let config: Self = toml::from_str(text).ok()?;
        size::parse(&config.chunk_size)
            .filter(|n| *n >= MIN_CHUNK)
            .map(|_| config)
    }

    /// 带注释的模板。
    pub fn render(&self) -> String {
        let location = match self.output_location {
            OutputLocation::App => "app",
            OutputLocation::Source => "source",
        };
        let chunk = self.chunk_size.replace(['"', '\\', '\n'], "");
        format!(
            "# Slice 配置文件。可以直接修改本文件，下次开始任务时自动生效\n\
             # 分片大小：支持 B / KB / MB / GB / TB（按 1024 换算），例如 \"100MB\"、\"1.5GB\"、\"4095MB\"\n\
             chunk_size = \"{chunk}\"\n\
             # 输出位置：\"app\" = 程序所在目录；\"source\" = 源文件所在目录\n\
             output_location = \"{location}\"\n\
             # 拼装时校验每个分片的 SHA-256（需要 .manifest.json）\n\
             verify_on_merge = {}\n\
             # 切割时额外计算整个文件的 SHA-256 并写入清单（可用于和原文件对比）\n\
             full_file_hash = {}\n\
             # 任务完成后自动打开输出文件夹\n\
             open_folder_when_done = {}\n\
             # 分片数量超过此值时先确认\n\
             confirm_parts_over = {}\n",
            self.verify_on_merge,
            self.full_file_hash,
            self.open_folder_when_done,
            self.confirm_parts_over,
        )
    }
}

pub struct Loaded {
    pub config: Config,
    /// 文件存在但无法使用（此时 `config` 是默认值，文件保持原样）。
    pub broken: bool,
}

pub fn path_in(root: &Path) -> PathBuf {
    root.join(FILE_NAME)
}

/// 读取配置；文件不存在时按模板生成。
pub fn load(root: &Path) -> Loaded {
    let path = path_in(root);
    match fs::read(&path) {
        Ok(bytes) => match std::str::from_utf8(&bytes).ok().and_then(Config::parse) {
            Some(config) => Loaded {
                config,
                broken: false,
            },
            None => Loaded {
                config: Config::default(),
                broken: true,
            },
        },
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            let config = Config::default();
            let _ = save(root, &config);
            Loaded {
                config,
                broken: false,
            }
        }
        Err(_) => Loaded {
            config: Config::default(),
            broken: true,
        },
    }
}

/// 写入配置。如果原文件是坏的，先备份成 config.toml.bak，免得用户手写的内容丢掉。
pub fn save(root: &Path, config: &Config) -> io::Result<()> {
    fs::create_dir_all(root)?;
    let path = path_in(root);
    if let Ok(old) = fs::read(&path)
        && std::str::from_utf8(&old)
            .ok()
            .and_then(Config::parse)
            .is_none()
    {
        fs::write(path.with_extension("toml.bak"), old)?;
    }
    let tmp = path.with_extension("toml.tmp");
    fs::write(&tmp, config.render())?;
    fs::rename(&tmp, &path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn template_round_trips() {
        let config = Config {
            chunk_size: "1.5GB".into(),
            output_location: OutputLocation::Source,
            verify_on_merge: false,
            full_file_hash: false,
            open_folder_when_done: true,
            confirm_parts_over: 5,
        };
        assert_eq!(Config::parse(&config.render()), Some(config));
    }

    #[test]
    fn missing_fields_get_defaults_and_bom_is_fine() {
        let c = Config::parse("\u{feff}chunk_size = \"25MB\"\n").unwrap();
        assert_eq!(c.chunk_bytes(), 25 * size::MB);
        assert!(c.verify_on_merge);
    }

    #[test]
    fn creates_reloads_and_never_overwrites_broken_file_on_load() {
        let dir = tempfile::tempdir().unwrap();
        assert!(!load(dir.path()).broken);
        let path = path_in(dir.path());
        assert!(fs::read_to_string(&path).unwrap().starts_with("# Slice"));

        fs::write(&path, "chunk_size = \"2MB\"").unwrap();
        assert_eq!(load(dir.path()).config.chunk_bytes(), 2 * size::MB);

        for bad in ["chunk_size = ", "chunk_size = \"10B\""] {
            fs::write(&path, bad).unwrap();
            assert!(load(dir.path()).broken);
            assert_eq!(fs::read_to_string(&path).unwrap(), bad);
        }

        save(dir.path(), &Config::default()).unwrap();
        assert!(!load(dir.path()).broken);
        assert!(path.with_extension("toml.bak").exists());
    }
}
