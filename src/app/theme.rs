// SPDX-License-Identifier: MIT
//! Look and feel: the palette of the chosen design (Design page), Segoe UI when Windows has it,
//! a moving background per design, and the reusable widgets (cards, stat tiles, buttons, pills).
//! Each design brings its cards in its own way.

#![allow(non_snake_case)]

use aimjuster::core::design::{self, Design, Palette};
use egui::{Color32, FontFamily, FontId, Pos2, Rect, RichText, Rounding, Stroke, TextStyle, Vec2};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering};

// ------------------------------------------------------------------ palette (switchable)

static PAL: [AtomicU32; 8] = [
    AtomicU32::new(0x0A0D13FF),
    AtomicU32::new(0x0F131BFF),
    AtomicU32::new(0x151A25FF),
    AtomicU32::new(0x1C2230FF),
    AtomicU32::new(0x262E3EFF),
    AtomicU32::new(0xE6ECF3FF),
    AtomicU32::new(0x8B98A9FF),
    AtomicU32::new(0x586374FF),
];
static DESIGN: AtomicU8 = AtomicU8::new(0);
static LIGHT: AtomicBool = AtomicBool::new(false);
static CARD_ALPHA: AtomicU8 = AtomicU8::new(255);

fn pal(i: usize) -> Color32 {
    let v = PAL[i].load(Ordering::Relaxed);
    Color32::from_rgb((v >> 24) as u8, (v >> 16) as u8, (v >> 8) as u8)
}

/// A see-through version of a colour, blended the way it looks (egui's own unmultiplied
/// conversion works in linear light and makes faint colours far too strong).
pub fn see_through(c: Color32, a: f32) -> Color32 {
    Color32::from_rgb(c.r(), c.g(), c.b()).gamma_multiply(a.clamp(0.0, 1.0))
}

pub fn BG() -> Color32 {
    pal(0)
}
pub fn PANEL() -> Color32 {
    pal(1)
}
pub fn CARD() -> Color32 {
    pal(2)
}
pub fn CARD_HI() -> Color32 {
    pal(3)
}
pub fn LINE() -> Color32 {
    pal(4)
}
pub fn TEXT() -> Color32 {
    pal(5)
}
pub fn DIM() -> Color32 {
    pal(6)
}
pub fn FAINT() -> Color32 {
    pal(7)
}
/// True for the untouched 1.0 look (Classic, no own background).
fn classic_exact() -> bool {
    DESIGN.load(Ordering::Relaxed) == 0 && PAL[0].load(Ordering::Relaxed) == 0x0A0D13FF
}

/// A recessed surface for graphs, wells and key caps' backgrounds.
pub fn WELL() -> Color32 {
    if classic_exact() {
        Color32::from_rgb(14, 18, 26)
    } else if is_light() {
        design_lift(CARD(), -0.05)
    } else {
        design_lift(BG(), 0.02)
    }
}

/// The 1.0 colour in Classic, `other` in every other design (keeps Classic pixel-identical).
pub fn cl(r: u8, g: u8, b: u8, other: Color32) -> Color32 {
    if classic_exact() {
        Color32::from_rgb(r, g, b)
    } else {
        other
    }
}

/// `base` with a little of `tint` mixed in (zones in graphs).
pub fn tint(base: Color32, tint: [u8; 3], k: f32) -> Color32 {
    rgb(design::mix([base.r(), base.g(), base.b()], tint, k))
}

pub const VIOLET: Color32 = Color32::from_rgb(150, 116, 255);
pub const GOOD: Color32 = Color32::from_rgb(86, 211, 140);
pub const WARN: Color32 = Color32::from_rgb(240, 182, 72);
pub const BAD: Color32 = Color32::from_rgb(242, 99, 99);

pub fn design() -> Design {
    Design::ALL[DESIGN.load(Ordering::Relaxed) as usize % Design::ALL.len()]
}

pub fn is_light() -> bool {
    LIGHT.load(Ordering::Relaxed)
}

pub fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

