// SPDX-License-Identifier: MIT
//! Look and feel: the palette of the chosen design (Design page), Segoe UI when Windows has it,
//! a moving background per design, and the reusable widgets (cards, stat tiles, buttons, pills).
//! Each design brings its cards in its own way.

#![allow(non_snake_case)]

use aimjuster::core::design::{self, Design, Palette};
use egui::{Color32, FontFamily, FontId, Pos2, Rect, RichText, Rounding, Shape, Stroke, TextStyle, Vec2};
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
/// 3D hover on (the setting, and off with Reduce motion or during the screenshot tour).
static TILT: AtomicBool = AtomicBool::new(true);

pub fn set_tilt(on: bool) {
    TILT.store(on, Ordering::Relaxed);
}

pub fn tilt_on() -> bool {
    TILT.load(Ordering::Relaxed)
}

/// How something leans toward the mouse: rotation about the horizontal (rx) and vertical (ry)
/// axes in radians, and how far it has come forward (0-1). All smoothed.
#[derive(Clone, Copy, Default, Debug)]
pub struct Tilt {
    pub rx: f32,
    pub ry: f32,
    pub lift: f32,
}

/// The lean for `rect` this frame (nothing when 3D hover is off or the mouse is elsewhere).
pub fn tilt(ctx: &egui::Context, id: egui::Id, rect: Rect, max_deg: f32) -> Tilt {
    if !tilt_on() {
        return Tilt::default();
    }
    let (tx, ty, on) = match ctx.input(|i| i.pointer.hover_pos()) {
        Some(p) if rect.contains(p) => (((p.x - rect.center().x) / (rect.width() / 2.0).max(1.0)).clamp(-1.0, 1.0), ((p.y - rect.center().y) / (rect.height() / 2.0).max(1.0)).clamp(-1.0, 1.0), 1.0),
        _ => (0.0, 0.0, 0.0),
    };
    let ax = ctx.animate_value_with_time(id.with("aj_tilt_x"), tx, 0.14);
    let ay = ctx.animate_value_with_time(id.with("aj_tilt_y"), ty, 0.14);
    let lift = ctx.animate_value_with_time(id.with("aj_tilt_l"), on, 0.18);
    let m = max_deg.to_radians();
    // The side under the mouse comes toward you.
    Tilt { ry: ax * m, rx: -ay * m, lift }
}

impl Tilt {
    pub fn active(&self) -> bool {
        self.lift > 0.001 || self.rx.abs() > 1e-4 || self.ry.abs() > 1e-4
    }

    /// Where the flat point `p` of a picture centred on `c` lands once the picture is turned in
    /// 3D and seen in perspective (a camera 900 px away), slightly forward while hovered.
    pub fn project(&self, c: Pos2, p: Pos2) -> Pos2 {
        if !self.active() {
            return p;
        }
        let (x, y) = (p.x - c.x, p.y - c.y);
        let (sy, cy) = self.ry.sin_cos();
        let (sx, cx) = self.rx.sin_cos();
        let x1 = x * cy;
        let z1 = -x * sy;
        let y2 = y * cx - z1 * sx;
        let z2 = y * sx + z1 * cx;
        let d = 900.0;
        let k = d / (d + z2) * (1.0 + 0.03 * self.lift);
        c + Vec2::new(x1 * k, y2 * k)
    }
}

/// Paint the 3D-hover depth for a card or tile: a shadow under it (drawn behind, into
/// `behind`, a shape slot reserved before the card), and a soft light that follows the mouse
/// and a glow on the edge (drawn over it). Does nothing when 3D hover is off.
pub fn hover_depth(ui: &egui::Ui, id: egui::Id, rect: Rect, behind: egui::layers::ShapeIdx, rounding: f32, acc: Color32) {
    if !tilt_on() {
        return;
    }
    let t = tilt(ui.ctx(), id, rect, 8.0);
    if t.lift <= 0.002 {
        return;
    }
    let light = is_light();
    let k = t.lift;
    let shadow = Rect::from_min_max(rect.min + Vec2::new(-1.0 * k, 5.0 * k), rect.max + Vec2::new(1.0 * k, 9.0 * k));
    ui.painter().set(behind, Shape::rect_filled(shadow, rounding + 4.0, Color32::from_black_alpha((if light { 40.0 } else { 90.0 } * k) as u8)));
    let p = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    if let Some(m) = ui.ctx().input(|i| i.pointer.hover_pos()) {
        soft_blob(&p, m, rect.width().max(rect.height()) * 0.55, if light { acc } else { Color32::WHITE }, 0.055 * k);
    }
    // The edge nearest the mouse catches the light.
    ui.painter().rect_stroke(rect, rounding, Stroke::new(1.2, with_alpha(acc, 0.45 * k)));
}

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

