use std::path::PathBuf;

use eframe::egui::{CornerRadius, CursorIcon, Id, Sense, Stroke, StrokeKind, Ui, pos2};

use crate::app::{Action, SliceApp};
use crate::ui::icons::{self, Icon};
use crate::ui::{Layout, theme, widgets};

fn drop_zone(ui: &Ui, layout: &Layout, drag: f32, hover: f32) {
    let fill = theme::SURFACE.lerp_to_gamma(theme::SURFACE_HOVER, drag);
    let border = theme::BORDER
        .lerp_to_gamma(theme::BORDER_HOVER, hover)
        .lerp_to_gamma(theme::INK, drag);
    ui.painter().rect(
        layout.content,
        CornerRadius::same(12),
        fill,
        Stroke::new(1.0 + 0.5 * drag, border),
        StrokeKind::Inside,
    );
}

fn drag_amount(ui: &Ui, on: bool) -> f32 {
    ui.ctx()
        .animate_bool_with_time(Id::unique("drag_hover"), on, theme::ANIM)
}

pub fn show(ui: &Ui, layout: &Layout, actions: &mut Vec<Action>) {
    let id = Id::unique("drop_zone");
    let response = ui
        .interact(layout.content, id, Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    let hover = ui
        .ctx()
        .animate_bool_with_time(id, response.hovered(), theme::ANIM);
    drop_zone(ui, layout, drag_amount(ui, false), hover);
    if response.clicked() {
        actions.push(Action::ChooseFiles);
    }

    let cx = layout.content.center().x;
    // 28 + 14 + 22 + 6 + 18 + 10 + 16
    let mut y = layout.content.center().y - 114.0 / 2.0;
    icons::draw(
        ui.painter(),
        Icon::Tray,
        pos2(cx, y + 14.0),
        28.0,
        1.5,
        theme::TRAY,
    );
    y += 28.0 + 14.0;
    widgets::line(ui, cx, y, 22.0, "拖入文件", theme::bold(16.0), theme::INK);
    y += 22.0 + 6.0;
    widgets::line(
        ui,
        cx,
        y,
        18.0,
        "切割大文件，或拖入分片自动拼装",
        theme::font(12.5),
        theme::MUTED,
    );
    y += 18.0 + 10.0;
    let hint = if cfg!(target_os = "macos") {
        "点击选择 · ⌘V 粘贴路径"
    } else {
        "点击选择 · Ctrl+V 粘贴路径"
    };
    widgets::line(ui, cx, y, 16.0, hint, theme::font(11.5), theme::FAINT);
}

pub fn show_hover(ui: &Ui, layout: &Layout, app: &mut SliceApp, paths: &[PathBuf]) {
    drop_zone(ui, layout, drag_amount(ui, true), 0.0);
    let cx = layout.content.center().x;
    let title = if paths.is_empty() {
        "松开以添加"
    } else {
        app.hover.title(paths)
    };
    let subtitle = match paths {
        [] => String::new(),
        [one] => {
            let name = one
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            widgets::middle_ellipsis(ui, &name, theme::font(12.5), 320.0)
        }
        many => format!("{} 个文件", many.len()),
    };
    let mut y = layout.content.center().y - 88.0 / 2.0;
    icons::draw(
        ui.painter(),
        Icon::Tray,
        pos2(cx, y + 14.0),
        28.0,
        1.5,
        theme::INK,
    );
    y += 28.0 + 14.0;
    widgets::line(ui, cx, y, 22.0, title, theme::bold(16.0), theme::INK);
    y += 22.0 + 6.0;
    widgets::line(ui, cx, y, 18.0, &subtitle, theme::font(12.5), theme::MUTED);
}
