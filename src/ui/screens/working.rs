use std::time::Duration;

use eframe::egui::{Align2, Id, Rect, Ui, pos2, vec2};
use slice_core::{Phase, size};

use crate::app::{Action, Working};
use crate::ui::{Layout, theme, widgets};

use super::done::duration_text;

pub fn show(ui: &Ui, layout: &Layout, w: &Working, actions: &mut Vec<Action>) {
    let cx = layout.content.center().x;
    let queue = w.job_total > 1;
    // [16 + 6] + 20 + 4 + 17 + 16 + 4 + 10 + 16 + 18 + 17
    let height = 122.0 + if queue { 22.0 } else { 0.0 };
    let mut y = layout.content.center().y - height / 2.0;

    if queue {
        let text = format!("任务 {} / {}", w.job_index + 1, w.job_total);
        widgets::line(ui, cx, y, 16.0, &text, theme::font(11.5), theme::INK_3);
        y += 22.0;
    }
    let name = widgets::middle_ellipsis(ui, &w.name, theme::font(14.0), 300.0);
    widgets::line(ui, cx, y, 20.0, &name, theme::font(14.0), theme::INK);
    y += 20.0 + 4.0;

    let verb = match w.kind {
        Phase::Splitting => "正在切割",
        Phase::Merging => "正在拼装",
    };
    let status = if w.part_total > 0 {
        format!("{verb} · 第 {} / {} 片", w.part_index, w.part_total)
    } else {
        verb.to_string()
    };
    widgets::line(ui, cx, y, 17.0, &status, theme::font(12.0), theme::MUTED);
    y += 17.0 + 16.0;

    let fraction = if w.total_bytes > 0 {
        (w.done_bytes as f64 / w.total_bytes as f64) as f32
    } else {
        0.0
    };
    let shown = ui.ctx().animate_value_with_time(
        Id::unique(("progress", w.run, w.job_index)),
        fraction,
        0.15,
    );
    let bar = Rect::from_min_size(pos2(cx - 150.0, y), vec2(300.0, 4.0));
    widgets::progress_bar(ui, bar, shown);
    y += 4.0 + 10.0;

    let mut stats = format!(
        "{} / {}",
        size::format(w.done_bytes),
        size::format(w.total_bytes)
    );
    // 开始后的第 1 秒数据还不稳，不显示速度。
    if let Some(speed) = w.speed.filter(|s| *s >= 1.0)
        && w.started.elapsed() >= Duration::from_secs(1)
    {
        let left = w.total_bytes.saturating_sub(w.done_bytes) as f64 / speed;
        stats += &format!(
            " · {}/s · 剩余 {}",
            size::format(speed as u64),
            duration_text(Duration::from_secs_f64(left.ceil().max(1.0)))
        );
    }
    widgets::line(ui, cx, y, 16.0, &stats, theme::font(11.5), theme::INK_3);
    y += 16.0 + 18.0;

    let cancel = widgets::text_link(
        ui,
        pos2(cx, y + 8.0),
        Align2::CENTER_CENTER,
        "取消",
        12.0,
        theme::INK_2,
        theme::INK,
    );
    if cancel.clicked() {
        actions.push(Action::Cancel);
    }
}
