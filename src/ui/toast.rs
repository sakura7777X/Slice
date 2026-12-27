//! 底部黑色胶囊提示。

use std::time::Duration;

use eframe::egui::{Align2, Color32, Context, CornerRadius, Id, LayerId, Order, Rect, pos2, vec2};

use super::{Layout, theme};

const FADE_IN: f64 = 0.15;
const HOLD: f64 = 2.2;
const FADE_OUT: f64 = 0.25;

#[derive(Default)]
pub struct Toast {
    text: String,
    /// 第一次画出来的时间；`None` 表示还没画过。
    since: Option<f64>,
}

impl Toast {
    pub fn show(&mut self, text: impl Into<String>) {
        self.text = text.into();
        self.since = None;
    }

    pub fn paint(&mut self, ctx: &Context, layout: &Layout) {
        if self.text.is_empty() {
            return;
        }
        let now = ctx.input(|i| i.time);
        let since = *self.since.get_or_insert(now);
        let t = now - since;
        let alpha = if t < FADE_IN {
            t / FADE_IN
        } else if t < FADE_IN + HOLD {
            1.0
        } else {
            1.0 - (t - FADE_IN - HOLD) / FADE_OUT
        };
        if t >= FADE_IN + HOLD + FADE_OUT {
            self.text.clear();
            return;
        }
        if t < FADE_IN || t >= FADE_IN + HOLD {
            ctx.request_repaint();
        } else {
            ctx.request_repaint_after(Duration::from_secs_f64(FADE_IN + HOLD - t));
        }

        let mut painter = ctx.layer_painter(LayerId::new(Order::Foreground, Id::unique("toast")));
        painter.set_opacity(alpha.clamp(0.0, 1.0) as f32);
        let galley = painter.layout(
            self.text.clone(),
            theme::font(12.0),
            Color32::WHITE,
            layout.content.width() - 28.0,
        );
        let size = vec2(galley.size().x + 28.0, (galley.size().y + 10.0).max(28.0));
        let center_x = layout.window.center().x;
        let bottom = layout.content.bottom();
        let rect = Rect::from_min_size(pos2(center_x - size.x / 2.0, bottom - size.y), size);
        painter.rect_filled(rect, CornerRadius::same(14), theme::INK);
        let text_rect = Align2::CENTER_CENTER.anchor_size(rect.center(), galley.size());
        painter.galley(text_rect.min, galley, Color32::WHITE);
    }
}
