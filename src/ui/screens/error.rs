use eframe::egui::{Rect, Ui, pos2, vec2};
use slice_core::SliceError;

use crate::app::Action;
use crate::ui::icons::{self, Icon};
use crate::ui::{Layout, theme, widgets};

pub fn show(ui: &Ui, layout: &Layout, error: &SliceError, actions: &mut Vec<Action>) {
    let cx = layout.content.center().x;
    // 36 + 12 + 22 + 4 + 34(两行说明) + 18 + 34
    let mut y = layout.content.center().y - 160.0 / 2.0;
    icons::draw(
        ui.painter(),
        Icon::Alert,
        pos2(cx, y + 18.0),
        36.0,
        1.5,
        theme::DANGER,
    );
    y += 36.0 + 12.0;
    widgets::line(
        ui,
        cx,
        y,
        22.0,
        error.title(),
        theme::bold(16.0),
        theme::INK,
    );
    y += 22.0 + 4.0;
    let height = widgets::paragraph(
        ui,
        cx,
        y,
        320.0,
        &error.to_string(),
        theme::font(12.0),
        theme::INK_2,
    );
    y += height.max(17.0) + 18.0;

    let w = widgets::pill_width(ui, "返回");
    let rect = Rect::from_min_size(pos2(cx - w / 2.0, y), vec2(w, widgets::PILL_HEIGHT));
    if widgets::pill_primary(ui, rect, "返回").clicked() {
        actions.push(Action::Back);
    }
}
