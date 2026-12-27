//! 用 painter 画线条图标，不用图标字体。

use std::f32::consts::{FRAC_PI_2, TAU};

use eframe::egui::{Color32, Painter, Pos2, Shape, Stroke, pos2, vec2};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Tray,
    Check,
    Alert,
    Gear,
    Minimize,
    Close,
    Back,
}

pub fn draw(painter: &Painter, icon: Icon, center: Pos2, size: f32, width: f32, color: Color32) {
    let stroke = Stroke::new(width, color);
    // 以图标边长为单位的坐标，(0,0) 是中心。
    let p = |x: f32, y: f32| center + vec2(x, y) * size;
    let line = |points: Vec<Pos2>| {
        painter.add(Shape::line(points, stroke));
    };
    match icon {
        Icon::Tray => {
            line(vec![p(0.0, -0.44), p(0.0, 0.14)]);
            line(vec![p(-0.2, -0.06), p(0.0, 0.14), p(0.2, -0.06)]);
            line(vec![
                p(-0.44, 0.12),
                p(-0.44, 0.36),
                p(-0.36, 0.44),
                p(0.36, 0.44),
                p(0.44, 0.36),
                p(0.44, 0.12),
            ]);
        }
        Icon::Check => {
            painter.circle_stroke(center, size * 0.46, stroke);
            line(vec![p(-0.2, 0.01), p(-0.05, 0.16), p(0.22, -0.13)]);
        }
        Icon::Alert => {
            painter.circle_stroke(center, size * 0.46, stroke);
            line(vec![p(0.0, -0.22), p(0.0, 0.07)]);
            painter.circle_filled(p(0.0, 0.22), width * 0.9, color);
        }
        Icon::Gear => {
            painter.circle_stroke(center, size * 0.32, stroke);
            for i in 0..6 {
                let a = TAU * i as f32 / 6.0 - FRAC_PI_2;
                let dir = vec2(a.cos(), a.sin());
                line(vec![center + dir * size * 0.32, center + dir * size * 0.55]);
            }
        }
        Icon::Minimize => line(vec![p(-0.5, 0.0), p(0.5, 0.0)]),
        Icon::Close => {
            line(vec![p(-0.45, -0.45), p(0.45, 0.45)]);
            line(vec![p(-0.45, 0.45), p(0.45, -0.45)]);
        }
        Icon::Back => line(vec![
            pos2(center.x + size * 0.2, center.y - size * 0.4),
            pos2(center.x - size * 0.2, center.y),
            pos2(center.x + size * 0.2, center.y + size * 0.4),
        ]),
    }
}
