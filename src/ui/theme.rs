//! 颜色、字号和全局样式。整体黑白单色，唯一的彩色是错误红。

use eframe::egui::{self, Color32, FontFamily, FontId, Stroke, ThemePreference};

pub const BG: Color32 = Color32::from_rgb(0xFF, 0xFF, 0xFF);
pub const SURFACE: Color32 = Color32::from_rgb(0xFA, 0xFA, 0xFA);
pub const SURFACE_HOVER: Color32 = Color32::from_rgb(0xF5, 0xF5, 0xF5);
pub const HOVER: Color32 = Color32::from_rgb(0xF2, 0xF2, 0xF2);
pub const BORDER: Color32 = Color32::from_rgb(0xEB, 0xEB, 0xEB);
pub const BORDER_HOVER: Color32 = Color32::from_rgb(0xDA, 0xDA, 0xDA);
pub const INK: Color32 = Color32::from_rgb(0x11, 0x11, 0x11);
pub const INK_2: Color32 = Color32::from_rgb(0x6B, 0x6B, 0x6B);
pub const INK_3: Color32 = Color32::from_rgb(0xA3, 0xA3, 0xA3);
pub const TRACK: Color32 = Color32::from_rgb(0xEF, 0xEF, 0xEF);
pub const DANGER: Color32 = Color32::from_rgb(0xD9, 0x30, 0x25);

#[cfg_attr(target_os = "macos", allow(dead_code))]
pub const WINDOW_BORDER: Color32 = Color32::from_rgb(0xE6, 0xE6, 0xE6);
pub const FIELD_BORDER: Color32 = Color32::from_rgb(0xE6, 0xE6, 0xE6);
pub const BUTTON_BORDER: Color32 = Color32::from_rgb(0xE0, 0xE0, 0xE0);
pub const TITLE_INK: Color32 = Color32::from_rgb(0x1A, 0x1A, 0x1A);
pub const ICON: Color32 = Color32::from_rgb(0x7A, 0x7A, 0x7A);
pub const CLOSE_HOVER: Color32 = Color32::from_rgb(0xFD, 0xEC, 0xEC);
pub const TRAY: Color32 = Color32::from_rgb(0x3A, 0x3A, 0x3A);
pub const MUTED: Color32 = Color32::from_rgb(0x8A, 0x8A, 0x8A);
pub const FAINT: Color32 = Color32::from_rgb(0xB5, 0xB5, 0xB5);
pub const PRIMARY_HOVER: Color32 = Color32::from_rgb(0x33, 0x33, 0x33);

/// 悬停、切换的动画时长。
pub const ANIM: f32 = 0.12;

pub fn font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

pub fn apply(ctx: &egui::Context) {
    ctx.set_theme(ThemePreference::Light);
    ctx.all_styles_mut(|style| {
        let mut v = egui::Visuals::light();
        v.panel_fill = BG;
        v.window_fill = BG;
        v.selection.bg_fill = INK;
        v.selection.stroke = Stroke::new(1.0, BG); // 选中文字的颜色
        v.text_cursor.stroke = Stroke::new(1.5, INK);
        style.visuals = v;
        style.interaction.selectable_labels = false;
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    });
}