/// The built-in fonts: (id, name shown, regular file, bold file). All ship with Windows, so
/// nothing is downloaded and the app stays small. Missing ones are hidden from the picker.
pub const FONTS: [(&str, &str, &str, &str); 5] = [
    ("segoe", "Segoe UI (clean, default)", "segoeui.ttf", "seguisb.ttf"),
    ("bahnschrift", "Bahnschrift (sporty, narrow)", "bahnschrift.ttf", "bahnschrift.ttf"),
    ("corbel", "Corbel (soft, modern)", "corbel.ttf", "corbelb.ttf"),
    ("candara", "Candara (round, friendly)", "Candara.ttf", "Candarab.ttf"),
    ("trebuchet", "Trebuchet (bold, punchy)", "trebuc.ttf", "trebucbd.ttf"),
];

fn windows_font_path(name: &str) -> std::path::PathBuf {
    let win = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".into());
    std::path::Path::new(&win).join("Fonts").join(name)
}

fn windows_font(name: &str) -> Option<Vec<u8>> {
    std::fs::read(windows_font_path(name)).ok()
}

/// Built-in fonts present on this PC.
pub fn available_fonts() -> Vec<(&'static str, &'static str)> {
    FONTS.iter().filter(|f| windows_font_path(f.2).exists()).map(|f| (f.0, f.1)).collect()
}

/// The folder for fonts you add (a .ttf or .otf dropped on the window is copied here).
pub fn fonts_dir(data: &std::path::Path) -> std::path::PathBuf {
    data.join("fonts")
}

/// Fonts you added, by file name.
pub fn custom_fonts(data: &std::path::Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(fonts_dir(data))
        .map(|rd| rd.filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| { let l = n.to_lowercase(); l.ends_with(".ttf") || l.ends_with(".otf") }).collect())
        .unwrap_or_default();
    v.sort();
    v
}

/// Install fonts: the chosen one first (built-in id or "file:<name>"), Segoe UI behind it for
/// any letter it lacks, then egui's own (symbols, emoji). Consolas for numbers in Terminal.
/// Returns false if the chosen font could not be read (Segoe UI is used then).
static FONT_FRAMES: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Called every frame: once a custom font has drawn 60 frames, it's known to work.
pub fn font_settled(data: &std::path::Path) {
    use std::sync::atomic::Ordering;
    let n = FONT_FRAMES.load(Ordering::Relaxed);
    if n < 60 {
        FONT_FRAMES.store(n + 1, Ordering::Relaxed);
    } else if n == 60 {
        FONT_FRAMES.store(61, Ordering::Relaxed);
        let _ = std::fs::remove_file(data.join("font-trying.txt"));
    }
}

pub fn install_fonts(ctx: &egui::Context, choice: &str, data: &std::path::Path) -> bool {
    let mut fonts = egui::FontDefinitions::default();
    let mut ok = true;
    let (mut regular, mut bold): (Option<Vec<u8>>, Option<Vec<u8>>) = (None, None);
    if let Some(file) = choice.strip_prefix("file:").filter(|f| !f.contains(['/', '\\', ':']) && !f.contains("..")) {
        // Your own font: a font file can't do harm here (only its glyphs are drawn), but a broken
        // one must not crash the app, so it is checked by the font parser before use.
        let marker = data.join("font-trying.txt");
        let crashed = std::fs::read_to_string(&marker).map(|s| s.trim() == file).unwrap_or(false);
        if !crashed {
            let _ = std::fs::write(&marker, file);
            FONT_FRAMES.store(0, std::sync::atomic::Ordering::Relaxed);
        }
        match std::fs::read(fonts_dir(data).join(file)).ok().filter(|_| !crashed) {
            Some(b) if font_parses(&b) => {
                regular = Some(b.clone());
                bold = Some(b);
            }
            _ => ok = false,
        }
    } else if let Some(f) = FONTS.iter().find(|f| f.0 == choice).filter(|f| f.0 != "segoe") {
        regular = windows_font(f.2);
        bold = windows_font(f.3).or_else(|| regular.clone());
        ok = regular.is_some();
    }
    let seg = windows_font("segoeui.ttf");
    let seg_sb = windows_font("seguisb.ttf").or_else(|| windows_font("segoeuib.ttf"));
    let mut prop: Vec<String> = vec![];
    let mut strong: Vec<String> = vec![];
    if let Some(r) = regular {
        fonts.font_data.insert("chosen".into(), egui::FontData::from_owned(r));
        prop.push("chosen".into());
    }
    if let Some(b) = bold {
        fonts.font_data.insert("chosen-b".into(), egui::FontData::from_owned(b));
        strong.push("chosen-b".into());
    }
    if let Some(r) = seg {
        fonts.font_data.insert("segoe".into(), egui::FontData::from_owned(r));
        prop.push("segoe".into());
    }
    if let Some(sb) = seg_sb {
        fonts.font_data.insert("segoe-sb".into(), egui::FontData::from_owned(sb));
        strong.push("segoe-sb".into());
    }
    {
        let fam = fonts.families.get_mut(&FontFamily::Proportional).unwrap();
        for (i, n) in prop.iter().enumerate() {
            fam.insert(i, n.clone());
        }
    }
    // Japanese, Korean or Chinese: their characters come from a Windows font (loaded only then).
    if let Some(bytes) = super::i18n::cjk_fonts().iter().find_map(|f| windows_font(f)) {
        if font_parses(&bytes) || ab_glyph::FontVec::try_from_vec_and_index(bytes.clone(), 0).is_ok() {
            fonts.font_data.insert("cjk".into(), egui::FontData::from_owned(bytes));
            fonts.families.get_mut(&FontFamily::Proportional).unwrap().push("cjk".into());
            strong.push("cjk".into());
        }
    }
    strong.extend(fonts.families[&FontFamily::Proportional].iter().cloned());
    fonts.families.insert(FontFamily::Name("strong".into()), strong);
    let mut mono_strong = vec![];
    if let Some(mb) = windows_font("consolab.ttf") {
        fonts.font_data.insert("consolas-b".into(), egui::FontData::from_owned(mb));
        mono_strong.push("consolas-b".to_string());
    }
    if let Some(mono) = windows_font("consola.ttf") {
        fonts.font_data.insert("consolas".into(), egui::FontData::from_owned(mono));
        fonts.families.get_mut(&FontFamily::Monospace).unwrap().insert(0, "consolas".into());
    }
    mono_strong.extend(fonts.families[&FontFamily::Monospace].iter().cloned());
    fonts.families.insert(FontFamily::Name("mono-strong".into()), mono_strong);
    ctx.set_fonts(fonts);
    ok
}

