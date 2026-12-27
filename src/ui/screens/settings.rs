use eframe::egui::{
    Align2, CornerRadius, Frame, Id, Margin, Rect, Stroke, StrokeKind, TextEdit, Ui, pos2, vec2,
};
use slice_core::config::OutputLocation;
use slice_core::size::{GB, MB};

use crate::app::{Action, SliceApp, UNITS};
use crate::ui::{Layout, theme, widgets};

const ROW: f32 = 40.0;

/// (文字, 字节数, 输入框里的数字, 单位下标)
const PRESETS: [(&str, u64, &str, usize); 4] = [
    ("25 MB", 25 * MB, "25", 0),
    ("100 MB", 100 * MB, "100", 0),
    ("1 GB", GB, "1", 1),
    ("4095 MB · FAT32", 4095 * MB, "4095", 0),
];

fn label(ui: &Ui, layout: &Layout, cy: f32, text: &str) {
    ui.painter().text(
        pos2(layout.settings.left() + 2.0, cy),
        Align2::LEFT_CENTER,
        text,
        theme::font(12.5),
        theme::INK_2,
    );
}

pub fn show(ui: &mut Ui, layout: &Layout, app: &mut SliceApp, actions: &mut Vec<Action>) {
    let Some(state) = &mut app.settings else {
        return;
    };
    let area = layout.settings;
    let right = area.right();
    let mut y = area.top();

    // 分片大小
    let cy = y + ROW / 2.0;
    label(ui, layout, cy, "分片大小");
    let mut unit = state.unit;
    let (unit_left, unit_changed) = widgets::segmented(ui, right, cy, "unit", &mut unit, &UNITS);
    let field = Rect::from_min_size(pos2(unit_left - 8.0 - 84.0, cy - 14.0), vec2(84.0, 28.0));
    let id = Id::unique("chunk_input");
    let focused = ui.memory(|m| m.has_focus(id));
    let border = if state.invalid {
        theme::DANGER
    } else if focused {
        theme::INK
    } else {
        theme::FIELD_BORDER
    };
    ui.painter().rect_stroke(
        field,
        CornerRadius::same(8),
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );
    let edit = ui.put(
        field.shrink(2.0),
        TextEdit::singleline(&mut state.number)
            .id(id)
            .frame(Frame::NONE)
            .font(theme::font(12.5))
            .text_color(theme::INK)
            .align(Align2::CENTER_CENTER)
            .char_limit(10)
            .margin(Margin::ZERO),
    );
    state.unit = unit;
    if edit.changed() || unit_changed {
        actions.push(Action::ChunkEdited);
    }
    y += ROW;

    // 常用大小
    let current = app.config.chunk_bytes();
    let widths: Vec<f32> = PRESETS
        .iter()
        .map(|p| widgets::chip_width(ui, p.0))
        .collect();
    let mut x = right - widths.iter().sum::<f32>() - 6.0 * (PRESETS.len() - 1) as f32;
    for ((text, bytes, number, preset_unit), w) in PRESETS.into_iter().zip(widths) {
        let rect = Rect::from_min_size(pos2(x, y + 2.0), vec2(w, 24.0));
        let selected = !state.invalid && current == bytes;
        if widgets::chip(ui, rect, text, selected).clicked() {
            state.number = number.to_string();
            state.unit = preset_unit;
            // 点了预设就让输入框失去焦点，免得光标停在旧位置。
            ui.memory_mut(|m| m.surrender_focus(id));
            actions.push(Action::ChunkEdited);
        }
        x += w + 6.0;
    }
    y += 30.0;

    // 输出位置
    let cy = y + ROW / 2.0;
    label(ui, layout, cy, "输出位置");
    let mut location = match app.config.output_location {
        OutputLocation::App => 0,
        OutputLocation::Source => 1,
    };
    let (_, changed) = widgets::segmented(
        ui,
        right,
        cy,
        "location",
        &mut location,
        &["程序目录", "源文件旁"],
    );
    if changed {
        app.config.output_location = if location == 0 {
            OutputLocation::App
        } else {
            OutputLocation::Source
        };
        actions.push(Action::SettingChanged);
    }
    y += ROW;

    // 两个开关
    let mut switch = |ui: &Ui, y: f32, text: &str, value: &mut bool| {
        let cy = y + ROW / 2.0;
        label(ui, layout, cy, text);
        let [w, h] = widgets::TOGGLE_SIZE;
        let rect = Rect::from_min_size(pos2(right - w, cy - h / 2.0), vec2(w, h));
        if widgets::toggle(ui, rect, text, value) {
            actions.push(Action::SettingChanged);
        }
    };
    switch(
        ui,
        y,
        "完成后打开文件夹",
        &mut app.config.open_folder_when_done,
    );
    y += ROW;
    switch(ui, y, "拼装时校验", &mut app.config.verify_on_merge);

    // 底部：配置文件和当前 ROOT
    let bottom = area.bottom() - 14.0;
    let open = widgets::text_link(
        ui,
        pos2(area.left() + 2.0, bottom),
        Align2::LEFT_CENTER,
        "打开配置文件",
        12.0,
        theme::INK_2,
        theme::INK,
    );
    if open.clicked() {
        actions.push(Action::OpenConfig);
    }
    let path = widgets::middle_ellipsis(
        ui,
        &app.root.path.display().to_string(),
        theme::font(11.5),
        250.0,
    );
    ui.painter().text(
        pos2(right, bottom),
        Align2::RIGHT_CENTER,
        path,
        theme::font(11.5),
        theme::INK_3,
    );
    if let Some(reason) = app.root.fallback {
        ui.painter().text(
            pos2(right, bottom - 17.0),
            Align2::RIGHT_CENTER,
            format!("{reason}，改用「文稿/Slice」"),
            theme::font(11.5),
            theme::INK_3,
        );
    }
}
