//! 全部自绘界面。

pub mod fonts;
pub mod icons;
pub mod screens;
pub mod theme;
pub mod titlebar;
pub mod toast;
pub mod widgets;

use std::path::PathBuf;

use eframe::egui::{Rect, pos2, vec2};
use slice_core::detect::{Job, detect};

pub const WINDOW_SIZE: [f32; 2] = [420.0, 300.0];

/// §5.4 的坐标。macOS 标题栏矮 4，内容整体上移 4。
pub struct Layout {
    pub window: Rect,
    pub titlebar: Rect,
    pub content: Rect,
    pub footer: Rect,
    /// 设置页用的扩展内容区。
    pub settings: Rect,
}

impl Layout {
    pub fn new(window: Rect) -> Self {
        let bar = if cfg!(target_os = "macos") {
            36.0
        } else {
            40.0
        };
        let o = window.min;
        let content = Rect::from_min_size(o + vec2(20.0, bar + 4.0), vec2(380.0, 216.0));
        Self {
            window,
            titlebar: Rect::from_min_size(o, vec2(window.width(), bar)),
            content,
            footer: Rect::from_min_size(
                pos2(content.left(), content.bottom() + 4.0),
                vec2(380.0, 28.0),
            ),
            settings: Rect::from_min_max(content.min, pos2(content.right(), o.y + 292.0)),
        }
    }
}

/// 拖动悬停时的识别结果，同一批文件只识别一次。
#[derive(Default)]
pub struct HoverCache {
    paths: Vec<PathBuf>,
    title: &'static str,
}

impl HoverCache {
    pub fn title(&mut self, paths: &[PathBuf]) -> &'static str {
        if self.title.is_empty() || self.paths != paths {
            self.paths = paths.to_vec();
            self.title = match detect(paths) {
                Ok(d) if d.jobs.iter().all(|j| matches!(j, Job::Split { .. })) => "松开以切割",
                Ok(d) if d.jobs.iter().all(|j| matches!(j, Job::Merge(_))) => "松开以拼装",
                _ => "松开以添加",
            };
        }
        self.title
    }

    pub fn clear(&mut self) {
        self.title = "";
    }
}
