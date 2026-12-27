//! 和操作系统打交道的部分：输出根目录、打开文件夹、选中文件。

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RootInfo {
    pub path: PathBuf,
    /// 回退到「文稿/Slice」时的原因，显示在设置页。
    pub fallback: Option<&'static str>,
}

/// 「app 模式」下的 ROOT：程序所在目录，不行就回退到 ~/Documents/Slice。
pub fn app_root() -> RootInfo {
    let exe = std::env::current_exe().ok();
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" });
    resolve(exe.as_deref(), home.map(PathBuf::from), is_writable)
}

/// 程序目录；macOS 打包后取 `.app` 所在的目录。
fn program_dir(exe: &Path) -> Option<PathBuf> {
    let text = exe.to_string_lossy();
    if text.contains(".app/Contents/MacOS/") {
        let bundle = exe
            .ancestors()
            .find(|p| p.extension().is_some_and(|e| e == "app"))?;
        return bundle.parent().map(Path::to_path_buf);
    }
    exe.parent().map(Path::to_path_buf)
}

fn resolve(
    exe: Option<&Path>,
    home: Option<PathBuf>,
    writable: impl Fn(&Path) -> bool,
) -> RootInfo {
    let reason = match exe.and_then(program_dir) {
        None => "找不到程序所在目录",
        Some(dir) if dir.to_string_lossy().contains("/AppTranslocation/") => {
            "系统把程序放进了临时位置"
        }
        Some(dir) if dir == Path::new("/Applications") => "程序在「应用程序」文件夹里",
        Some(dir) if !writable(&dir) => "程序目录不可写",
        Some(dir) => {
            return RootInfo {
                path: dir,
                fallback: None,
            };
        }
    };
    let path = home
        .unwrap_or_else(std::env::temp_dir)
        .join("Documents")
        .join("Slice");
    RootInfo {
        path,
        fallback: Some(reason),
    }
}

/// 真的建一个临时文件再删掉，才算可写。
fn is_writable(dir: &Path) -> bool {
    let probe = dir.join(format!(".slice-write-test-{}", std::process::id()));
    let ok = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe)
        .is_ok();
    if ok {
        let _ = fs::remove_file(&probe);
    }
    ok
}

/// 在文件管理器里打开文件夹。
pub fn open_dir(dir: &Path) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = Command::new("explorer")
            .raw_arg(format!("\"{}\"", dir.display()))
            .spawn();
    }
    #[cfg(target_os = "macos")]
    let _ = Command::new("open").arg(dir).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = Command::new("xdg-open").arg(dir).spawn();
}

/// 在文件管理器里选中文件。
pub fn reveal(file: &Path) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = Command::new("explorer")
            .raw_arg(format!("/select,\"{}\"", file.display()))
            .spawn();
    }
    #[cfg(target_os = "macos")]
    let _ = Command::new("open").arg("-R").arg(file).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    if let Some(dir) = file.parent() {
        open_dir(dir);
    }
}

/// 用系统默认程序打开配置文件。
pub fn open_file(file: &Path) {
    #[cfg(windows)]
    {
        // 用记事本打开：很多电脑没有给 .toml 指定默认程序。
        let _ = Command::new("notepad").arg(file).spawn();
    }
    #[cfg(target_os = "macos")]
    let _ = Command::new("open").arg("-t").arg(file).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = Command::new("xdg-open").arg(file).spawn();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn home() -> Option<PathBuf> {
        Some(PathBuf::from("/home/u"))
    }

    fn fallback_path() -> PathBuf {
        PathBuf::from("/home/u").join("Documents").join("Slice")
    }

    #[test]
    fn uses_program_dir_when_writable() {
        let r = resolve(Some(Path::new("/opt/x/Slice")), home(), |_| true);
        assert_eq!(r.path, Path::new("/opt/x"));
        assert!(r.fallback.is_none());
    }

    #[test]
    fn mac_bundle_uses_the_folder_next_to_the_app() {
        let r = resolve(
            Some(Path::new("/Users/u/Tools/Slice.app/Contents/MacOS/Slice")),
            home(),
            |_| true,
        );
        assert_eq!(r.path, Path::new("/Users/u/Tools"));
    }

    #[test]
    fn falls_back_to_documents() {
        for exe in [
            "/Applications/Slice.app/Contents/MacOS/Slice",
            "/private/var/folders/x/AppTranslocation/1/d/Slice.app/Contents/MacOS/Slice",
        ] {
            let r = resolve(Some(Path::new(exe)), home(), |_| true);
            assert_eq!(r.path, fallback_path(), "{exe}");
            assert!(r.fallback.is_some());
        }
        let r = resolve(Some(Path::new("/opt/x/Slice")), home(), |_| false);
        assert_eq!(r.path, fallback_path());
        assert_eq!(r.fallback, Some("程序目录不可写"));
    }

    #[cfg(unix)]
    #[test]
    fn read_only_dir_is_not_writable() {
        use std::os::unix::fs::PermissionsExt;
        let t = tempfile::tempdir().unwrap();
        assert!(is_writable(t.path()));
        assert_eq!(fs::read_dir(t.path()).unwrap().count(), 0, "测试文件应删掉");
        fs::set_permissions(t.path(), fs::Permissions::from_mode(0o555)).unwrap();
        // root 用户不受权限限制，跳过。
        let root_user = fs::write(t.path().join("x"), b"").is_ok();
        if !root_user {
            assert!(!is_writable(t.path()));
        }
        fs::set_permissions(t.path(), fs::Permissions::from_mode(0o755)).unwrap();
    }
}
