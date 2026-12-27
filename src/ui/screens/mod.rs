//! 各个屏幕。

mod confirm;
mod done;
mod error;
mod idle;
mod settings;
mod working;

use std::path::PathBuf;

use eframe::egui::{Align2, Ui, pos2};
use slice_core::config::OutputLocation;
use slice_core::size;

use super::{Layout, theme, widgets};
use crate::app::{Action, Screen, SliceApp};

pub fn show(ui: &mut Ui, layout: &Layout, app: &mut SliceApp, actions: &mut Vec<Action>) {
    // 拖动悬停不是单独的状态，看有没有悬停中的文件即可。
    let (hovering, paths) = ui.input(|i| {
        let files = &i.raw.hovered_files;
        let paths: Vec<PathBuf> = files.iter().filter_map(|f| f.path.clone()).collect();
        (!files.is_empty(), paths)
    });
    let hovering = hovering && !app.working();
    if !hovering {
        app.hover.clear();
    }

    if app.settings.is_some() && !hovering {
        settings::show(ui, layout, app, actions);
        return;
    }
    if hovering {
        idle::show_hover(ui, layout, app, &paths);
    } else {
        match &app.screen {
            Screen::Idle => idle::show(ui, layout, actions),
            Screen::Confirm(jobs) => confirm::show(ui, layout, jobs, &app.config, actions),
            Screen::Working(w) => working::show(ui, layout, w, actions),
            Screen::Done(d) => done::show(ui, layout, d, actions),
            Screen::Error(e) => error::show(ui, layout, e, actions),
        }
    }
    footer(ui, layout, app, actions);
}

fn footer(ui: &Ui, layout: &Layout, app: &SliceApp, actions: &mut Vec<Action>) {
    let y = layout.footer.center().y;
    let left = format!("分片大小 {}", size::exact(app.config.chunk_bytes()));
    let right = match app.config.output_location {
        OutputLocation::App => "输出到程序目录",
        OutputLocation::Source => "输出到源文件旁",
    };
    let left_pos = pos2(layout.footer.left() + 2.0, y);
    if app.working() {
        // 任务进行中不能打开设置。
        ui.painter().text(
            left_pos,
            Align2::LEFT_CENTER,
            left,
            theme::font(11.5),
            theme::INK_3,
        );
    } else if widgets::text_link(
        ui,
        left_pos,
        Align2::LEFT_CENTER,
        &left,
        11.5,
        theme::INK_3,
        theme::INK_2,
    )
    .clicked()
    {
        actions.push(Action::OpenSettings);
    }
    if widgets::text_link(
        ui,
        pos2(layout.footer.right() - 2.0, y),
        Align2::RIGHT_CENTER,
        right,
        11.5,
        theme::INK_3,
        theme::INK_2,
    )
    .clicked()
    {
        actions.push(Action::OpenRoot);
    }
}
