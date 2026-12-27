#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod platform;
mod ui;

use eframe::egui;

fn main() -> eframe::Result {
    let initial: Vec<std::path::PathBuf> = std::env::args_os()
        .skip(1)
        .filter(|a| !a.to_string_lossy().starts_with("-psn_"))
        .map(Into::into)
        .collect();

    let mut vp = egui::ViewportBuilder::default()
        .with_title("Slice")
        .with_app_id("slice")
        .with_inner_size(ui::WINDOW_SIZE)
        .with_resizable(false)
        .with_maximize_button(false);
    if let Ok(icon) = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")) {
        vp = vp.with_icon(icon);
    }

    #[cfg(target_os = "macos")]
    {
        vp = vp
            .with_fullsize_content_view(true)
            .with_titlebar_shown(false)
            .with_title_shown(false);
    }
    #[cfg(not(target_os = "macos"))]
    {
        vp = vp.with_decorations(false).with_transparent(true);
    }

    let options = eframe::NativeOptions {
        viewport: vp,
        renderer: eframe::Renderer::Glow,
        centered: true,
        ..Default::default()
    };
    let result = eframe::run_native(
        "Slice",
        options,
        Box::new(|cc| Ok(Box::new(app::SliceApp::new(cc, initial)))),
    );
    // 图形界面起不来时（比如显卡驱动太旧）给个提示，别静悄悄地退出。
    if let Err(e) = &result {
        eprintln!("Slice 无法启动：{e}");
        rfd::MessageDialog::new()
            .set_title("Slice 无法启动")
            .set_description(format!("图形界面初始化失败：{e}"))
            .show();
    }
    result
}
