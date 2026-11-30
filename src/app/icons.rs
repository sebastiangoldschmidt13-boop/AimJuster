// SPDX-License-Identifier: MIT
//! Minimal line icons drawn in code (one stroke weight, rounded ends), so they stay sharp at any
//! size, follow the design's colours and cost nothing to load.

use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, Vec2};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Home,
    Path,
    Target,
    Calendar,
    Trophy,
    Shield,
    Chart,
    Mouse,
    Keyboard,
    Gamepad,
    Gear,
    Brush,
    Info,
    Play,
    User,
    Users,
    Star,
    Flame,
    Bolt,
    Cube,
    Chat,
    Sliders,
    Curve,
    Check,
    Grid,
    Wrench,
    Bookmark,
    Crosshair,
    Font,
    Panel,
    Help,
    Mic,
}

/// Draw `icon` in `rect` (square works best) with `col`.
pub fn draw(p: &Painter, rect: Rect, icon: Icon, col: Color32) {
    let s = rect.width().min(rect.height());
    let c = rect.center();
    let w = (s * 0.09).max(1.3);
    let st = Stroke::new(w, col);
    let at = |x: f32, y: f32| Pos2::new(c.x + x * s * 0.5, c.y + y * s * 0.5);
    let poly = |pts: &[(f32, f32)], closed: bool| {
        let v: Vec<Pos2> = pts.iter().map(|(x, y)| at(*x, *y)).collect();
        if closed {
            Shape::closed_line(v, st)
        } else {
            Shape::line(v, st)
        }
    };
    let r = |k: f32| s * 0.5 * k;
    match icon {
        Icon::Home => {
            p.add(poly(&[(-0.75, -0.05), (0.0, -0.7), (0.75, -0.05)], false));
            p.add(poly(&[(-0.55, -0.2), (-0.55, 0.7), (0.55, 0.7), (0.55, -0.2)], false));
        }
        Icon::Path => {
            p.add(poly(&[(-0.6, 0.65), (-0.6, 0.15), (0.6, -0.15), (0.6, -0.65)], false));
            p.circle_filled(at(-0.6, 0.65), w * 1.2, col);
            p.circle_stroke(at(0.6, -0.65), r(0.16), st);
        }
        Icon::Target => {
            p.circle_stroke(c, r(0.62), st);
            p.circle_filled(c, w * 1.1, col);
            for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                p.line_segment([at(dx * 0.4, dy * 0.4), at(dx * 0.85, dy * 0.85)], st);
            }
        }
        Icon::Calendar => {
            p.rect_stroke(Rect::from_min_max(at(-0.7, -0.5), at(0.7, 0.7)), r(0.12), st);
            p.line_segment([at(-0.7, -0.15), at(0.7, -0.15)], st);
            p.line_segment([at(-0.35, -0.75), at(-0.35, -0.35)], st);
            p.line_segment([at(0.35, -0.75), at(0.35, -0.35)], st);
            p.circle_filled(at(0.25, 0.3), w * 1.3, col);
        }
        Icon::Trophy => {
            p.add(poly(&[(-0.45, -0.7), (0.45, -0.7), (0.4, -0.1), (0.0, 0.2), (-0.4, -0.1)], true));
            p.add(poly(&[(-0.45, -0.55), (-0.75, -0.55), (-0.65, -0.2), (-0.4, -0.1)], false));
            p.add(poly(&[(0.45, -0.55), (0.75, -0.55), (0.65, -0.2), (0.4, -0.1)], false));
            p.line_segment([at(0.0, 0.2), at(0.0, 0.5)], st);
            p.line_segment([at(-0.35, 0.7), at(0.35, 0.7)], st);
        }
        Icon::Shield => {
            p.add(poly(&[(0.0, -0.75), (0.65, -0.5), (0.55, 0.25), (0.0, 0.75), (-0.55, 0.25), (-0.65, -0.5)], true));
            p.add(poly(&[(-0.25, 0.0), (-0.05, 0.2), (0.3, -0.2)], false));
        }
        Icon::Chart => {
            p.add(poly(&[(-0.75, 0.55), (-0.3, 0.05), (0.05, 0.3), (0.7, -0.5)], false));
            p.add(poly(&[(0.35, -0.5), (0.7, -0.5), (0.7, -0.15)], false));
        }
        Icon::Mouse => {
            p.rect_stroke(Rect::from_center_size(c, Vec2::new(s * 0.62, s * 0.92)), r(0.3), st);
            p.line_segment([at(0.0, -0.45), at(0.0, -0.15)], st);
        }
        Icon::Keyboard => {
            p.rect_stroke(Rect::from_min_max(at(-0.85, -0.45), at(0.85, 0.45)), r(0.12), st);
            for (x, y) in [(-0.5, -0.12), (-0.15, -0.12), (0.2, -0.12), (0.5, -0.12)] {
                p.circle_filled(at(x, y), w * 0.9, col);
            }
            p.line_segment([at(-0.4, 0.2), at(0.4, 0.2)], st);
        }
        Icon::Gamepad => {
            p.add(poly(&[(-0.85, 0.2), (-0.65, -0.35), (0.65, -0.35), (0.85, 0.2), (0.6, 0.45), (0.3, 0.15), (-0.3, 0.15), (-0.6, 0.45)], true));
            p.line_segment([at(-0.5, -0.1), at(-0.2, -0.1)], st);
            p.line_segment([at(-0.35, -0.25), at(-0.35, 0.05)], st);
            p.circle_filled(at(0.35, -0.1), w * 1.1, col);
        }
        Icon::Gear => {
            p.circle_stroke(c, r(0.28), st);
            for i in 0..8 {
                let a = i as f32 / 8.0 * std::f32::consts::TAU;
                p.line_segment([at(a.cos() * 0.48, a.sin() * 0.48), at(a.cos() * 0.75, a.sin() * 0.75)], st);
            }
        }
        Icon::Brush => {
            p.add(poly(&[(0.7, -0.75), (-0.05, 0.1)], false));
            p.add(poly(&[(-0.05, 0.1), (-0.35, 0.05), (-0.55, 0.3), (-0.75, 0.75), (-0.3, 0.55), (-0.1, 0.35), (-0.05, 0.1)], true));
        }
        Icon::Info => {
            p.circle_stroke(c, r(0.7), st);
            p.line_segment([at(0.0, -0.05), at(0.0, 0.4)], st);
            p.circle_filled(at(0.0, -0.32), w * 1.1, col);
        }
        Icon::Mic => {
            p.rect_stroke(Rect::from_min_max(at(-0.25, -0.75), at(0.25, 0.2)), s * 0.12, st);
            p.add(Shape::line((0..=12).map(|i| {
                let a = std::f32::consts::PI * i as f32 / 12.0;
                at(-0.48 * a.cos(), -0.05 + 0.4 * a.sin())
            }).collect(), st));
            p.line_segment([at(0.0, 0.35), at(0.0, 0.75)], st);
            p.line_segment([at(-0.3, 0.75), at(0.3, 0.75)], st);
        }
        Icon::Help => {
            p.circle_stroke(c, r(0.7), st);
            p.add(Shape::line((0..=10).map(|i| {
                let a = std::f32::consts::PI * (1.05 - 1.35 * i as f32 / 10.0);
                at(0.24 * a.cos(), -0.2 - 0.22 * a.sin())
            }).chain([at(0.0, 0.12)]).collect(), st));
            p.circle_filled(at(0.0, 0.4), w * 1.1, col);
        }
        Icon::Play => {
            p.add(Shape::convex_polygon(vec![at(-0.35, -0.55), at(0.6, 0.0), at(-0.35, 0.55)], col, Stroke::NONE));
        }
        Icon::User => {
            p.circle_stroke(at(0.0, -0.3), r(0.3), st);
            p.add(poly(&[(-0.65, 0.75), (-0.5, 0.25), (0.5, 0.25), (0.65, 0.75)], false));
        }
        Icon::Users => {
            p.circle_stroke(at(-0.25, -0.3), r(0.25), st);
            p.add(poly(&[(-0.75, 0.7), (-0.6, 0.25), (0.1, 0.25), (0.25, 0.7)], false));
            p.circle_stroke(at(0.4, -0.4), r(0.2), st);
            p.add(poly(&[(0.3, 0.05), (0.7, 0.05), (0.85, 0.45)], false));
        }
        Icon::Star => {
            let mut v = Vec::new();
            for i in 0..10 {
                let a = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
                let k = if i % 2 == 0 { 0.8 } else { 0.35 };
                v.push(at(a.cos() * k, a.sin() * k));
            }
            p.add(Shape::closed_line(v, st));
        }
        Icon::Flame => {
            p.add(poly(&[(0.0, 0.75), (-0.5, 0.3), (-0.35, -0.2), (-0.1, 0.05), (0.0, -0.75), (0.4, -0.1), (0.5, 0.3)], true));
        }
        Icon::Bolt => {
            p.add(poly(&[(0.15, -0.8), (-0.45, 0.1), (0.0, 0.1), (-0.15, 0.8), (0.45, -0.1), (0.0, -0.1)], true));
        }
        Icon::Cube => {
            p.add(poly(&[(0.0, -0.75), (0.65, -0.4), (0.65, 0.4), (0.0, 0.75), (-0.65, 0.4), (-0.65, -0.4)], true));
            p.add(poly(&[(-0.65, -0.4), (0.0, -0.05), (0.65, -0.4)], false));
            p.line_segment([at(0.0, -0.05), at(0.0, 0.75)], st);
        }
        Icon::Sliders => {
            for (i, k) in [(-0.45f32, -0.2f32), (0.0, 0.35), (0.45, -0.05)] {
                p.line_segment([at(i, -0.75), at(i, 0.75)], st);
                p.circle_filled(at(i, k), w * 1.35, col);
            }
        }
        Icon::Curve => {
            let pts: Vec<(f32, f32)> = (0..=12)
                .map(|i| {
                    let x = -0.75 + 1.5 * i as f32 / 12.0;
                    let t = (x + 0.75) / 1.5;
                    (x, 0.7 - 1.4 * t * t)
                })
                .collect();
            p.add(poly(&pts, false));
            p.add(poly(&[(-0.8, -0.8), (-0.8, 0.8), (0.8, 0.8)], false));
        }
        Icon::Check => {
            p.circle_stroke(c, r(0.7), st);
            p.add(poly(&[(-0.32, 0.0), (-0.08, 0.25), (0.35, -0.22)], false));
        }
        Icon::Grid => {
            for (x, y) in [(-0.4, -0.4), (0.4, -0.4), (-0.4, 0.4), (0.4, 0.4)] {
                p.rect_stroke(Rect::from_center_size(at(x, y), Vec2::splat(s * 0.3)), r(0.08), st);
            }
        }
        Icon::Wrench => {
            p.add(poly(&[(-0.65, 0.65), (0.1, -0.1)], false));
            p.circle_stroke(at(0.35, -0.35), r(0.32), st);
        }
        Icon::Bookmark => {
            p.add(poly(&[(-0.45, -0.75), (0.45, -0.75), (0.45, 0.75), (0.0, 0.35), (-0.45, 0.75)], true));
        }
        Icon::Crosshair => {
            for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                p.line_segment([at(dx * 0.25, dy * 0.25), at(dx * 0.8, dy * 0.8)], st);
            }
            p.circle_filled(c, w * 0.9, col);
        }
        Icon::Font => {
            p.add(poly(&[(-0.7, 0.7), (-0.25, -0.7), (0.2, 0.7)], false));
            p.line_segment([at(-0.5, 0.2), at(0.0, 0.2)], st);
            p.circle_stroke(at(0.5, 0.45), r(0.25), st);
            p.line_segment([at(0.75, 0.15), at(0.75, 0.72)], st);
        }
        Icon::Panel => {
            p.rect_stroke(Rect::from_min_max(at(-0.8, -0.65), at(0.8, 0.65)), r(0.14), st);
            p.line_segment([at(-0.25, -0.65), at(-0.25, 0.65)], st);
        }
        Icon::Chat => {
            p.add(poly(&[(-0.75, -0.6), (0.75, -0.6), (0.75, 0.35), (-0.15, 0.35), (-0.5, 0.7), (-0.45, 0.35), (-0.75, 0.35)], true));
        }
    }
}

/// An icon as a widget of the given size (no interaction).
pub fn show(ui: &mut egui::Ui, icon: Icon, size: f32, col: Color32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    draw(ui.painter(), rect.shrink(size * 0.08), icon, col);
    resp
}