/// Checks a font file with the same parser egui uses (and the size range egui accepts), so a
/// broken or renamed file is refused instead of stopping the app at every start.
pub fn font_parses(b: &[u8]) -> bool {
    use ab_glyph::Font;
    match ab_glyph::FontRef::try_from_slice(b) {
        Ok(f) => f.units_per_em().map(|u| (16.0..=16384.0).contains(&u)).unwrap_or(false) && f.glyph_count() > 20,
        Err(_) => false,
    }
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
    // Hover: widgets grow a little; pressed: they sink in. Clay is springier, Forest barely
    // swells, Carbon, Terminal and Mono don't move at all.
    let (grow, sink) = match d {
        Design::Clay => (2.5, -1.0),
        Design::Carbon | Design::Terminal | Design::Mono => (0.0, 0.0),
        Design::Forest => (1.0, -0.5),
        Design::Arctic => (1.5, -0.4),
        Design::Ember => (1.5, -0.7),
        _ => (1.5, -0.5),
    };
    v.widgets.hovered.expansion = grow;
    v.widgets.active.expansion = sink;
    v.widgets.open = v.widgets.active;
    st.visuals = v;
    st.animation_time = match d {
        Design::Carbon | Design::Terminal => 0.07,
        Design::Mono => 0.08,
        Design::Ember => 0.12,
        Design::Arctic => 0.18,
        Design::Glass | Design::Clay | Design::Forest => 0.2,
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
pub fn soft_blob(p: &egui::Painter, c: Pos2, r: f32, col: Color32, a: f32) {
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

pub fn hue_shift(c: Color32, deg: f32) -> Color32 {
    let (h, s, v) = design::rgb_to_hsv([c.r(), c.g(), c.b()]);
    rgb(design::hsv_to_rgb(h + deg, s.max(0.35), v.max(0.55)))
}

/// The accent pulled toward a warm amber (Ember): keeps a trace of the accent's hue.
fn warm_of(c: Color32) -> Color32 {
    let (h, s, v) = design::rgb_to_hsv([c.r(), c.g(), c.b()]);
    let delta = (30.0 - h + 540.0).rem_euclid(360.0) - 180.0;
    rgb(design::hsv_to_rgb(h + delta * 0.85, s.max(0.55), v.max(0.9)))
}

/// A repeatable pseudo-random number 0..1 for particle `i` (no state, nothing stored).
fn rand01(i: u32, salt: u32) -> f32 {
    let mut x = i.wrapping_mul(0x9E37_79B9) ^ salt.wrapping_mul(0x85EB_CA6B).wrapping_add(0x27D4_EB2F);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    x = x.wrapping_mul(0x297A_2D39);
    x ^= x >> 15;
    x as f32 / u32::MAX as f32
}

/// Add a small round dot to a mesh (a hexagon is round enough at these sizes).
fn mesh_dot(m: &mut egui::Mesh, c: Pos2, r: f32, col: Color32) {
    let base = m.vertices.len() as u32;
    m.colored_vertex(c, col);
    for k in 0..6 {
        let a = k as f32 / 6.0 * std::f32::consts::TAU;
        m.colored_vertex(c + Vec2::new(a.cos(), a.sin()) * r, col);
    }
    for k in 0..6u32 {
        m.add_triangle(base, base + 1 + k, base + 1 + (k + 1) % 6);
    }
}

/// A dot with a soft halo that fades to nothing (embers).
fn mesh_glow_dot(m: &mut egui::Mesh, c: Pos2, r: f32, halo: f32, col: Color32, a: f32) {
    let n = 8u32;
    let base = m.vertices.len() as u32;
    m.colored_vertex(c, with_alpha(col, a));
    for (ring, (rad, al)) in [(r, a), (halo, 0.0)].into_iter().enumerate() {
        for k in 0..n {
            let ang = k as f32 / n as f32 * std::f32::consts::TAU;
            m.colored_vertex(c + Vec2::new(ang.cos(), ang.sin()) * rad, with_alpha(col, al * if ring == 0 { 0.8 } else { 1.0 }));
        }
    }
    let inner = base + 1;
    let outer = base + 1 + n;
    for k in 0..n {
        let j = (k + 1) % n;
        m.add_triangle(base, inner + k, inner + j);
        m.add_triangle(inner + k, outer + k, outer + j);
        m.add_triangle(inner + k, outer + j, inner + j);
    }
}

/// A short line that fades out at both ends (Arctic's frost edge), as one small mesh.
fn fade_line(p: &egui::Painter, a: Pos2, b: Pos2, thick: f32, col: Color32, alpha: f32) {
    let mut m = egui::Mesh::default();
    let n = Vec2::new(0.0, thick * 0.5);
    for (i, (f, al)) in [(0.0, 0.0), (0.5, alpha), (1.0, 0.0)].into_iter().enumerate() {
        let q = a + (b - a) * f;
        m.colored_vertex(q - n, with_alpha(col, al));
        m.colored_vertex(q + n, with_alpha(col, al));
        if i > 0 {
            let s = (i as u32 - 1) * 2;
            m.add_triangle(s, s + 1, s + 2);
            m.add_triangle(s + 1, s + 3, s + 2);
        }
    }
    p.add(m);
}

fn acc_rgb(c: Color32) -> [u8; 3] {
    [c.r(), c.g(), c.b()]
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
        Design::Arctic => {
            // Cold light in one corner, then tiny frost drifting down slowly, all one mesh.
            soft_blob(&p, at(0.18 + 0.04 * (t * 0.05).sin(), -0.05), w.max(h) * 0.45, acc, if is_light() { 0.10 } else { 0.14 });
            // LINE is darker than a light background and lighter than a dark one, so the
            // frost shows on either.
            let col = tint(LINE(), acc_rgb(acc), 0.18);
            let n = (w * h / 9000.0).clamp(40.0, 140.0) as u32;
            let span = h + 20.0;
            let mut m = egui::Mesh::default();
            for i in 0..n {
                let size = 0.8 + 1.4 * rand01(i, 12);
                // Bigger flakes are nearer and fall a little faster.
                let speed = (5.0 + 9.0 * rand01(i, 11)) * (0.7 + 0.3 * size / 2.2);
                let y = area.top() - 10.0 + (rand01(i, 13) * span + t * speed).rem_euclid(span);
                let x = area.left() + rand01(i, 14) * w + (t * (0.15 + 0.2 * rand01(i, 17)) + rand01(i, 15) * std::f32::consts::TAU).sin() * 8.0;
                mesh_dot(&mut m, Pos2::new(x, y), size, with_alpha(col, 0.3 + 0.45 * rand01(i, 16)));
            }
            p.add(m);
        }
        Design::Forest => {
            // Three layers of hills, far ones lighter like haze, each with mist fading up from
            // its ridge. They drift sideways a few pixels a second. One mesh.
            let dir = if is_light() { -1.0 } else { 1.0 };
            let steps = 48u32;
            let mut m = egui::Mesh::default();
            let layers = [(0.60, 0.07, 0.010, 1.3, 0.0, 0.075, 0.55), (0.71, 0.06, 0.016, 1.9, 2.1, 0.05, 0.7), (0.83, 0.05, 0.024, 2.6, 4.2, 0.028, 0.85)];
            for (base, amp, speed, freq, seed, lift, a) in layers {
                let col = tint(design_lift(BG(), lift * dir), acc_rgb(acc), 0.10);
                let mist = h * 0.10;
                let ph = t * speed + seed;
                let start = m.vertices.len() as u32;
                for i in 0..=steps {
                    let fx = i as f32 / steps as f32;
                    let wave = (fx * freq * std::f32::consts::TAU + ph).sin() * 0.6 + (fx * freq * 2.3 * std::f32::consts::TAU + ph * 1.6 + seed).sin() * 0.4;
                    let ridge = area.top() + h * (base + amp * wave);
                    let x = area.left() + fx * w;
                    m.colored_vertex(Pos2::new(x, ridge - mist), with_alpha(col, 0.0));
                    m.colored_vertex(Pos2::new(x, ridge), with_alpha(col, a));
                    m.colored_vertex(Pos2::new(x, area.bottom()), with_alpha(col, a));
                    if i > 0 {
                        let b = start + (i - 1) * 3;
                        let c = start + i * 3;
                        m.add_triangle(b, b + 1, c + 1);
                        m.add_triangle(b, c + 1, c);
                        m.add_triangle(b + 1, b + 2, c + 2);
                        m.add_triangle(b + 1, c + 2, c + 1);
                    }
                }
            }
            p.add(m);
        }
        Design::Ember => {
            // A low warm glow, and a few embers rising, swaying and fading. One mesh.
            let warm = warm_of(acc);
            soft_blob(&p, at(0.5, 1.08), w.max(h) * 0.55, warm, 0.12 + 0.02 * (t * 0.4).sin());
            let mut m = egui::Mesh::default();
            for i in 0..26u32 {
                let speed = 12.0 + 20.0 * rand01(i, 2);
                let travel = h * (0.3 + 0.45 * rand01(i, 3));
                let life = travel / speed;
                // Each ember is at its own point of its life, also when the clock stands still.
                let k = ((t + rand01(i, 4) * 60.0) / life).fract();
                let x = area.left() + w * rand01(i, 1) + (t * (0.4 + 0.6 * rand01(i, 5)) + i as f32).sin() * 12.0 * k;
                let y = area.bottom() + 6.0 - k * travel;
                let a = (k * std::f32::consts::PI).sin().powf(1.5) * (0.3 + 0.4 * rand01(i, 6));
                let r = (1.0 + 1.2 * rand01(i, 7)) * (1.0 - 0.45 * k);
                mesh_glow_dot(&mut m, Pos2::new(x, y), r, r * 3.5, warm, a);
            }
            p.add(m);
        }
        // Mono is still on purpose: only the plain background.
        Design::Mono => {}
        Design::Pixel => {
            // A grid of big pixels; a few light up and fade in steps (never smooth), one mesh.
            let cell = 18.0;
            let cols = (w / cell) as u32 + 1;
            let rows = (h / cell) as u32 + 1;
            let mut m = egui::Mesh::default();
            for i in 0..60u32 {
                let x = (rand01(i, 31) * cols as f32) as u32;
                let y = (rand01(i, 32) * rows as f32) as u32;
                let phase = ((t * (0.3 + 0.5 * rand01(i, 33)) + rand01(i, 34) * 10.0).fract() * 4.0).floor() / 4.0;
                let a = (phase * std::f32::consts::PI).sin() * 0.22;
                if a > 0.01 {
                    m.add_colored_rect(Rect::from_min_size(Pos2::new(area.left() + x as f32 * cell, area.top() + y as f32 * cell), Vec2::splat(cell - 2.0)), with_alpha(hue_shift(acc, rand01(i, 35) * 80.0 - 40.0), a));
                }
            }
            p.add(m);
        }
        Design::Hacker => {
            // Code rain: columns of short strokes falling, bright heads with fading tails. One mesh.
            let col_w = 14.0;
            let cols = (w / col_w) as u32 + 1;
            let mut m = egui::Mesh::default();
            for c in 0..cols {
                let speed = 40.0 + 90.0 * rand01(c, 41);
                let len = 6 + (rand01(c, 42) * 14.0) as u32;
                let head = area.top() + ((t * speed + rand01(c, 43) * h * 2.0) % (h + len as f32 * 14.0)) - len as f32 * 4.0;
                let x = area.left() + c as f32 * col_w + 3.0;
                for k in 0..len {
                    let y = head - k as f32 * 14.0;
                    if y < area.top() - 14.0 || y > area.bottom() {
                        continue;
                    }
                    // A fixed "glyph" per cell: one to three little strokes.
                    let g = ((c * 31 + k * 17 + (t * 6.0) as u32 * (k == 0) as u32) % 3) as f32;
                    let a = if k == 0 { 0.55 } else { 0.32 * (1.0 - k as f32 / len as f32) };
                    let colr = with_alpha(acc, a);
                    m.add_colored_rect(Rect::from_min_size(Pos2::new(x, y), Vec2::new(6.0, 2.0)), colr);
                    if g >= 1.0 {
                        m.add_colored_rect(Rect::from_min_size(Pos2::new(x + 2.0, y + 4.0), Vec2::new(2.0, 5.0)), colr);
                    }
                    if g >= 2.0 {
                        m.add_colored_rect(Rect::from_min_size(Pos2::new(x, y + 9.0), Vec2::new(5.0, 2.0)), colr);
                    }
                }
            }
            p.add(m);
        }
        Design::Decomposed => {
            // Fragments of a grid and loose outlines drifting slowly apart and back; every third
            // piece in the accent colour.
            for i in 0..22u32 {
                let col = if i % 3 == 1 { with_alpha(acc, 0.45) } else { with_alpha(design_lift(LINE(), 0.15), 0.9) };
                let cx = area.left() + w * rand01(i, 51) + (t * 0.15 + i as f32).sin() * 22.0;
                let cy = area.top() + h * rand01(i, 52) + (t * 0.12 + i as f32 * 1.3).cos() * 18.0;
                let s = 30.0 + 90.0 * rand01(i, 53);
                let ang = (t * 0.03 * (rand01(i, 54) - 0.5)) + rand01(i, 55) * 0.6;
                let (sa, ca) = ang.sin_cos();
                let rot = |dx: f32, dy: f32| Pos2::new(cx + dx * ca - dy * sa, cy + dx * sa + dy * ca);
                if i % 3 == 0 {
                    // A broken square: three of four sides.
                    let pts = [rot(-s / 2.0, -s / 2.0), rot(s / 2.0, -s / 2.0), rot(s / 2.0, s / 2.0), rot(-s / 2.0, s / 2.0)];
                    for k in 0..3 {
                        p.line_segment([pts[k], pts[k + 1]], Stroke::new(1.5, col));
                    }
                } else {
                    // A short grid piece: two crossing lines.
                    p.line_segment([rot(-s / 2.0, 0.0), rot(s / 2.0, 0.0)], Stroke::new(1.5, col));
                    p.line_segment([rot(0.0, -s / 3.0), rot(0.0, s / 3.0)], Stroke::new(1.5, col));
                }
            }
            soft_blob(&p, at(0.8, 0.85), w.max(h) * 0.4, acc, 0.08);
        }
        Design::Synthwave => {
            // A striped sun on the horizon and a neon grid rolling toward you.
            let horizon = area.top() + h * 0.62;
            let sun_c = Pos2::new(area.center().x, horizon - h * 0.05);
            let sr = h * 0.2;
            let sun = hue_shift(acc, 30.0);
            p.circle_filled(sun_c, sr * 1.6, with_alpha(sun, 0.07));
            let mut m = egui::Mesh::default();
            let mut y = sun_c.y - sr;
            let mut band = 0;
            while y < sun_c.y + sr {
                let dy = y - sun_c.y;
                let half = (sr * sr - dy * dy).max(0.0).sqrt();
                let stripe_h = 6.0 + band as f32 * 0.6;
                if dy < 0.0 || band % 2 == 0 {
                    m.add_colored_rect(Rect::from_min_max(Pos2::new(sun_c.x - half, y), Pos2::new(sun_c.x + half, (y + stripe_h).min(horizon))), with_alpha(sun, 0.35));
                }
                y += stripe_h;
                band += 1;
            }
            p.add(m);
            p.rect_filled(Rect::from_min_max(Pos2::new(area.left(), horizon), area.max), 0.0, with_alpha(Color32::BLACK, 0.35));
            let grid = with_alpha(hue_shift(acc, -40.0), 0.35);
            for i in -14..=14 {
                let x_far = area.center().x + i as f32 * w * 0.03;
                let x_near = area.center().x + i as f32 * w * 0.16;
                p.line_segment([Pos2::new(x_far, horizon), Pos2::new(x_near, area.bottom())], Stroke::new(1.0, grid));
            }
            for j in 0..10 {
                let k = ((j as f32 + (t * 0.5).fract()) / 10.0).powi(2);
                let yy = horizon + (area.bottom() - horizon) * k;
                p.line_segment([Pos2::new(area.left(), yy), Pos2::new(area.right(), yy)], Stroke::new(1.0, with_alpha(grid, 0.3 + 0.7 * k)));
            }
        }
    }
}

/// Does the current design move when nothing else happens? (Classic and Mono don't.)
pub fn background_moves() -> bool {
    !matches!(design(), Design::Classic | Design::Mono)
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
        Design::Arctic => (0.5, 0.07),
        Design::Forest => (0.6, 0.08),
        Design::Ember => (0.42, 0.06),
        Design::Mono => (0.38, 0.045),
        Design::Pixel => (0.32, 0.05),
        Design::Hacker => (0.5, 0.08),
        Design::Decomposed => (0.55, 0.06),
        Design::Synthwave => (0.48, 0.07),
    }
}

/// Ember's entry opacity: a quick candle-like flicker (a fixed pattern, never random), then a
/// calm settle. The dips stay shallow so it never strobes.
fn ember_flicker(t: f32) -> f32 {
    if t <= 0.0 {
        return 0.0;
    }
    for (end, v) in [(0.08, 0.55), (0.16, 0.25), (0.26, 0.85), (0.34, 0.5)] {
        if t < end {
            return v;
        }
    }
    0.5 + 0.5 * ease_out_cubic(((t - 0.34) / 0.66).clamp(0.0, 1.0))
}

/// A rounded card with a title row. Cards come in one after another when a page opens, each
/// design in its own way, and get a soft accent outline on hover.
pub fn card<R>(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let title_t = super::i18n::t(title);
    let title: &str = &title_t;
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
        Design::Arctic => (-(1.0 - ease_out_cubic(t)) * 7.0, 0.0, 0.08 + 0.92 * ease_out_cubic(t)),
        Design::Forest => ((1.0 - ease_out_cubic(t)) * 16.0, 0.0, 0.03 + 0.97 * t * t * (3.0 - 2.0 * t)),
        Design::Ember => ((1.0 - ease_out_cubic(t)) * 5.0, 0.0, ember_flicker(t)),
        Design::Mono => (0.0, 0.0, if t > 0.0 { 1.0 } else { 0.0 }),
        // Pixel: moves and fades in four hard steps.
        Design::Pixel => {
            let q = (t * 4.0).ceil() / 4.0;
            ((1.0 - q) * 16.0, 0.0, q)
        }
        // Hacker: a short flicker, then it decrypts (revealed top to bottom, as in Terminal).
        Design::Hacker => (0.0, 0.0, if t < 0.12 { 0.35 } else if t < 0.2 { 0.1 } else { 1.0 }),
        // Decomposed: from a scattered spot (each card its own) into place.
        Design::Decomposed => {
            let k = 1.0 - ease_out_back(t);
            let sx = ((idx as f32 * 2.399).sin()) * 60.0;
            let sy = ((idx as f32 * 1.7).cos()).abs() * 30.0;
            (sy * k.max(0.0), sx * k, 0.1 + 0.9 * ease_out_cubic(t))
        }
        Design::Synthwave => ((1.0 - ease_out_cubic(t)) * 22.0, 0.0, 0.05 + 0.95 * ease_out_cubic(t)),
    };
    if moving && dy > 0.0 {
        ui.add_space(dy);
    }
    // Arctic slides down from just above its place. Less than the item spacing (8), so it
    // never covers the card above.
    if moving && d == Design::Arctic && dy < 0.0 {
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
    if matches!(d, Design::Terminal | Design::Hacker) && moving && last_h > 0.0 {
        let top = ui.cursor().top();
        let mut c = clip_before;
        c.max.y = c.max.y.min(top + 30.0 + (last_h - 30.0).max(0.0) * ease_out_cubic(t));
        ui.set_clip_rect(c);
    }
    // Soft shadow under Paper and Clay cards.
    let shadow_at = ui.cursor().min;
    // 3D hover: a slot behind the card for its lift shadow.
    let depth_slot = ui.painter().add(Shape::Noop);
    // Where the title landed (Mono draws its accent underline under it).
    let mut title_rect: Option<Rect> = None;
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
                let r = ui.label(RichText::new(shown_title).font(strong_font(16.0)).color(if d == Design::Terminal { acc } else { TEXT() }));
                title_rect = Some(r.rect);
                ui.add_space(6.0);
            }
            add(ui)
        });
    ui.set_clip_rect(clip_before);
    let rect = shown.response.rect;
    ctx.data_mut(|dt| dt.insert_temp(hid, rect.height()));
    if !moving {
        hover_depth(ui, hid.with("depth"), rect, depth_slot, rounding, acc);
    }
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
        Design::Arctic => {
            // A frosty edge along the top, brighter while the card arrives.
            let col = tint(LINE(), acc_rgb(acc), 0.5);
            let a = (0.45 + 0.4 * (1.0 - t)) * op;
            fade_line(p, rect.left_top() + Vec2::new(rounding * 0.5, 1.5), rect.right_top() + Vec2::new(-rounding * 0.5, 1.5), 1.5, col, a);
        }
        Design::Ember => {
            // A warm glow on the outline while the card flickers in.
            if t < 1.0 {
                p.rect_stroke(rect, rounding, Stroke::new(1.5, warm_of(acc).linear_multiply(0.7 * (1.0 - t))));
            }
        }
        Design::Mono => {
            // The accent underline sweeps across the title, then stays.
            if let Some(tr) = title_rect {
                let len = tr.width() * ease_out_cubic(t);
                if len > 0.5 {
                    p.rect_filled(Rect::from_min_size(Pos2::new(tr.left(), tr.bottom() + 1.0), Vec2::new(len, 2.0)), 0.0, acc);
                }
            }
        }
        Design::Pixel => {
            // Pixel notches in the corners.
            let s = 4.0;
            for c in [rect.left_top(), rect.right_top() - Vec2::new(s, 0.0), rect.left_bottom() - Vec2::new(0.0, s), rect.right_bottom() - Vec2::new(s, s)] {
                p.rect_filled(Rect::from_min_size(c, Vec2::splat(s)), 0.0, acc.linear_multiply(0.8 * op));
            }
        }
        Design::Hacker => {
            // Corner brackets in the accent.
            let l = 12.0;
            let st = Stroke::new(1.5, acc.linear_multiply(0.85 * op));
            let (a, b, c2, d2) = (rect.left_top(), rect.right_top(), rect.left_bottom(), rect.right_bottom());
            for (o, dx, dy) in [(a, 1.0, 1.0), (b, -1.0, 1.0), (c2, 1.0, -1.0), (d2, -1.0, -1.0)] {
                p.line_segment([o, o + Vec2::new(l * dx, 0.0)], st);
                p.line_segment([o, o + Vec2::new(0.0, l * dy)], st);
            }
        }
        Design::Decomposed => {
            // A ghost outline, offset, that snaps into place as the card lands.
            let off = 6.0 * (1.0 - ease_out_cubic(t)) + 3.0;
            p.rect_stroke(rect.translate(Vec2::new(off, off)), rounding, Stroke::new(1.0, acc.linear_multiply(0.45 * op)));
        }
        Design::Synthwave => {
            // A neon bottom edge, brighter while the card rises.
            let a = (0.5 + 0.5 * (1.0 - t)) * op;
            p.line_segment([rect.left_bottom() + Vec2::new(rounding, -0.5), rect.right_bottom() + Vec2::new(-rounding, -0.5)], Stroke::new(2.0, acc.linear_multiply(a)));
        }
        Design::Paper | Design::Clay | Design::Forest => {
            let sh = match d {
                Design::Clay => 10.0,
                Design::Forest => 7.0,
                _ => 5.0,
            };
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
    stat_sized(ui, caption, value, hint, color, false);
}