/// Card fill for the current design (see-through for Glass and Aurora).
pub fn card_fill() -> Color32 {
    see_through(CARD(), CARD_ALPHA.load(Ordering::Relaxed) as f32 / 255.0)
}

/// Panel fill for the sidebar (see-through for Glass and Aurora, so the light shows).
pub fn panel_fill() -> Color32 {
    let a = match design() {
        Design::Glass => 0.5,
        Design::Aurora => 0.75,
        _ => 1.0,
    };
    see_through(PANEL(), a)
}

/// Switch the look: palette, rounding and widget style. Cheap; call when the design changes.
pub fn set_design(ctx: &egui::Context, d: Design, own_bg: Option<[u8; 3]>, acc: Color32) {
    let p: Palette = design::palette(d, own_bg);
    let pack = |c: [u8; 3]| (c[0] as u32) << 24 | (c[1] as u32) << 16 | (c[2] as u32) << 8 | 0xFF;
    for (i, c) in [p.bg, p.panel, p.card, p.card_hi, p.line, p.text, p.dim, p.faint].into_iter().enumerate() {
        PAL[i].store(pack(c), Ordering::Relaxed);
    }
    DESIGN.store(Design::ALL.iter().position(|x| *x == d).unwrap_or(0) as u8, Ordering::Relaxed);
    LIGHT.store(p.light, Ordering::Relaxed);
    CARD_ALPHA.store(p.card_alpha, Ordering::Relaxed);
    apply_style(ctx, acc);
}

/// Install fonts: Segoe UI (regular + semibold) from Windows if present, egui's own otherwise.
pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let win = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    let try_load = |name: &str| std::fs::read(format!("{win}\\Fonts\\{name}")).ok();
    if let Some(regular) = try_load("segoeui.ttf") {
        fonts.font_data.insert("segoe".into(), egui::FontData::from_owned(regular));
        fonts.families.get_mut(&FontFamily::Proportional).unwrap().insert(0, "segoe".into());
    }
    let semibold = try_load("seguisb.ttf").or_else(|| try_load("segoeuib.ttf"));
    let mut strong = vec![];
    if let Some(sb) = semibold {
        fonts.font_data.insert("segoe-sb".into(), egui::FontData::from_owned(sb));
        strong.push("segoe-sb".to_string());
    }
    strong.extend(fonts.families[&FontFamily::Proportional].iter().cloned());
    fonts.families.insert(FontFamily::Name("strong".into()), strong);
    let mut mono_strong = vec![];
    if let Some(mb) = try_load("consolab.ttf") {
        fonts.font_data.insert("consolas-b".into(), egui::FontData::from_owned(mb));
        mono_strong.push("consolas-b".to_string());
    }
    if let Some(mono) = try_load("consola.ttf") {
        fonts.font_data.insert("consolas".into(), egui::FontData::from_owned(mono));
        fonts.families.get_mut(&FontFamily::Monospace).unwrap().insert(0, "consolas".into());
    }
    mono_strong.extend(fonts.families[&FontFamily::Monospace].iter().cloned());
    fonts.families.insert(FontFamily::Name("mono-strong".into()), mono_strong);
    ctx.set_fonts(fonts);
}

/// The heading font: Segoe UI Semibold, or bold Consolas in the Terminal design.
pub fn strong_font(size: f32) -> FontId {
    if design().monospace_headings() {
        FontId::new(size * 0.94, FontFamily::Name("mono-strong".into()))
    } else {
        FontId::new(size, FontFamily::Name("strong".into()))
    }
}

