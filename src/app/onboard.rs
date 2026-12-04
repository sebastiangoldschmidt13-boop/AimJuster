// SPDX-License-Identifier: MIT
//! Shared motion for the first-start screens (welcome, quick setup): a soft moving light behind
//! them, entrances that glide up one after another, a labelled progress track, and the animated
//! check at the end. These screens are short, so they may repaint smoothly; everything settles
//! (and stops repainting) with Reduce motion on.

use super::theme::*;
use egui::{pos2, vec2, Color32, Pos2, Rect, Stroke};

pub fn ease(k: f32) -> f32 {
    1.0 - (1.0 - k.clamp(0.0, 1.0)).powi(3)
}

/// A softly drifting light behind the screen (two accent glows and a faint dot field).
pub fn ambient(ctx: &egui::Context, acc: Color32, t: f64, still: bool) {
    let area = ctx.screen_rect();
    let p = ctx.layer_painter(egui::LayerId::background());
    p.rect_filled(area, 0.0, BG());
    let t = if still { 0.0 } else { t as f32 };
    let (w, h) = (area.width(), area.height());
    // 3D hover: the far light moves a little with the mouse, the near one more (parallax).
    let m = if tilt_on() && !still { ctx.input(|i| i.pointer.hover_pos()).map(|p| vec2((p.x - area.center().x) / w, (p.y - area.center().y) / h)).unwrap_or(vec2(0.0, 0.0)) } else { vec2(0.0, 0.0) };
    let mm = ctx.animate_value_with_time(egui::Id::new("aj-amb-mx"), m.x, 0.4);
    let my = ctx.animate_value_with_time(egui::Id::new("aj-amb-my"), m.y, 0.4);
    let at = |fx: f32, fy: f32| pos2(area.left() + fx * w - mm * 40.0, area.top() + fy * h - my * 30.0);
    let r = w.max(h) * 0.42;
    soft_blob(&p, at(0.22 + 0.05 * (t * 0.13).sin(), 0.25 + 0.06 * (t * 0.11).cos()), r, acc, 0.22);
    soft_blob(&p, at(0.82 + 0.05 * (t * 0.09).cos(), 0.78 + 0.05 * (t * 0.12).sin()), r * 0.85, hue_shift(acc, 50.0), 0.16);
    // Dot field drifting very slowly upward (depth without distraction).
    let step = 46.0;
    let off = (t * 6.0) % step;
    let col = see_through(TEXT(), 0.05);
    // One mesh of tiny squares (hundreds of separate circles cost far more to draw).
    let mut m = egui::Mesh::default();
    let mut y = area.top() - off;
    while y < area.bottom() {
        let mut x = area.left() + ((y / step) as i32 % 2) as f32 * step * 0.5;
        while x < area.right() {
            m.add_colored_rect(Rect::from_center_size(pos2(x, y), vec2(2.0, 2.0)), col);
            x += step;
        }
        y += step;
    }
    p.add(m);
    if !still {
        ctx.request_repaint_after(std::time::Duration::from_millis(33));
    }
}

/// How far an element that starts `delay` seconds after `since` has come in (0..1, eased).
pub fn entrance(now: f64, since: f64, delay: f64, still: bool) -> f32 {
    if still {
        return 1.0;
    }
    ease(((now - since - delay) / 0.42) as f32)
}

/// Run `add` faded and lifted by `k` (0 = hidden, 12 px lower; 1 = in place).
pub fn rise<R>(ui: &mut egui::Ui, k: f32, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.scope(|ui| {
        ui.set_opacity(k.max(0.02));
        ui.add_space((1.0 - k) * 12.0);
        add(ui)
    })
    .inner
}

