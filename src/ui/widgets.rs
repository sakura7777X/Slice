//! 全部自绘控件。不使用 egui 自带的按钮、开关、下拉框。

use eframe::egui::{
    Align2, Color32, CornerRadius, CursorIcon, FontId, Id, Rect, Response, Sense, Stroke,
    StrokeKind, Ui, pos2, text::LayoutJob, vec2,
};

use super::icons::{self, Icon};
use super::theme::{self, ANIM};

pub fn text_width(ui: &Ui, text: &str, font: FontId) -> f32 {
    ui.painter()
        .layout_no_wrap(text.to_string(), font, Color32::BLACK)
        .size()
        .x
}

/// 在高 `h` 的一行里居中写字。
pub fn line(ui: &Ui, cx: f32, top: f32, h: f32, text: &str, font: FontId, color: Color32) {
    ui.painter().text(
        pos2(cx, top + h / 2.0),
        Align2::CENTER_CENTER,
        text,
        font,
        color,
    );
}

fn click(ui: &Ui, rect: Rect, id: Id) -> (Response, f32) {
    let response = ui
        .interact(rect, id, Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    let t = ui
        .ctx()
        .animate_bool_with_time(id, response.hovered(), ANIM);
    (response, t)
}

pub fn icon_button(ui: &Ui, rect: Rect, icon: Icon, enabled: bool) -> Response {
    let id = Id::unique(("icon", icon as u8));
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let response = ui.interact(rect, id, sense);
    let t = ui
        .ctx()
        .animate_bool_with_time(id, enabled && response.hovered(), ANIM);
    let (hover_bg, hover_fg) = if icon == Icon::Close {
        (theme::CLOSE_HOVER, theme::DANGER)
    } else {
        (theme::HOVER, theme::TITLE_INK)
    };
    if t > 0.0 {
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(6),
            theme::BG.lerp_to_gamma(hover_bg, t),
        );
    }
    let color = if enabled {
        theme::ICON.lerp_to_gamma(hover_fg, t)
    } else {
        theme::BORDER_HOVER
    };
    icons::draw(ui.painter(), icon, rect.center(), 10.0, 1.2, color);
    response
}

/// 设置页里替换齿轮的「‹ 返回」。
pub fn back_button(ui: &Ui, rect: Rect) -> Response {
    let (response, t) = click(ui, rect, Id::unique("back"));
    if t > 0.0 {
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(6),
            theme::BG.lerp_to_gamma(theme::HOVER, t),
        );
    }
    let color = theme::ICON.lerp_to_gamma(theme::TITLE_INK, t);
    let chevron = pos2(rect.left() + 10.0, rect.center().y);
    icons::draw(ui.painter(), Icon::Back, chevron, 10.0, 1.2, color);
    ui.painter().text(
        pos2(rect.left() + 18.0, rect.center().y),
        Align2::LEFT_CENTER,
        "返回",
        theme::font(12.0),
        color,
    );
    response
}

pub const PILL_HEIGHT: f32 = 34.0;

pub fn pill_width(ui: &Ui, text: &str) -> f32 {
    (text_width(ui, text, theme::font(13.0)) + 36.0).max(104.0)
}

pub fn pill_primary(ui: &Ui, rect: Rect, text: &str) -> Response {
    let (response, t) = click(ui, rect, Id::unique(("pill", text)));
    let fill = if response.is_pointer_button_down_on() {
        Color32::BLACK
    } else {
        theme::INK.lerp_to_gamma(theme::PRIMARY_HOVER, t)
    };
    ui.painter().rect_filled(rect, CornerRadius::same(17), fill);
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        theme::font(13.0),
        Color32::WHITE,
    );
    response
}

pub fn pill_secondary(ui: &Ui, rect: Rect, text: &str) -> Response {
    let (response, t) = click(ui, rect, Id::unique(("pill", text)));
    ui.painter().rect(
        rect,
        CornerRadius::same(17),
        theme::BG.lerp_to_gamma(theme::SURFACE_HOVER, t),
        Stroke::new(1.0, theme::BUTTON_BORDER),
        StrokeKind::Inside,
    );
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        theme::font(13.0),
        theme::INK,
    );
    response
}

/// 无下划线的文字链接。`anchor` 决定 `pos` 是文字框的哪个点。
pub fn text_link(
    ui: &Ui,
    pos: eframe::egui::Pos2,
    anchor: Align2,
    text: &str,
    size: f32,
    color: Color32,
    hover: Color32,
) -> Response {
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), theme::font(size), color);
    let rect = anchor.anchor_size(pos, galley.size());
    let (response, t) = click(ui, rect.expand2(vec2(6.0, 4.0)), Id::unique(("link", text)));
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        theme::font(size),
        color.lerp_to_gamma(hover, t),
    );
    response
}

pub const TOGGLE_SIZE: [f32; 2] = [36.0, 20.0];