pub fn apply_style(ctx: &egui::Context, acc: Color32) {
    let d = design();
    let light = is_light();
    let mut st = (*ctx.style()).clone();
    st.text_styles = [
        (TextStyle::Heading, strong_font(24.0)),
        (TextStyle::Body, FontId::new(14.5, FontFamily::Proportional)),
        (TextStyle::Button, FontId::new(14.5, FontFamily::Proportional)),
        (TextStyle::Small, FontId::new(12.0, FontFamily::Proportional)),
        (TextStyle::Monospace, FontId::new(13.5, FontFamily::Monospace)),
    ]
    .into();
    st.spacing.item_spacing = Vec2::new(10.0, 8.0);
    st.spacing.button_padding = Vec2::new(14.0, 7.0);
    st.spacing.interact_size.y = 30.0;
    st.spacing.slider_width = 220.0;
    st.spacing.combo_width = 220.0;
    let mut v = if light { egui::Visuals::light() } else { egui::Visuals::dark() };
    let classic = d == Design::Classic && PAL[0].load(Ordering::Relaxed) == 0x0A0D13FF;
    let hover_fill = if classic {
        Color32::from_rgb(36, 44, 62)
    } else if light {
        design_lift(CARD_HI(), -0.05)
    } else {
        design_lift(CARD_HI(), 0.06)
    };
    v.panel_fill = PANEL();
    v.window_fill = CARD();
    v.extreme_bg_color = if classic { Color32::from_rgb(12, 15, 22) } else if light { design_lift(CARD(), 0.0) } else { design_lift(BG(), 0.01) };
    v.faint_bg_color = CARD();
    v.override_text_color = Some(TEXT());
    v.hyperlink_color = acc;
    v.selection.bg_fill = acc.linear_multiply(0.35);
    v.selection.stroke = Stroke::new(1.0, acc);
    let big = d.rounding();
    let small = (big * 0.66).min(9.0);
    v.window_rounding = Rounding::same(big);
    v.menu_rounding = Rounding::same(small);
    v.window_stroke = Stroke::new(1.0, LINE());
    let r = Rounding::same(small);
    v.widgets.noninteractive.bg_fill = CARD();
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, LINE());
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, DIM());
    v.widgets.noninteractive.rounding = r;
    v.widgets.inactive.bg_fill = CARD_HI();
    v.widgets.inactive.weak_bg_fill = CARD_HI();
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, LINE());
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT());
    v.widgets.inactive.rounding = r;
    v.widgets.hovered.bg_fill = hover_fill;
    v.widgets.hovered.weak_bg_fill = hover_fill;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, acc.linear_multiply(0.6));
    v.widgets.hovered.fg_stroke = Stroke::new(1.5, TEXT());
    v.widgets.hovered.rounding = r;
    v.widgets.active.bg_fill = acc.linear_multiply(0.45);
    v.widgets.active.weak_bg_fill = acc.linear_multiply(0.45);
    v.widgets.active.bg_stroke = Stroke::new(1.0, acc);
    v.widgets.active.fg_stroke = Stroke::new(1.5, TEXT());
    v.widgets.active.rounding = r;
    // Hover: widgets grow a little; pressed: they sink in. Clay is springier, Carbon and
    // Terminal don't move at all.
    let (grow, sink) = match d {
        Design::Clay => (2.5, -1.0),
        Design::Carbon | Design::Terminal => (0.0, 0.0),
        _ => (1.5, -0.5),
    };
    v.widgets.hovered.expansion = grow;
    v.widgets.active.expansion = sink;
    v.widgets.open = v.widgets.active;
    st.visuals = v;
    st.animation_time = match d {
        Design::Carbon | Design::Terminal => 0.07,
        Design::Glass | Design::Clay => 0.2,
        _ => 0.14,
    };
    ctx.set_style(st);
}

fn design_lift(c: Color32, k: f32) -> Color32 {
    let s = design::shade([c.r(), c.g(), c.b()], k);
    rgb(s)
}

/// Tell the cards when the current page opened and the accent colour (once per frame, from the
/// app), so they can come in one after another and glow on hover.
pub fn set_page_clock(ctx: &egui::Context, page_since: f64, acc: Color32) {
    ctx.data_mut(|d| {
        d.insert_temp(egui::Id::new("aj_page_since"), page_since);
        d.insert_temp(egui::Id::new("aj_acc"), acc);
    });
}

// ------------------------------------------------------------------ backgrounds

fn with_alpha(c: Color32, a: f32) -> Color32 {
    see_through(c, a)
}