/// A labelled progress track: done steps filled, the current one glowing, the line between them
/// filling as you go (`fill` 0..1 animates the newest part).
pub fn track(ui: &mut egui::Ui, labels: &[String], step: usize, fill: f32, acc: Color32) {
    let w = (ui.available_width() - 40.0).min(620.0);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), egui::Sense::hover());
    let left = rect.center().x - w / 2.0;
    let y = rect.top() + 12.0;
    let n = labels.len().max(2);
    let x_of = |i: usize| left + w * i as f32 / (n - 1) as f32;
    let p = ui.painter();
    p.line_segment([pos2(x_of(0), y), pos2(x_of(n - 1), y)], Stroke::new(3.0, see_through(TEXT(), 0.12)));
    let reached = x_of(step.saturating_sub(1)) + (x_of(step) - x_of(step.saturating_sub(1))) * if step == 0 { 1.0 } else { fill };
    p.line_segment([pos2(x_of(0), y), pos2(reached, y)], Stroke::new(3.0, acc));
    for (i, l) in labels.iter().enumerate() {
        let c = pos2(x_of(i), y);
        let done = i < step;
        let cur = i == step;
        if cur {
            p.circle_filled(c, 11.0, see_through(acc, 0.25));
        }
        p.circle_filled(c, if cur { 7.0 } else { 5.5 }, if done || cur { acc } else { BG() });
        p.circle_stroke(c, if cur { 7.0 } else { 5.5 }, Stroke::new(2.0, if done || cur { acc } else { see_through(TEXT(), 0.3) }));
        p.text(c + vec2(0.0, 13.0), egui::Align2::CENTER_TOP, l, egui::FontId::proportional(11.5), if cur { TEXT() } else { FAINT() });
    }
}

/// The "all set" mark: a ring that sweeps closed, then a check that draws itself, with a few
/// sparks flying out once it completes. `k` is seconds since it started.
pub fn check_mark(p: &egui::Painter, c: Pos2, r: f32, k: f32, acc: Color32) {
    let ring = ease(k / 0.5);
    let pts: Vec<Pos2> = (0..=48)
        .take((ring * 48.0) as usize + 1)
        .map(|i| {
            let a = -std::f32::consts::FRAC_PI_2 + i as f32 / 48.0 * std::f32::consts::TAU;
            c + vec2(a.cos(), a.sin()) * r
        })
        .collect();
    p.circle_filled(c, r * ease((k - 0.3) / 0.4), see_through(acc, 0.18));
    if pts.len() > 1 {
        p.add(egui::Shape::line(pts, Stroke::new(r * 0.12, acc)));
    }
    let chk = ease((k - 0.45) / 0.35);
    let a = c + vec2(-r * 0.42, r * 0.02);
    let b = c + vec2(-r * 0.1, r * 0.32);
    let d = c + vec2(r * 0.45, -r * 0.3);
    let first = (chk * 2.0).min(1.0);
    let second = ((chk - 0.5) * 2.0).clamp(0.0, 1.0);
    if first > 0.0 {
        p.line_segment([a, a + (b - a) * first], Stroke::new(r * 0.14, acc));
    }
    if second > 0.0 {
        p.line_segment([b, b + (d - b) * second], Stroke::new(r * 0.14, acc));
    }
    let burst = (k - 0.8) / 0.6;
    if (0.0..1.0).contains(&burst) {
        let e = ease(burst);
        for i in 0..12 {
            let ang = i as f32 / 12.0 * std::f32::consts::TAU + 0.3;
            let q = c + vec2(ang.cos(), ang.sin()) * r * (1.15 + 0.7 * e);
            p.circle_filled(q, 3.0 * (1.0 - e) + 0.5, see_through(if i % 2 == 0 { acc } else { hue_shift(acc, 60.0) }, 1.0 - e));
        }
    }
}

/// A small spinner for "please wait".
pub fn spinner(p: &egui::Painter, c: Pos2, r: f32, t: f64, col: Color32) {
    let a0 = (t * 5.0) as f32;
    let pts: Vec<Pos2> = (0..=20).map(|i| {
        let a = a0 + i as f32 / 20.0 * 4.4;
        c + vec2(a.cos(), a.sin()) * r
    }).collect();
    p.add(egui::Shape::line(pts, Stroke::new(2.5, col)));
}

pub fn underline(p: &egui::Painter, from: Rect, to: Rect, k: f32, acc: Color32) {
    let e = ease(k);
    let l = from.left() + (to.left() - from.left()) * e;
    let r = from.right() + (to.right() - from.right()) * e;
    p.line_segment([pos2(l, to.bottom() + 3.0), pos2(r, to.bottom() + 3.0)], Stroke::new(2.5, acc));
}
