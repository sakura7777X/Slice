//! egui 自带字体没有中文，启动时从系统加载。

use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use eframe::egui::{Context, FontData, FontDefinitions, FontFamily};
use memmap2::Mmap;

fn candidates(bold: bool) -> Vec<(PathBuf, u32)> {
    let list: &[(&str, u32)] = if cfg!(windows) {
        if bold {
            &[("msyhbd.ttc", 0)]
        } else {
            &[("msyh.ttc", 0), ("simhei.ttf", 0)]
        }
    } else if cfg!(target_os = "macos") {
        if bold {
            &[
                ("/System/Library/Fonts/Hiragino Sans GB.ttc", 1),
                ("/System/Library/Fonts/STHeiti Medium.ttc", 0),
            ]
        } else {
            &[
                ("/System/Library/Fonts/PingFang.ttc", 0),
                ("/System/Library/Fonts/Hiragino Sans GB.ttc", 0),
                ("/System/Library/Fonts/STHeiti Light.ttc", 0),
            ]
        }
    } else {
        // Linux 只用于开发和测试。
        &[("/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc", 0)]
    };
    let base = if cfg!(windows) {
        std::env::var_os("WINDIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("C:\\Windows"))
            .join("Fonts")
    } else {
        PathBuf::new()
    };
    list.iter().map(|(p, i)| (base.join(p), *i)).collect()
}

/// 有些新版系统字体用了私有轮廓格式（画出来是空白），这种要跳过。
fn has_outlines(data: &[u8], index: u32) -> bool {
    let u16_at = |o: usize| Some(u16::from_be_bytes(data.get(o..o + 2)?.try_into().ok()?));
    let u32_at = |o: usize| Some(u32::from_be_bytes(data.get(o..o + 4)?.try_into().ok()?));
    let check = || {
        let start = if data.get(..4)? == b"ttcf" {
            u32_at(12 + 4 * index as usize)? as usize
        } else {
            0
        };
        let tables = usize::from(u16_at(start + 4)?);
        Some((0..tables).any(|t| {
            let o = start + 12 + 16 * t;
            matches!(data.get(o..o + 4), Some(b"glyf" | b"CFF " | b"CFF2"))
        }))
    };
    check().unwrap_or(false)
}

/// 中文字体有几十 MB。用内存映射，只有真正用到的部分才占内存。
fn map(path: &Path) -> Option<Mmap> {
    let file = File::open(path).ok()?;
    // SAFETY: 映射的是只读的系统字体文件，程序运行期间不会有人改写它。
    unsafe { Mmap::map(&file) }.ok()
}

fn load(bold: bool) -> Option<FontData> {
    candidates(bold).into_iter().find_map(|(path, index)| {
        let bytes = map(&path)?;
        has_outlines(&bytes, index).then(|| FontData::from_blob(Arc::new(bytes), index))
    })
}

pub fn install(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    if let Some(regular) = load(false) {
        fonts.font_data.insert("cjk".into(), Arc::new(regular));
        fonts
            .families
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(0, "cjk".into());
        fonts
            .families
            .entry(FontFamily::Monospace)
            .or_default()
            .push("cjk".into());
    }
    // "bold" 字体族必须存在：粗体在前，常规体兜底。
    let mut heavy = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    if let Some(b) = load(true) {
        fonts.font_data.insert("cjk-bold".into(), Arc::new(b));
        heavy.insert(0, "cjk-bold".into());
    }
    fonts
        .families
        .insert(FontFamily::Name("bold".into()), heavy);
    ctx.set_fonts(fonts);
}