/// A soft round light: full colour in the middle, fading to nothing at the edge.
fn soft_blob(p: &egui::Painter, c: Pos2, r: f32, col: Color32, a: f32) {
    let mut m = egui::Mesh::default();
    let n = 48;
    let rings = [(0.0, a), (0.45, a * 0.55), (0.75, a * 0.2), (1.0, 0.0)];
    let centre = m.vertices.len() as u32;
    m.colored_vertex(c, with_alpha(col, a));
    let mut prev_ring_start = centre;
    let mut prev_count = 1u32;
    for (ri, (f, al)) in rings.iter().enumerate().skip(1) {
        let start = m.vertices.len() as u32;
        for i in 0..n {
            let ang = i as f32 / n as f32 * std::f32::consts::TAU;
            m.colored_vertex(c + Vec2::new(ang.cos(), ang.sin()) * r * *f, with_alpha(col, *al));
        }
        for i in 0..n as u32 {
            let j = (i + 1) % n as u32;
            if ri == 1 {
                m.add_triangle(centre, start + i, start + j);
            } else {
                let pi = prev_ring_start + i % prev_count;
                let pj = prev_ring_start + j % prev_count;
                m.add_triangle(pi, start + i, start + j);
                m.add_triangle(pi, start + j, pj);
            }
        }
        prev_ring_start = start;
        prev_count = n as u32;
    }
    p.add(m);
}

/// A flowing ribbon of light across the window (Aurora).
fn ribbon(p: &egui::Painter, area: Rect, y: f32, amp: f32, thick: f32, phase: f32, freq: f32, col: Color32, a: f32) {
    let mut m = egui::Mesh::default();
    let steps = 64;
    for i in 0..=steps {
        let fx = i as f32 / steps as f32;
        let x = area.left() + fx * area.width();
        let cy = y + (fx * freq * std::f32::consts::TAU + phase).sin() * amp + (fx * 2.3 + phase * 0.6).sin() * amp * 0.35;
        let edge = (fx * std::f32::consts::PI).sin();
        m.colored_vertex(Pos2::new(x, cy - thick), with_alpha(col, 0.0));
        m.colored_vertex(Pos2::new(x, cy), with_alpha(col, a * edge));
        m.colored_vertex(Pos2::new(x, cy + thick), with_alpha(col, 0.0));
        if i > 0 {
            let b = (i as u32 - 1) * 3;
            let c = i as u32 * 3;
            m.add_triangle(b, b + 1, c);
            m.add_triangle(c, b + 1, c + 1);
            m.add_triangle(b + 1, b + 2, c + 1);
            m.add_triangle(c + 1, b + 2, c + 2);
        }
    }
    p.add(m);
}

fn hue_shift(c: Color32, deg: f32) -> Color32 {
    let (h, s, v) = design::rgb_to_hsv([c.r(), c.g(), c.b()]);
    rgb(design::hsv_to_rgb(h + deg, s.max(0.35), v.max(0.55)))
}