/// 返回 true 表示刚被切换。
pub fn toggle(ui: &Ui, rect: Rect, id: &str, on: &mut bool) -> bool {
    let id = Id::unique(("toggle", id));
    let response = ui
        .interact(rect, id, Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    let clicked = response.clicked();
    if clicked {
        *on = !*on;
    }
    let t = ui.ctx().animate_bool_with_time(id, *on, ANIM);
    ui.painter().rect_filled(
        rect,
        CornerRadius::same(10),
        theme::BUTTON_BORDER.lerp_to_gamma(theme::INK, t),
    );
    let x = rect.left() + 10.0 + t * (rect.width() - 20.0);
    ui.painter()
        .circle_filled(pos2(x, rect.center().y), 8.0, Color32::WHITE);
    clicked
}

/// 右对齐的分段选择器。返回左边缘和是否改变。
pub fn segmented(
    ui: &Ui,
    right: f32,
    cy: f32,
    id: &str,
    idx: &mut usize,
    items: &[&str],
) -> (f32, bool) {
    let widths: Vec<f32> = items
        .iter()
        .map(|s| text_width(ui, s, theme::font(12.0)) + 20.0)
        .collect();
    let width = widths.iter().sum::<f32>() + 4.0;
    let outer = Rect::from_min_size(pos2(right - width, cy - 14.0), vec2(width, 28.0));
    ui.painter()
        .rect_filled(outer, CornerRadius::same(8), theme::HOVER);
    let mut x = outer.left() + 2.0;
    let mut changed = false;
    for (i, (item, w)) in items.iter().zip(widths).enumerate() {
        let rect = Rect::from_min_size(pos2(x, outer.top() + 2.0), vec2(w, 24.0));
        let (response, t) = click(ui, rect, Id::unique(("segment", id, i)));
        if response.clicked() && *idx != i {
            *idx = i;
            changed = true;
        }
        let selected = *idx == i;
        if selected {
            ui.painter().rect(
                rect,
                CornerRadius::same(6),
                theme::BG,
                Stroke::new(1.0, theme::FIELD_BORDER),
                StrokeKind::Inside,
            );
        }
        let color = if selected {
            theme::INK
        } else {
            theme::INK_2.lerp_to_gamma(theme::INK, t)
        };
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            item,
            theme::font(12.0),
            color,
        );
        x += w;
    }
    (outer.left(), changed)
}

pub fn chip_width(ui: &Ui, text: &str) -> f32 {
    text_width(ui, text, theme::font(11.5)) + 20.0
}

pub fn chip(ui: &Ui, rect: Rect, text: &str, selected: bool) -> Response {
    let (response, t) = click(ui, rect, Id::unique(("chip", text)));
    let (fill, border, color) = if selected {
        (theme::INK, theme::INK, Color32::WHITE)
    } else {
        (
            theme::BG.lerp_to_gamma(theme::SURFACE_HOVER, t),
            theme::FIELD_BORDER,
            theme::INK_2.lerp_to_gamma(theme::INK, t),
        )
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(12),
        fill,
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        theme::font(11.5),
        color,
    );
    response
}

pub fn progress_bar(ui: &Ui, rect: Rect, t: f32) {
    ui.painter()
        .rect_filled(rect, CornerRadius::same(2), theme::TRACK);
    let mut filled = rect;
    filled.set_width(rect.width() * t.clamp(0.0, 1.0));
    if filled.width() > 0.0 {
        ui.painter()
            .rect_filled(filled, CornerRadius::same(2), theme::INK);
    }
}

/// 太长的文件名从中间截掉：`movie_fin…l_4k.mp4`。
pub fn middle_ellipsis(ui: &Ui, text: &str, font: FontId, max_w: f32) -> String {
    if text_width(ui, text, font.clone()) <= max_w {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let build = |keep: usize| {
        let head = keep.div_ceil(2);
        let tail = keep - head;
        let mut s: String = chars[..head].iter().collect();
        s.push('…');
        s.extend(&chars[chars.len() - tail..]);
        s
    };
    // 二分查找能放下的最多字符数。
    let (mut lo, mut hi) = (0, chars.len() - 1);
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        if text_width(ui, &build(mid), font.clone()) <= max_w {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    build(lo)
}

/// 最多两行、居中、超出部分截断的说明文字。
pub fn paragraph(
    ui: &Ui,
    cx: f32,
    top: f32,
    width: f32,
    text: &str,
    font: FontId,
    color: Color32,
) -> f32 {
    let mut job = LayoutJob::simple(text.to_string(), font, color, width);
    job.wrap.max_rows = 2;
    job.wrap.break_anywhere = true;
    job.halign = eframe::egui::Align::Center;
    let galley = ui.painter().layout_job(job);
    let height = galley.size().y;
    ui.painter().galley(pos2(cx, top), galley, color);
    height
}
