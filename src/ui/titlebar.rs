//! 自绘标题栏：和内容区同色，没有分割线。

use eframe::egui::{Align2, Id, PointerButton, Rect, Sense, Ui, pos2, vec2};

use super::icons::Icon;
use super::{Layout, theme, widgets};
use crate::app::{Action, SliceApp};

const BUTTON: [f32; 2] = [32.0, 28.0];

pub fn show(ui: &Ui, layout: &Layout, app: &SliceApp, actions: &mut Vec<Action>) {
    let bar = layout.titlebar;
    // 先注册拖动区域，再画按钮：后注册的控件优先响应点击。
    let drag = ui.interact(bar, Id::unique("titlebar_drag"), Sense::click_and_drag());
    if drag.drag_started_by(PointerButton::Primary) {
        actions.push(Action::StartDrag);
    }

    let mac = cfg!(target_os = "macos");
    let settings = app.settings.is_some();
    let title_x = bar.left() + if mac { 80.0 } else { 16.0 };
    let title = match (settings, mac) {
        (true, _) => "设置",
        (false, false) => "Slice",
        (false, true) => "",
    };
    ui.painter().text(
        pos2(title_x, bar.center().y),
        Align2::LEFT_CENTER,
        title,
        theme::font(13.0),
        theme::TITLE_INK,
    );

    let mut right = bar.right() - 8.0;
    let mut slot = |width: f32| {
        let rect = Rect::from_min_size(
            pos2(right - width, bar.center().y - BUTTON[1] / 2.0),
            vec2(width, BUTTON[1]),
        );
        right -= width + 2.0;
        rect
    };
    if !mac {
        if widgets::icon_button(ui, slot(BUTTON[0]), Icon::Close, true).clicked() {
            actions.push(Action::Close);
        }
        if widgets::icon_button(ui, slot(BUTTON[0]), Icon::Minimize, true).clicked() {
            actions.push(Action::Minimize);
        }
    }
    if settings {
        if widgets::back_button(ui, slot(48.0)).clicked() {
            actions.push(Action::CloseSettings);
        }
    } else if widgets::icon_button(ui, slot(BUTTON[0]), Icon::Gear, !app.working()).clicked() {
        actions.push(Action::OpenSettings);
    }
}