/// Paint the window background of the current design behind everything. `t` is the clock
/// (frozen at 0 when motion is off).
pub fn paint_background(ctx: &egui::Context, acc: Color32, t: f64) {
    let area = ctx.screen_rect();
    let p = ctx.layer_painter(egui::LayerId::background());
    p.rect_filled(area, 0.0, BG());
    let t = t as f32;
    let (w, h) = (area.width(), area.height());
    let at = |fx: f32, fy: f32| Pos2::new(area.left() + fx * w, area.top() + fy * h);
    match design() {
        Design::Classic => {}
        Design::Glass => {
            let r = w.max(h) * 0.42;
            soft_blob(&p, at(0.25 + 0.08 * (t * 0.11).sin(), 0.3 + 0.1 * (t * 0.07).cos()), r, acc, 0.42);
            soft_blob(&p, at(0.78 + 0.07 * (t * 0.09).cos(), 0.62 + 0.12 * (t * 0.08).sin()), r * 0.9, hue_shift(acc, 70.0), 0.34);
            soft_blob(&p, at(0.5 + 0.15 * (t * 0.05).sin(), 0.95 + 0.05 * (t * 0.1).cos()), r * 0.8, hue_shift(acc, -60.0), 0.26);
        }
        Design::Aurora => {
            for (i, (fy, amp, th, sp, hs, a)) in [(0.28, 0.06, 0.16, 0.20, 0.0, 0.40), (0.5, 0.08, 0.2, 0.14, 50.0, 0.30), (0.72, 0.05, 0.13, 0.26, -45.0, 0.26)].into_iter().enumerate() {
                ribbon(&p, area, area.top() + fy * h, amp * h, th * h, t * sp + i as f32 * 1.7, 0.8 + i as f32 * 0.25, hue_shift(acc, hs), a);
            }
        }
        Design::Carbon => {
            let s = 14.0;
            let off = (t * 6.0) % s;
            // Diagonal stripes as one shape: thin parallelograms in a single mesh.
            let col = with_alpha(LINE(), 0.28);
            let mut m = egui::Mesh::default();
            let mut x = area.left() - h + off;
            while x < area.right() {
                let i = m.vertices.len() as u32;
                m.colored_vertex(Pos2::new(x, area.bottom()), col);
                m.colored_vertex(Pos2::new(x + 1.0, area.bottom()), col);
                m.colored_vertex(Pos2::new(x + h + 1.0, area.top()), col);
                m.colored_vertex(Pos2::new(x + h, area.top()), col);
                m.add_triangle(i, i + 1, i + 2);
                m.add_triangle(i, i + 2, i + 3);
                x += s;
            }
            p.add(m);
            p.rect_filled(Rect::from_min_size(area.left_top(), Vec2::new(w, 2.0)), 0.0, acc);
        }
        Design::Terminal => {
            // Scanlines as one shape (hundreds of separate lines cost far more to draw).
            let col = with_alpha(Color32::BLACK, 0.22);
            let mut m = egui::Mesh::default();
            let mut y = area.top();
            while y < area.bottom() {
                m.add_colored_rect(Rect::from_min_max(Pos2::new(area.left(), y), Pos2::new(area.right(), y + 1.0)), col);
                y += 3.0;
            }
            p.add(m);
            // A soft band of light rolls down the screen like an old monitor.
            let band = area.top() + ((t * 0.12) % 1.3 - 0.15) * h;
            let mut m = egui::Mesh::default();
            let bh = h * 0.12;
            let ca = with_alpha(acc, 0.0);
            let cb = with_alpha(acc, 0.05);
            m.colored_vertex(Pos2::new(area.left(), band - bh), ca);
            m.colored_vertex(Pos2::new(area.right(), band - bh), ca);
            m.colored_vertex(Pos2::new(area.left(), band), cb);
            m.colored_vertex(Pos2::new(area.right(), band), cb);
            m.colored_vertex(Pos2::new(area.left(), band + bh * 0.25), ca);
            m.colored_vertex(Pos2::new(area.right(), band + bh * 0.25), ca);
            for (a, b, c) in [(0, 1, 2), (1, 3, 2), (2, 3, 4), (3, 5, 4)] {
                m.add_triangle(a, b, c);
            }
            p.add(m);
        }
        Design::Paper => {
            let s = 22.0;
            let col = with_alpha(LINE(), 0.9);
            let ox = (t * 2.0) % s;
            let mut y = area.top() + 8.0;
            while y < area.bottom() {
                let mut x = area.left() + 8.0 - ox;
                while x < area.right() {
                    p.circle_filled(Pos2::new(x, y), 1.1, col);
                    x += s;
                }
                y += s;
            }
            soft_blob(&p, at(0.85 + 0.05 * (t * 0.07).sin(), 0.15), w.max(h) * 0.35, acc, 0.16);
        }
        Design::Clay => {
            for i in 0..6 {
                let fi = i as f32;
                let cx = 0.1 + 0.17 * fi + 0.03 * (t * 0.2 + fi).sin();
                let cy = 0.2 + 0.6 * ((fi * 1.7).sin() * 0.5 + 0.5) + 0.04 * (t * 0.35 + fi * 2.0).sin();
                let r = (70.0 + 40.0 * (fi * 2.3).sin().abs()) * (1.0 + 0.04 * (t * 0.5 + fi).sin());
                p.circle_filled(at(cx, cy), r, with_alpha(hue_shift(acc, fi * 25.0 - 60.0), 0.10));
            }
        }
    }
}

