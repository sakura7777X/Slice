use std::time::Duration;

use eframe::egui::{Rect, Ui, pos2, vec2};
use slice_core::merge::Verified;
use slice_core::{Phase, size};

use crate::app::{Action, Done};
use crate::ui::icons::{self, Icon};
use crate::ui::{Layout, theme, widgets};

pub fn duration_text(d: Duration) -> String {
    let s = d.as_secs();
    match s {
        0 => "不到 1 秒".into(),
        1..60 => format!("{s} 秒"),
        60..3600 => format!("{} 分 {} 秒", s / 60, s % 60),
        _ => format!("{} 小时 {} 分", s / 3600, s % 3600 / 60),
    }
}

/// "用时 11 秒" / "用时不到 1 秒"。
fn took(d: Duration) -> String {
    if d.as_secs() == 0 {
        "用时不到 1 秒".into()
    } else {
        format!("用时 {}", duration_text(d))
    }
}

pub fn show(ui: &Ui, layout: &Layout, done: &Done, actions: &mut Vec<Action>) {
    let size = size::format(done.total_bytes);
    let time = took(done.elapsed);
    let (title, detail) = if done.jobs > 1 {
        let mut detail = format!("{} 个任务 · {size} · {time}", done.jobs);
        if done.unverified > 0 {
            detail += &format!(" · {} 个未校验", done.unverified);
        }
        ("全部完成", detail)
    } else {
        match done.last.kind {
            Phase::Splitting => (
                "切割完成",
                format!("{} 个分片 · {size} · {time}", done.last.part_count),
            ),
            Phase::Merging => (
                "拼装完成",
                match done.last.verified {
                    Some(Verified::Verified) => format!("已校验 · {size} · {time}"),
                    Some(Verified::Disabled) => format!("未校验（已在设置中关闭）· {size}"),
                    _ => format!("未校验（没有清单文件）· {size}"),
                },
            ),
        }
    };

    let cx = layout.content.center().x;
    // 36 + 12 + 22 + 4 + 17 + 18 + 34
    let mut y = layout.content.center().y - 143.0 / 2.0;
    icons::draw(
        ui.painter(),
        Icon::Check,
        pos2(cx, y + 18.0),
        36.0,
        1.5,
        theme::INK,
    );
    y += 36.0 + 12.0;
    widgets::line(ui, cx, y, 22.0, title, theme::bold(16.0), theme::INK);
    y += 22.0 + 4.0;
    widgets::line(ui, cx, y, 17.0, &detail, theme::font(12.0), theme::MUTED);
    y += 17.0 + 18.0;

    let a = widgets::pill_width(ui, "打开文件夹");
    let b = widgets::pill_width(ui, "继续");
    let left = cx - (a + 8.0 + b) / 2.0;
    let open = Rect::from_min_size(pos2(left, y), vec2(a, widgets::PILL_HEIGHT));
    let again = Rect::from_min_size(pos2(left + a + 8.0, y), vec2(b, widgets::PILL_HEIGHT));
    if widgets::pill_primary(ui, open, "打开文件夹").clicked() {
        actions.push(Action::OpenResult);
    }
    if widgets::pill_secondary(ui, again, "继续").clicked() {
        actions.push(Action::Back);
    }
}
