// SPDX-License-Identifier: MIT
//! Colour picker: a colour wheel (hue around, strength outward) with a brightness bar, and
//! numbers next to it: hex, R G B, H S V and a key pad for typing a hex code by clicking.

use super::theme::*;
use aimjuster::core::design::{hsv_to_rgb, parse_hex, rgb_to_hsv, to_hex};
use egui::{Color32, Pos2, RichText, Sense, Stroke, Vec2};

/// Per-picker state kept between frames (the hue and strength survive at zero brightness, and
/// the hex text you are typing).
#[derive(Clone, Default)]
struct State {
    h: f32,
    s: f32,
    v: f32,
    hex: String,
    last: [u8; 3],
    keypad: bool,
    init: bool,
}

/// Show the picker for `c`; returns true when the colour changed.
pub fn picker(ui: &mut egui::Ui, id: &str, c: &mut [u8; 3], acc: Color32) -> bool {
    let sid = egui::Id::new(("aj_colorwheel", id));
    let mut st: State = ui.ctx().data(|d| d.get_temp(sid)).unwrap_or_default();
    if !st.init || st.last != *c {
        let (h, s, v) = rgb_to_hsv(*c);
        if !st.init || s > 0.0 && v > 0.0 {
            st.h = h;
        }
        if !st.init || v > 0.0 {
            st.s = s;
        }
        st.v = v;
        st.hex = to_hex(*c);
        st.last = *c;
        st.init = true;
    }
    let mut changed = false;
    ui.horizontal(|ui| {
        // ---- the wheel
        let size = 176.0;
        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click_and_drag());
        let centre = rect.center();
        let radius = size / 2.0 - 4.0;
        let p = ui.painter_at(rect.expand(4.0));
        let mut mesh = egui::Mesh::default();
        let (rings, segs) = (12, 72);
        mesh.colored_vertex(centre, rgb(hsv_to_rgb(0.0, 0.0, st.v)));
        for r in 1..=rings {
            let f = r as f32 / rings as f32;
            for i in 0..segs {
                let ang = i as f32 / segs as f32 * std::f32::consts::TAU;
                let pos = centre + Vec2::new(ang.cos(), -ang.sin()) * radius * f;
                mesh.colored_vertex(pos, rgb(hsv_to_rgb(ang.to_degrees(), f, st.v)));
            }
        }
        for r in 1..=rings as u32 {
            let start = 1 + (r - 1) * segs as u32;
            for i in 0..segs as u32 {
                let j = (i + 1) % segs as u32;
                if r == 1 {
                    mesh.add_triangle(0, start + i, start + j);
                } else {
                    let ps = start - segs as u32;
                    mesh.add_triangle(ps + i, start + i, start + j);
                    mesh.add_triangle(ps + i, start + j, ps + j);
                }
            }
        }
        p.add(mesh);
        p.circle_stroke(centre, radius + 1.0, Stroke::new(1.0, LINE()));
        if let Some(pos) = resp.interact_pointer_pos() {
            if resp.dragged() || resp.clicked() {
                let d = pos - centre;
                st.s = (d.length() / radius).clamp(0.0, 1.0);
                st.h = (-d.y).atan2(d.x).to_degrees().rem_euclid(360.0);
                if st.v < 0.05 {
                    st.v = 1.0; // picking on a black wheel: make it visible
                }
                changed = true;
            }
        }
        let ang = st.h.to_radians();
        let marker = centre + Vec2::new(ang.cos(), -ang.sin()) * radius * st.s;
        p.circle_stroke(marker, 7.0, Stroke::new(2.5, Color32::WHITE));
        p.circle_stroke(marker, 8.5, Stroke::new(1.0, Color32::BLACK));

        // ---- brightness bar
        let (bar, bresp) = ui.allocate_exact_size(Vec2::new(22.0, size), Sense::click_and_drag());
        let bp = ui.painter_at(bar);
        let mut m = egui::Mesh::default();
        let top = rgb(hsv_to_rgb(st.h, st.s, 1.0));
        m.colored_vertex(bar.left_top(), top);
        m.colored_vertex(bar.right_top(), top);
        m.colored_vertex(bar.left_bottom(), Color32::BLACK);
        m.colored_vertex(bar.right_bottom(), Color32::BLACK);
        m.add_triangle(0, 1, 2);
        m.add_triangle(1, 3, 2);
        bp.add(m);
        bp.rect_stroke(bar, 3.0, Stroke::new(1.0, LINE()));
        if let Some(pos) = bresp.interact_pointer_pos() {
            if bresp.dragged() || bresp.clicked() {
                st.v = (1.0 - (pos.y - bar.top()) / bar.height()).clamp(0.0, 1.0);
                changed = true;
            }
        }
        let y = bar.top() + (1.0 - st.v) * bar.height();
        bp.rect_stroke(egui::Rect::from_min_max(Pos2::new(bar.left() - 1.0, y - 3.0), Pos2::new(bar.right() + 1.0, y + 3.0)), 2.0, Stroke::new(2.0, Color32::WHITE));

        if changed {
            *c = hsv_to_rgb(st.h, st.s, st.v);
            st.hex = to_hex(*c);
        }

        // ---- numbers
        ui.add_space(8.0);
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                let (sw, _) = ui.allocate_exact_size(Vec2::new(46.0, 30.0), Sense::hover());
                ui.painter().rect_filled(sw, 6.0, rgb(*c));
                ui.painter().rect_stroke(sw, 6.0, Stroke::new(1.0, LINE()));
                let r = ui.add(egui::TextEdit::singleline(&mut st.hex).desired_width(86.0).font(egui::TextStyle::Monospace));
                if r.changed() {
                    if let Some(v) = parse_hex(&st.hex) {
                        *c = v;
                        let (h, s, vv) = rgb_to_hsv(v);
                        st.h = h;
                        st.s = s;
                        st.v = vv;
                        changed = true;
                    }
                }
                if ui.selectable_label(st.keypad, crate::app::i18n::s("Key pad")).on_hover_text(crate::app::i18n::s("Type the hex code by clicking")).clicked() {
                    st.keypad = !st.keypad;
                }
            });
            ui.add_space(2.0);
            let mut rgbv = [c[0] as i32, c[1] as i32, c[2] as i32];
            ui.horizontal(|ui| {
                for (i, name) in ["R", "G", "B"].iter().enumerate() {
                    ui.label(RichText::new(*name).size(12.0).color(DIM()));
                    if ui.add(egui::DragValue::new(&mut rgbv[i]).range(0..=255).speed(1.0)).changed() {
                        c[i] = rgbv[i] as u8;
                        let (h, s, v) = rgb_to_hsv(*c);
                        st.h = h;
                        st.s = s;
                        st.v = v;
                        st.hex = to_hex(*c);
                        changed = true;
                    }
                }
            });
            ui.horizontal(|ui| {
                let mut h = st.h.round() as i32;
                let mut s = (st.s * 100.0).round() as i32;
                let mut v = (st.v * 100.0).round() as i32;
                let mut hsv_changed = false;
                ui.label(RichText::new("H").size(12.0).color(DIM()));
                hsv_changed |= ui.add(egui::DragValue::new(&mut h).range(0..=359).speed(1.0).suffix("°")).changed();
                ui.label(RichText::new("S").size(12.0).color(DIM()));
                hsv_changed |= ui.add(egui::DragValue::new(&mut s).range(0..=100).speed(0.5).suffix("%")).changed();
                ui.label(RichText::new("V").size(12.0).color(DIM()));
                hsv_changed |= ui.add(egui::DragValue::new(&mut v).range(0..=100).speed(0.5).suffix("%")).changed();
                if hsv_changed {
                    st.h = h as f32;
                    st.s = s as f32 / 100.0;
                    st.v = v as f32 / 100.0;
                    *c = hsv_to_rgb(st.h, st.s, st.v);
                    st.hex = to_hex(*c);
                    changed = true;
                }
            });
            if st.keypad {
                ui.add_space(4.0);
                egui::Grid::new(("aj_keypad", id)).spacing([4.0, 4.0]).show(ui, |ui| {
                    let keys = ["7", "8", "9", "A", "B", "4", "5", "6", "C", "D", "1", "2", "3", "E", "F", "0", "#", "⌫", "Clear", ""];
                    for (i, k) in keys.iter().enumerate() {
                        if !k.is_empty() {
                            let b = ui.add_sized([if k.len() > 1 && *k != "⌫" { 54.0 } else { 30.0 }, 26.0], egui::Button::new(RichText::new(*k).monospace()));
                            if b.clicked() {
                                match *k {
                                    "⌫" => {
                                        st.hex.pop();
                                    }
                                    "Clear" => st.hex = "#".into(),
                                    "#" => {
                                        if !st.hex.starts_with('#') {
                                            st.hex.insert(0, '#');
                                        }
                                    }
                                    d => {
                                        if st.hex.trim_start_matches('#').len() >= 6 {
                                            st.hex = "#".into();
                                        }
                                        st.hex.push_str(d);
                                    }
                                }
                                if let Some(v) = parse_hex(&st.hex) {
                                    if st.hex.trim_start_matches('#').len() == 6 {
                                        *c = v;
                                        let (h, s, vv) = rgb_to_hsv(v);
                                        st.h = h;
                                        st.s = s;
                                        st.v = vv;
                                        changed = true;
                                    }
                                }
                            }
                        }
                        if i % 5 == 4 {
                            ui.end_row();
                        }
                    }
                });
            }
            let _ = acc;
        });
    });
    st.last = *c;
    ui.ctx().data_mut(|d| d.insert_temp(sid, st));
    changed
}
