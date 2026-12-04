// SPDX-License-Identifier: MIT
//! Charts drawn with egui's painter: the polar "by direction" chart and a simple before/after bar.

use crate::app::theme::*;
use aimjuster::core::fit::DirBin;
use egui::{pos2, vec2, Align2, Color32, FontId, Pos2, Sense, Shape, Stroke};

pub struct Layer<'a> {
    pub label: &'a str,
    pub color: Color32,
    pub dashed: bool,
    /// Value by screen angle in degrees, 1.0 = the reference ring.
    pub f: &'a dyn Fn(f64) -> f64,
}

/// How far from 1.0 the outer ring reaches (0.2 = ±20%).
const SPAN: f64 = 0.2;

fn radius_for(v: f64, r: f32) -> f32 {
    let t = ((v - 1.0) / SPAN).clamp(-1.0, 1.0) as f32;
    r * (0.62 + 0.38 * t).max(0.06)
}

/// Polar chart. Angles follow the screen: 0° right, 90° down, 180° left, 270° up.
pub fn polar(ui: &mut egui::Ui, size: f32, layers: &[Layer], bins: Option<&[DirBin]>, bins_color: Color32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(size, size + 26.0), Sense::hover());
    let p = ui.painter_at(rect);
    let c = pos2(rect.center().x, rect.top() + size / 2.0);
    let r = size / 2.0 - 30.0;
    // 3D hover: the chart turns toward the mouse; every point goes through `tp`.
    let tl = tilt(ui.ctx(), resp.id.with("polar-tilt"), egui::Rect::from_center_size(c, vec2(size, size)), 14.0);
    let tp = |q: Pos2| tl.project(c, q);
    let ring = |rr: f32| -> Vec<Pos2> { (0..=72).map(|i| tp(c + vec2((i as f32 * 5.0).to_radians().cos(), (i as f32 * 5.0).to_radians().sin()) * rr)).collect() };
    if tl.active() {
        // A faint plate under the chart, so the turn reads as depth.
        let plate = ring(r + 8.0);
        p.add(Shape::convex_polygon(plate, see_through(TEXT(), 0.03 * tl.lift), Stroke::NONE));
    }
    // Rings: -20, -10, 0, +10, +20 %.
    for (v, label) in [(0.8, "−20%"), (0.9, "−10%"), (1.0, "0"), (1.1, "+10%"), (1.2, "+20%")] {
        let rr = radius_for(v, r);
        let main = (v - 1.0f64).abs() < 1e-9;
        p.add(Shape::line(ring(rr), Stroke::new(if main { 1.4 } else { 1.0 }, if main { cl(70, 82, 104, FAINT()) } else { cl(34, 41, 56, LINE()) })));
        p.text(tp(c + vec2(4.0, -rr - 1.0)), Align2::LEFT_BOTTOM, label, FontId::proportional(10.5), FAINT());
    }
    for k in 0..8 {
        let a = (k as f32 * 45.0).to_radians();
        let d = vec2(a.cos(), a.sin());
        p.line_segment([tp(c + d * radius_for(0.8, r) * 0.6), tp(c + d * (r + 4.0))], Stroke::new(1.0, cl(30, 37, 51, LINE())));
    }
    for (a, name) in [(0.0f32, "Right"), (90.0, "Down"), (180.0, "Left"), (270.0, "Up")] {
        let rad = a.to_radians();
        let at = tp(c + vec2(rad.cos(), rad.sin()) * (r + 16.0));
        p.text(at, Align2::CENTER_CENTER, name, FontId::proportional(12.0), DIM());
    }
    // Layers.
    for layer in layers {
        let pts: Vec<Pos2> = (0..=360)
            .map(|i| {
                let a = i as f64;
                let rr = radius_for((layer.f)(a), r);
                let rad = (a as f32).to_radians();
                tp(c + vec2(rad.cos(), rad.sin()) * rr)
            })
            .collect();
        if layer.dashed {
            p.extend(Shape::dashed_line(&pts, Stroke::new(1.6, layer.color), 6.0, 5.0));
        } else {
            p.add(Shape::line(pts.clone(), Stroke::new(2.4, layer.color)));
            let fill: Vec<Pos2> = pts.iter().step_by(4).cloned().collect();
            p.add(Shape::convex_polygon(fill, layer.color.linear_multiply(0.06), Stroke::NONE));
        }
    }
    // Measured directions with their middle-50% spread.
    if let Some(bins) = bins {
        for b in bins.iter().filter(|b| b.count > 0) {
            let rad = (b.angle as f32).to_radians();
            let d = vec2(rad.cos(), rad.sin());
            p.line_segment([tp(c + d * radius_for(b.ratio_lo, r)), tp(c + d * radius_for(b.ratio_hi, r))], Stroke::new(3.0, bins_color.linear_multiply(0.35)));
            p.circle(tp(c + d * radius_for(b.ratio, r)), 4.2, bins_color, Stroke::new(1.5, BG()));
        }
    }
    p.circle_filled(tp(c), 2.5, DIM());
    // Legend.
    let mut x = rect.left() + 6.0;
    let y = rect.bottom() - 10.0;
    let mut items: Vec<(&str, Color32, bool)> = layers.iter().map(|l| (l.label, l.color, l.dashed)).collect();
    if bins.is_some() {
        items.push(("Your flicks", bins_color, false));
    }
    for (label, color, dashed) in items {
        if dashed {
            p.extend(Shape::dashed_line(&[pos2(x, y), pos2(x + 16.0, y)], Stroke::new(1.6, color), 4.0, 3.0));
        } else {
            p.line_segment([pos2(x, y), pos2(x + 16.0, y)], Stroke::new(2.4, color));
        }
        let g = p.layout_no_wrap(label.to_string(), FontId::proportional(12.0), DIM());
        let w = g.size().x;
        p.galley(pos2(x + 22.0, y - g.size().y / 2.0), g, DIM());
        x += 34.0 + w;
    }
    resp
}

/// Horizontal before/after bar for an error value (lower is better).
pub fn before_after(ui: &mut egui::Ui, label: &str, before: f64, after: f64, acc: Color32) {
    ui.label(egui::RichText::new(label).size(12.5).color(DIM()));
    let w = ui.available_width().min(420.0);
    let max = before.max(after).max(1e-9) * 1.1;
    for (name, v, col) in [("Before", before, FAINT()), ("After", after, acc)] {
        let (rect, _) = ui.allocate_exact_size(vec2(w, 22.0), Sense::hover());
        let p = ui.painter_at(rect);
        p.text(rect.left_center(), Align2::LEFT_CENTER, name, FontId::proportional(12.0), DIM());
        let bar = egui::Rect::from_min_size(pos2(rect.left() + 56.0, rect.top() + 4.0), vec2(((w - 120.0) as f64 * v / max) as f32, rect.height() - 8.0));
        p.rect_filled(bar, 4.0, col);
        p.text(pos2(bar.right() + 8.0, rect.center().y), Align2::LEFT_CENTER, format!("{:.1}%", v * 100.0), FontId::proportional(12.5), TEXT());
    }
}