/// Does the current design move when nothing else happens? (Classic doesn't.)
pub fn background_moves() -> bool {
    design() != Design::Classic
}

// ------------------------------------------------------------------ widgets

/// A path for display, with your home folder shortened (`%USERPROFILE%` on Windows, `~`
/// elsewhere), so screenshots and bug reports don't show your account name.
pub fn show_path(p: &std::path::Path) -> String {
    let s = p.display().to_string();
    if let Some(home) = dirs::home_dir() {
        let h = home.display().to_string();
        if !h.is_empty() && s.len() >= h.len() && s[..h.len()].eq_ignore_ascii_case(&h) {
            return format!("{}{}", if cfg!(windows) { "%USERPROFILE%" } else { "~" }, &s[h.len()..]);
        }
    }
    s
}

/// Dim everything behind a dialog window (drawn above the panels, below windows).
pub fn modal_backdrop(ctx: &egui::Context) {
    let layer = egui::LayerId::new(egui::Order::PanelResizeLine, egui::Id::new("modal-backdrop"));
    ctx.layer_painter(layer).rect_filled(ctx.screen_rect(), 0.0, Color32::from_black_alpha(170));
}

fn ease_out_cubic(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(3)
}

fn ease_out_back(t: f32) -> f32 {
    let c1 = 1.70158;
    let c3 = c1 + 1.0;
    1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2)
}

/// How a card comes in, per design: (seconds, stagger between cards).
fn entry_timing(d: Design) -> (f64, f64) {
    match d {
        Design::Classic => (0.32, 0.05),
        Design::Glass => (0.55, 0.07),
        Design::Aurora => (0.5, 0.08),
        Design::Carbon => (0.18, 0.035),
        Design::Terminal => (0.36, 0.09),
        Design::Paper => (0.4, 0.06),
        Design::Clay => (0.5, 0.06),
    }
}

