//! 剪贴板文本 → 文件路径。

use std::path::PathBuf;

/// 按行解析，只保留确实存在的路径。
pub fn parse_clipboard(text: &str) -> Vec<PathBuf> {
    text.lines()
        .filter_map(normalize_line)
        .map(PathBuf::from)
        .filter(|p| p.exists())
        .collect()
}

/// 处理单行：去空白、去引号、解析 file:// 、还原终端转义。
pub fn normalize_line(line: &str) -> Option<String> {
    let mut s = line.trim();
    for quote in ['"', '\''] {
        if s.len() >= 2 && s.starts_with(quote) && s.ends_with(quote) {
            s = &s[1..s.len() - 1];
            break;
        }
    }
    if s.is_empty() {
        return None;
    }
    if let Some(rest) = s.strip_prefix("file://") {
        let rest = rest.strip_prefix("localhost").unwrap_or(rest);
        let mut path = percent_decode(rest);
        // file:///C:/a.txt → C:/a.txt
        if cfg!(windows) {
            let b = path.as_bytes();
            if b.len() >= 3 && b[0] == b'/' && b[1].is_ascii_alphabetic() && b[2] == b':' {
                path.remove(0);
            } else if !path.starts_with('/') {
                path = format!("//{path}"); // 网络共享
            }
        }
        return Some(path);
    }
    if cfg!(windows) {
        Some(s.to_string())
    } else {
        Some(s.replace("\\ ", " "))
    }
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = |b: u8| (b as char).to_digit(16);
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(h), Some(l)) = (hex(bytes[i + 1]), hex(bytes[i + 2]))
        {
            out.push((h * 16 + l) as u8);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_quotes_and_blank_lines() {
        assert_eq!(
            normalize_line("  \"C:\\a b\\v.mp4\"  ").unwrap(),
            "C:\\a b\\v.mp4"
        );
        assert_eq!(normalize_line("'/tmp/x'").unwrap(), "/tmp/x");
        assert_eq!(normalize_line("   "), None);
        assert_eq!(normalize_line("\"\""), None);
    }

    #[test]
    fn decodes_file_urls() {
        assert_eq!(
            normalize_line("file:///Users/a/My%20File.mp4").unwrap(),
            "/Users/a/My File.mp4"
        );
        assert_eq!(
            normalize_line("file:///tmp/%E4%B8%AD.bin").unwrap(),
            "/tmp/中.bin"
        );
    }

    #[cfg(not(windows))]
    #[test]
    fn unescapes_terminal_spaces() {
        assert_eq!(
            normalize_line("/Users/a/My\\ File.mp4").unwrap(),
            "/Users/a/My File.mp4"
        );
    }

    #[test]
    fn multi_line_keeps_only_existing() {
        let dir = tempfile::tempdir().unwrap();
        let a = dir.path().join("a 1.bin");
        let b = dir.path().join("b.bin");
        std::fs::write(&a, b"a").unwrap();
        std::fs::write(&b, b"b").unwrap();
        let text = format!(
            "\"{}\"\r\n\n/does/not/exist\n{}\n",
            a.display(),
            b.display()
        );
        assert_eq!(parse_clipboard(&text), vec![a, b]);
    }
}
