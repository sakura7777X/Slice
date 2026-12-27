//! 大小的解析与显示，一律按 1024 换算。

pub const KB: u64 = 1 << 10;
pub const MB: u64 = 1 << 20;
pub const GB: u64 = 1 << 30;
pub const TB: u64 = 1 << 40;

const UNITS: [(u64, &str); 4] = [(TB, "TB"), (GB, "GB"), (MB, "MB"), (KB, "KB")];

/// 解析 "100MB"、"1.5 gb"、"4095MiB"、"4000000"。无效或结果为 0 时返回 `None`。
pub fn parse(text: &str) -> Option<u64> {
    let text = text.trim();
    let split = text
        .find(|c: char| !(c.is_ascii_digit() || c == '.'))
        .unwrap_or(text.len());
    let (number, unit) = text.split_at(split);
    let factor = match unit.trim().to_ascii_lowercase().as_str() {
        "" | "b" => 1,
        "k" | "kb" | "kib" => KB,
        "m" | "mb" | "mib" => MB,
        "g" | "gb" | "gib" => GB,
        "t" | "tb" | "tib" => TB,
        _ => return None,
    };
    let value: f64 = number.parse().ok()?;
    let bytes = (value * factor as f64).floor();
    (bytes >= 1.0 && bytes < u64::MAX as f64).then_some(bytes as u64)
}

fn trimmed(value: f64, decimals: usize) -> String {
    let s = format!("{value:.decimals$}");
    if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        s
    }
}

/// 用于显示进度、速度等：小于 100 时保留 1 位小数。
pub fn format(bytes: u64) -> String {
    if bytes < KB {
        return format!("{bytes} B");
    }
    let mut i = UNITS.iter().position(|(f, _)| bytes >= *f).unwrap_or(3);
    // 避免出现 "1024 MB" 这种写法。
    if i > 0 && (bytes as f64 / UNITS[i].0 as f64).round() >= 1024.0 {
        i -= 1;
    }
    let (factor, unit) = UNITS[i];
    let value = bytes as f64 / factor as f64;
    let decimals = if value < 99.95 { 1 } else { 0 };
    format!("{} {unit}", trimmed(value, decimals))
}

/// 用于显示分片大小：挑一个能精确表示的单位，4095 MB 不会被写成 4 GB。
pub fn exact(bytes: u64) -> String {
    for (factor, unit) in UNITS {
        if bytes >= factor && (u128::from(bytes) * 100) % u128::from(factor) == 0 {
            return format!("{} {unit}", trimmed(bytes as f64 / factor as f64, 2));
        }
    }
    format(bytes)
}

/// 千位分隔："2048" → "2,048"。
pub fn group_digits(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_common_forms() {
        assert_eq!(parse("100MB"), Some(100 * MB));
        assert_eq!(parse("100 mb"), Some(100 * MB));
        assert_eq!(parse("1.5GB"), Some(GB + GB / 2));
        assert_eq!(parse("512k"), Some(512 * KB));
        assert_eq!(parse("4000000"), Some(4_000_000));
        assert_eq!(parse("4095MiB"), Some(4095 * MB));
        assert_eq!(parse(" 2 TiB "), Some(2 * TB));
    }

    #[test]
    fn rejects_garbage() {
        for bad in ["abc", "-1MB", "", "0", "MB", "1.2.3MB", "1e3", "inf", "5XB"] {
            assert_eq!(parse(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn formats() {
        assert_eq!(format(1023), "1023 B");
        assert_eq!(format(1536), "1.5 KB");
        assert_eq!(format(104_857_600), "100 MB");
        assert_eq!(format(GB + GB / 2), "1.5 GB");
        assert_eq!(format(MB - 1), "1 MB");
    }

    #[test]
    fn exact_keeps_chunk_sizes_honest() {
        assert_eq!(exact(4095 * MB), "4095 MB");
        assert_eq!(exact(100 * MB), "100 MB");
        assert_eq!(exact(GB + GB / 2), "1.5 GB");
        assert_eq!(exact(GB), "1 GB");
    }

    #[test]
    fn groups() {
        assert_eq!(group_digits(7), "7");
        assert_eq!(group_digits(2048), "2,048");
        assert_eq!(group_digits(1_234_567), "1,234,567");
    }
}