/// A rounded card with a title row. Cards come in one after another when a page opens, each
/// design in its own way, and get a soft accent outline on hover.
pub fn card<R>(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let ctx = ui.ctx().clone();
    let d = design();
    let now = ctx.input(|i| i.time);
    let (since, acc) = ctx.data(|dt| (dt.get_temp::<f64>(egui::Id::new("aj_page_since")).unwrap_or(-10.0), dt.get_temp::<Color32>(egui::Id::new("aj_acc")).unwrap_or(LINE())));
    // This card's place on the page this frame (the counter starts again every frame).
    let frame = now.to_bits();
    let idx = ctx.data_mut(|dt| {
        let e = dt.get_temp_mut_or_insert_with(egui::Id::new("aj_card_ix"), || (frame, 0u32));
        if e.0 != frame {
            *e = (frame, 0);
        }
        e.1 += 1;
        e.1 - 1
    });
    let (dur, stagger) = entry_timing(d);
    let t = ((now - since - idx.min(8) as f64 * stagger) / dur).clamp(0.0, 1.0) as f32;
    let moving = t < 1.0;
    if moving {
        ctx.request_repaint();
    }
    // Vertical offset, horizontal offset and opacity for this moment of the entry.
    let (dy, dx, op) = match d {
        Design::Classic => ((1.0 - ease_out_cubic(t)) * 12.0, 0.0, 0.1 + 0.9 * ease_out_cubic(t)),
        Design::Glass => ((1.0 - (1.0 - (1.0 - t).powi(5))) * 26.0, 0.0, (1.0 - (1.0 - t).powi(2)).max(0.02)),
        Design::Aurora => ((1.0 - ease_out_cubic(t)) * 30.0, 0.0, 0.05 + 0.95 * t.powf(0.7)),
        Design::Carbon => (0.0, (1.0 - ease_out_cubic(t)) * 46.0, if t > 0.0 { 1.0 } else { 0.0 }),
        Design::Terminal => (0.0, 0.0, if t > 0.0 { 1.0 } else { 0.0 }),
        Design::Paper => (-(1.0 - ease_out_cubic(t)) * 18.0, 0.0, 0.1 + 0.9 * ease_out_cubic(t)),
        Design::Clay => ((1.0 - ease_out_back(t)) * 26.0, 0.0, 0.1 + 0.9 * ease_out_cubic(t.min(1.0) * 1.4).min(1.0)),
    };
    if moving && dy > 0.0 {
        ui.add_space(dy);
    }
    let before = ui.opacity();
    ui.set_opacity(before * op);
    let rounding = d.rounding();
    let light = is_light();
    let (fill, stroke) = match d {
        Design::Glass => (card_fill(), Stroke::new(1.0, Color32::from_white_alpha(if light { 90 } else { 28 }))),
        Design::Terminal => (with_alpha(BG(), 0.82), Stroke::new(1.0, acc.linear_multiply(0.45))),
        Design::Paper => (card_fill(), Stroke::new(1.0, LINE())),
        _ => (card_fill(), Stroke::new(1.0, LINE())),
    };
    // Terminal cards "type themselves open": the content is revealed top to bottom.
    let hid = egui::Id::new(("aj_card_h", title, idx));
    let last_h: f32 = ctx.data(|dt| dt.get_temp(hid)).unwrap_or(0.0);
    let clip_before = ui.clip_rect();
    if d == Design::Terminal && moving && last_h > 0.0 {
        let top = ui.cursor().top();
        let mut c = clip_before;
        c.max.y = c.max.y.min(top + 30.0 + (last_h - 30.0).max(0.0) * ease_out_cubic(t));
        ui.set_clip_rect(c);
    }
    // Soft shadow under Paper and Clay cards.
    let shadow_at = ui.cursor().min;
    let shown = egui::Frame::none()
        .fill(fill)
        .stroke(stroke)
        .rounding(Rounding::same(rounding))
        .inner_margin(egui::Margin::same(18.0))
        .outer_margin(egui::Margin { left: dx, ..Default::default() })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            if !title.is_empty() {
                let shown_title = if d == Design::Terminal { format!("> {title}") } else { title.to_string() };
                ui.label(RichText::new(shown_title).font(strong_font(16.0)).color(if d == Design::Terminal { acc } else { TEXT() }));
                ui.add_space(6.0);
            }
            add(ui)
        });
    ui.set_clip_rect(clip_before);
    let rect = shown.response.rect;
    ctx.data_mut(|dt| dt.insert_temp(hid, rect.height()));
    let _ = shadow_at;
    let p = ui.painter();
    match d {
        Design::Carbon => {
            p.rect_filled(Rect::from_min_size(rect.min, Vec2::new(3.0, rect.height())), 0.0, acc.linear_multiply(0.9 * op));
        }
        Design::Glass => {
            // A thin bright edge along the top, like light catching glass.
            p.line_segment([rect.left_top() + Vec2::new(rounding, 0.5), rect.right_top() + Vec2::new(-rounding, 0.5)], Stroke::new(1.0, Color32::from_white_alpha((60.0 * op) as u8)));
        }
        Design::Aurora => {
            // Arrival glow: the outline lights up in the accent and fades as the card settles.
            if t < 1.0 {
                p.rect_stroke(rect, rounding, Stroke::new(1.5, acc.linear_multiply(0.8 * (1.0 - t))));
            }
        }
        Design::Paper | Design::Clay => {
            let sh = if d == Design::Clay { 10.0 } else { 5.0 };
            let below = egui::LayerId::new(egui::Order::Background, egui::Id::new("aj_card_shadows"));
            let sp = ctx.layer_painter(below).with_clip_rect(ui.clip_rect());
            let a = if light { 0.10 } else { 0.35 };
            for i in 1..=4 {
                let k = i as f32 / 4.0;
                sp.rect_filled(rect.translate(Vec2::new(0.0, sh * k)).expand(sh * 0.4 * k), rounding + sh * k, Color32::from_black_alpha((255.0 * a * (1.0 - k) * op / 2.0) as u8));
            }
        }
        _ => {}
    }
    ui.set_opacity(before);
    let hover = ctx.animate_bool(egui::Id::new(("aj_card_hover", title, idx)), shown.response.contains_pointer());
    if hover > 0.01 {
        ui.painter().rect_stroke(rect, rounding, Stroke::new(1.2, acc.linear_multiply(0.5 * hover)));
    }
    shown.inner
}

