use eframe::egui::{Rect, Ui, pos2, vec2};
use slice_core::config::Config;
use slice_core::detect::Job;
use slice_core::size;

use crate::app::Action;
use crate::ui::{Layout, theme, widgets};

pub fn show(ui: &Ui, layout: &Layout, jobs: &[Job], config: &Config, actions: &mut Vec<Action>) {
    let chunk = config.chunk_bytes();
    let parts: u64 = jobs
        .iter()
        .map(|j| match j {
            Job::Split { size, .. } if *size > chunk => size.div_ceil(chunk),
            _ => 0,
        })
        .sum();
    let cx = layout.content.center().x;
    // 22 + 6 + 18 + 18 + 34
    let mut y = layout.content.center().y - 98.0 / 2.0;
    let title = format!("将生成 {} 个分片", size::group_digits(parts));
    widgets::line(ui, cx, y, 22.0, &title, theme::bold(16.0), theme::INK);
    y += 22.0 + 6.0;
    let note = if parts > config.confirm_parts_over {
        format!("当前分片大小 {}，数量较多", size::exact(chunk))
    } else {
        format!("当前分片大小 {}", size::exact(chunk))
    };
    widgets::line(ui, cx, y, 18.0, &note, theme::font(12.5), theme::INK_2);
    y += 18.0 + 18.0;

    let a = widgets::pill_width(ui, "继续切割");
    let b = widgets::pill_width(ui, "调整大小");
    let left = cx - (a + 8.0 + b) / 2.0;
    let first = Rect::from_min_size(pos2(left, y), vec2(a, widgets::PILL_HEIGHT));
    let second = Rect::from_min_size(pos2(left + a + 8.0, y), vec2(b, widgets::PILL_HEIGHT));
    if widgets::pill_primary(ui, first, "继续切割").clicked() {
        actions.push(Action::ContinueSplit);
    }
    if widgets::pill_secondary(ui, second, "调整大小").clicked() {
        actions.push(Action::OpenSettings);
    }
}