/// A stat tile that fills the width it's given (results screen grid).
pub fn stat_fill(ui: &mut egui::Ui, caption: &str, value: &str, hint: &str, color: Color32) {
    stat_sized(ui, caption, value, hint, color, true);
}

fn stat_sized(ui: &mut egui::Ui, caption: &str, value: &str, hint: &str, color: Color32, fill: bool) {
    egui::Frame::none()
        .fill(CARD_HI())
        .rounding(Rounding::same((design().rounding() * 0.83).min(10.0)))
        .inner_margin(egui::Margin::symmetric(14.0, 10.0))
        .show(ui, |ui| {
            ui.set_min_width(if fill { ui.available_width().max(150.0) } else { 150.0 });
            ui.vertical(|ui| {
                ui.label(RichText::new(super::i18n::t(caption)).size(12.0).color(DIM()));
                ui.label(RichText::new(value).font(strong_font(22.0)).color(color));
                if !hint.is_empty() {
                    ui.label(RichText::new(super::i18n::t(hint)).size(11.5).color(FAINT()));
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
    ui.add(egui::Button::new(RichText::new(super::i18n::t(text)).font(strong_font(15.0)).color(on_color(acc))).fill(acc).min_size(Vec2::new(0.0, 36.0)).rounding(Rounding::same(r)))
}

pub fn secondary(ui: &mut egui::Ui, text: &str) -> egui::Response {
    let r = (design().rounding() * 0.75).min(9.0);
    ui.add(egui::Button::new(RichText::new(super::i18n::t(text)).size(14.5)).min_size(Vec2::new(0.0, 34.0)).rounding(Rounding::same(r)))
}

/// A small coloured label with a soft background.
pub fn pill(ui: &mut egui::Ui, text: &str, color: Color32) {
    egui::Frame::none()
        .fill(color.linear_multiply(0.16))
        .rounding(Rounding::same(if design() == Design::Terminal { 0.0 } else { 20.0 }))
        .inner_margin(egui::Margin::symmetric(10.0, 3.0))
        .show(ui, |ui| {
            ui.label(RichText::new(super::i18n::t(text)).size(12.0).color(color));
        });
}

pub fn heading(ui: &mut egui::Ui, title: &str, sub: &str) {
    let (title_t, sub_t) = (super::i18n::t(title), super::i18n::t(sub));
    let (title, sub): (&str, &str) = (&title_t, &sub_t);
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

#[cfg(test)]
mod tilt_tests {
    use super::*;

    #[test]
    fn tilt_turns_toward_the_mouse_and_keeps_the_middle() {
        let c = Pos2::new(100.0, 100.0);
        // Mouse on the right: the right edge comes closer (bigger), the left goes away.
        let t = Tilt { ry: 12f32.to_radians(), rx: 0.0, lift: 0.0 };
        let right = t.project(c, Pos2::new(200.0, 100.0));
        let left = t.project(c, Pos2::new(0.0, 100.0));
        assert!((t.project(c, c) - c).length() < 1e-4, "the middle stays");
        assert!((right.x - c.x) > (c.x - left.x), "right side nearer: {right:?} {left:?}");
        // Mouse at the bottom: the bottom edge comes closer.
        let t2 = Tilt { ry: 0.0, rx: -(12f32.to_radians()), lift: 0.0 };
        let bottom = t2.project(c, Pos2::new(100.0, 200.0));
        let top = t2.project(c, Pos2::new(100.0, 0.0));
        assert!((bottom.y - c.y) > (c.y - top.y), "bottom nearer: {bottom:?} {top:?}");
        // No tilt: nothing moves.
        let p = Pos2::new(37.0, 12.0);
        assert_eq!(Tilt::default().project(c, p), p);
    }
}