/// A stat tile: small caption, big value, optional hint.
pub fn stat(ui: &mut egui::Ui, caption: &str, value: &str, hint: &str, color: Color32) {
    egui::Frame::none()
        .fill(CARD_HI())
        .rounding(Rounding::same((design().rounding() * 0.83).min(10.0)))
        .inner_margin(egui::Margin::symmetric(14.0, 10.0))
        .show(ui, |ui| {
            ui.set_min_width(150.0);
            ui.vertical(|ui| {
                ui.label(RichText::new(caption).size(12.0).color(DIM()));
                ui.label(RichText::new(value).font(strong_font(22.0)).color(color));
                if !hint.is_empty() {
                    ui.label(RichText::new(hint).size(11.5).color(FAINT()));
                }
            });
        });
}

/// Text that reads on top of a colour (dark on light colours, white on dark ones).
pub fn on_color(c: Color32) -> Color32 {
    if design::luma([c.r(), c.g(), c.b()]) > 0.55 {
        Color32::from_rgb(8, 12, 16)
    } else {
        Color32::WHITE
    }
}

/// Filled accent button.
pub fn primary(ui: &mut egui::Ui, text: &str, acc: Color32) -> egui::Response {
    let r = (design().rounding() * 0.75).min(9.0);
    ui.add(egui::Button::new(RichText::new(text).font(strong_font(15.0)).color(on_color(acc))).fill(acc).min_size(Vec2::new(0.0, 36.0)).rounding(Rounding::same(r)))
}

pub fn secondary(ui: &mut egui::Ui, text: &str) -> egui::Response {
    let r = (design().rounding() * 0.75).min(9.0);
    ui.add(egui::Button::new(RichText::new(text).size(14.5)).min_size(Vec2::new(0.0, 34.0)).rounding(Rounding::same(r)))
}

/// A small coloured label with a soft background.
pub fn pill(ui: &mut egui::Ui, text: &str, color: Color32) {
    egui::Frame::none()
        .fill(color.linear_multiply(0.16))
        .rounding(Rounding::same(if design() == Design::Terminal { 0.0 } else { 20.0 }))
        .inner_margin(egui::Margin::symmetric(10.0, 3.0))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(12.0).color(color));
        });
}

pub fn heading(ui: &mut egui::Ui, title: &str, sub: &str) {
    let shown = if design() == Design::Terminal { format!("~/{}", title.to_lowercase().replace(' ', "-")) } else { title.to_string() };
    ui.label(RichText::new(shown).font(strong_font(26.0)).color(TEXT()));
    if !sub.is_empty() {
        ui.label(RichText::new(sub).size(14.0).color(DIM()));
    }
    ui.add_space(10.0);
}

pub fn pct(v: f64) -> String {
    let p = (v - 1.0) * 100.0;
    format!("{:+.1}%", if p.abs() < 0.05 { 0.0 } else { p })
}

pub fn accent(rgb: [u8; 3]) -> Color32 {
    Color32::from_rgb(rgb[0], rgb[1], rgb[2])
}

pub const ACCENTS: [([u8; 3], &str); 6] = [
    ([64, 224, 208], "Teal"),
    ([150, 116, 255], "Violet"),
    ([255, 122, 89], "Ember"),
    ([92, 170, 255], "Sky"),
    ([240, 200, 70], "Gold"),
    ([255, 105, 180], "Pink"),
];
