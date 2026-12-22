// SPDX-License-Identifier: MIT
//! The Aim DNA card: your aim style as a tall (9:16) collectible card to post on TikTok,
//! Instagram or Discord. It floats in 3D: it drifts gently on its own, leans toward your cursor,
//! a holographic shine slides across it as it turns, and a glow and a shadow sit under it. Every
//! part of it (background, frame, radar, text, logo) is turned in 3D and drawn in perspective.
//! Card styles: Holo, Gold, Neon, Ice, Fire or your accent colour (here and on the Design page).
//! "Save image" straightens the card for one frame and keeps it as a PNG in Pictures\AimJuster.

use super::onboard;
use super::theme::*;
use super::App;
use aimjuster::core::aimdna::{self, Dna, TRAITS};
use aimjuster::core::insights::{self, ThenNow, Year};
use aimjuster::core::progression as pg;
use egui::{pos2, vec2, Color32, Pos2, Rect, RichText, Shape, Stroke, Vec2};

/// Which card is on the screen.
#[derive(Default, Clone, Copy, PartialEq, Debug)]
pub enum View {
    #[default]
    Dna,
    ThenNow,
    /// One card of "My year in aim".
    Year(usize),
}

/// The year's cards: (big text, what it is, one line under it).
fn year_cards(y: &Year) -> Vec<(String, String, String)> {
    let t = |s: &str| super::i18n::t(s).to_string();
    let mut v = vec![
        (y.rounds.to_string(), t("rounds played"), format!("{:.1} h · {} {}", y.hours, y.days, t("days"))),
        (y.streak.to_string(), t(if y.streak == 1 { "day in a row" } else { "days in a row" }), t("Your longest streak")),
    ];
    if let Some((name, a, b)) = &y.improved {
        v.push((format!("+{:.0}%", (b / a - 1.0) * 100.0), t("biggest improvement"), format!("{}: {a:.0} → {b:.0}", t(name))));
    }
    v.push((format!("{:.0}", y.best.1), t("best score"), t(&y.best.0)));
    v.push((format!("{}×", y.favourite.1), t("most played"), t(&y.favourite.0)));
    v
}

#[derive(Default)]
pub struct AimDnaUi {
    pub open: bool,
    pub view: View,
    since: f64,
    /// Where the card is on screen (to cut it out of the screenshot).
    card: Option<Rect>,
    /// Draw the card flat (for the picture) until the screenshot arrives.
    flat: bool,
    /// Ask for the screenshot next frame (after one flat frame has been drawn).
    want_shot: bool,
    capturing: bool,
    saved: Option<std::path::PathBuf>,
}

/// (id, name, top colour, bottom colour, frame, archetype text, shine strength)
pub const STYLES: [(&str, &str, [u8; 3], [u8; 3], [u8; 3], [u8; 3], f32); 6] = [
    ("holo", "Holo", [70, 52, 140], [12, 10, 26], [190, 160, 255], [255, 214, 102], 0.38),
    ("gold", "Gold", [150, 110, 30], [28, 20, 8], [255, 214, 102], [255, 240, 190], 0.30),
    ("neon", "Neon", [150, 20, 90], [14, 6, 24], [255, 61, 127], [255, 179, 71], 0.32),
    ("ice", "Ice", [40, 110, 160], [8, 16, 30], [160, 230, 255], [255, 255, 255], 0.30),
    ("fire", "Fire", [170, 50, 20], [24, 8, 6], [255, 150, 60], [255, 220, 120], 0.28),
    ("accent", "Accent", [0, 0, 0], [10, 8, 18], [0, 0, 0], [255, 214, 102], 0.26),
];

fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

/// The colours for a style id: (top, bottom, frame, archetype text, shine). Accent uses your
/// accent colour; an unknown id is Holo.
pub fn style(id: &str, acc: Color32) -> (Color32, Color32, Color32, Color32, f32) {
    let s = STYLES.iter().find(|s| s.0 == id).unwrap_or(&STYLES[0]);
    if s.0 == "accent" {
        return (hue_shift(acc, -20.0).linear_multiply(0.6), rgb(s.3), acc, rgb(s.5), s.6);
    }
    (rgb(s.2), rgb(s.3), rgb(s.4), rgb(s.5), s.6)
}

/// Turns flat card points into the floating, leaning card on screen.
struct Card3d {
    c: Pos2,
    t: Tilt,
    bob: Vec2,
}

impl Card3d {
    fn p(&self, q: Pos2) -> Pos2 {
        self.t.project(self.c, q) + self.bob
    }
    /// How much bigger or smaller things look around `q` (for text sizes).
    fn k(&self, q: Pos2) -> f32 {
        ((self.p(q + vec2(20.0, 0.0)) - self.p(q)).length() / 20.0).clamp(0.6, 1.6)
    }
    fn quad(&self, painter: &egui::Painter, r: Rect, top: Color32, bottom: Color32) {
        let mut m = egui::Mesh::default();
        m.colored_vertex(self.p(r.left_top()), top);
        m.colored_vertex(self.p(r.right_top()), top);
        m.colored_vertex(self.p(r.right_bottom()), bottom);
        m.colored_vertex(self.p(r.left_bottom()), bottom);
        m.add_triangle(0, 1, 2);
        m.add_triangle(0, 2, 3);
        painter.add(m);
    }
    #[allow(clippy::too_many_arguments)]
    fn text(&self, painter: &egui::Painter, at: Pos2, align: egui::Align2, text: impl ToString, size: f32, bold: bool, col: Color32) {
        let k = self.k(at);
        let font = if bold { strong_font(size * k) } else { egui::FontId::proportional(size * k) };
        painter.text(self.p(at), align, text.to_string(), font, col);
    }
    fn line(&self, painter: &egui::Painter, pts: &[Pos2], stroke: Stroke) {
        painter.add(Shape::line(pts.iter().map(|q| self.p(*q)).collect(), stroke));
    }
}

/// The part of a convex polygon inside the rectangle (Sutherland-Hodgman), in flat card space.
fn clip_to(r: Rect, poly: &[Pos2]) -> Vec<Pos2> {
    type Inside = fn(Pos2, Rect) -> bool;
    type Cut = fn(Pos2, Pos2, Rect) -> Pos2;
    let edges: [(Inside, Cut); 4] = [
        (|p, r| p.x >= r.left(), |a, b, r| a + (b - a) * ((r.left() - a.x) / (b.x - a.x))),
        (|p, r| p.x <= r.right(), |a, b, r| a + (b - a) * ((r.right() - a.x) / (b.x - a.x))),
        (|p, r| p.y >= r.top(), |a, b, r| a + (b - a) * ((r.top() - a.y) / (b.y - a.y))),
        (|p, r| p.y <= r.bottom(), |a, b, r| a + (b - a) * ((r.bottom() - a.y) / (b.y - a.y))),
    ];
    let mut out = poly.to_vec();
    for (inside, cut) in edges {
        let inp = std::mem::take(&mut out);
        if inp.is_empty() {
            break;
        }
        for i in 0..inp.len() {
            let (a, b) = (inp[i], inp[(i + 1) % inp.len()]);
            match (inside(a, r), inside(b, r)) {
                (true, true) => out.push(b),
                (true, false) => out.push(cut(a, b, r)),
                (false, true) => {
                    out.push(cut(a, b, r));
                    out.push(b);
                }
                _ => {}
            }
        }
    }
    out
}

/// The six-trait radar (k = how far it has grown in, 0-1), over an earlier one if given.
#[allow(clippy::too_many_arguments)]
fn radar(c3: &Card3d, p: &egui::Painter, c: Pos2, r: f32, traits: &[f32; 6], k: f32, col: Color32, before: Option<&[f32; 6]>) {
    let at = |i: usize, f: f32| {
        let a = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::TAU / 6.0;
        c + vec2(a.cos(), a.sin()) * r * f
    };
    for ring in [0.25, 0.5, 0.75, 1.0] {
        let pts: Vec<Pos2> = (0..=6).map(|i| at(i % 6, ring)).collect();
        c3.line(p, &pts, Stroke::new(1.0, Color32::from_white_alpha(30)));
    }
    for i in 0..6 {
        c3.line(p, &[c, at(i, 1.0)], Stroke::new(1.0, Color32::from_white_alpha(24)));
    }
    if let Some(b) = before {
        let old: Vec<Pos2> = (0..=6).map(|i| at(i % 6, (b[i % 6] / 100.0).max(0.04))).collect();
        c3.line(p, &old, Stroke::new(2.5, Color32::from_white_alpha(150)));
    }
    let shape: Vec<Pos2> = (0..6).map(|i| at(i, (traits[i] / 100.0).max(0.04) * k)).collect();
    // Filled as a fan from the middle (the shape may not be convex).
    let mut m = egui::Mesh::default();
    m.colored_vertex(c3.p(c), see_through(col, 0.38));
    for q in &shape {
        m.colored_vertex(c3.p(*q), see_through(col, 0.38));
    }
    for i in 0..6u32 {
        m.add_triangle(0, i + 1, (i + 1) % 6 + 1);
    }
    p.add(m);
    let mut outline = shape.clone();
    outline.push(shape[0]);
    c3.line(p, &outline, Stroke::new(3.0, col));
    for q in &shape {
        p.circle_filled(c3.p(*q), 5.0 * c3.k(*q), Color32::WHITE);
    }
    for (i, name) in TRAITS.iter().enumerate() {
        let q = at(i, 1.24);
        c3.text(p, q, egui::Align2::CENTER_CENTER, match before { Some(b) => format!("{}\n{:.0} → {:.0}", name.to_uppercase(), b[i], traits[i]), None => format!("{}\n{:.0}", name.to_uppercase(), traits[i]) }, r * 0.085, false, Color32::from_white_alpha(230));
    }
}

impl App {
    pub fn open_aim_dna(&mut self) {
        self.aimdna.open = true;
        self.aimdna.view = View::Dna;
        self.aimdna.since = self.time;
        self.aimdna.saved = None;
    }

    /// The card style swatches (the Aim DNA screen and the Design page).
    pub fn dna_style_picker(&mut self, ui: &mut egui::Ui) {
        let acc = self.acc();
        ui.horizontal_wrapped(|ui| {
            for (id, name, ..) in STYLES {
                let (top, bottom, frame, _, _) = style(id, acc);
                let (r, resp) = ui.allocate_exact_size(vec2(60.0, 92.0), egui::Sense::click());
                let lift = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.12) * 4.0;
                let card = Rect::from_min_max(r.min + vec2(8.0, 2.0 - lift), pos2(r.max.x - 8.0, r.max.y - 22.0 - lift));
                let mut m = egui::Mesh::default();
                m.colored_vertex(card.left_top(), top);
                m.colored_vertex(card.right_top(), top);
                m.colored_vertex(card.right_bottom(), bottom);
                m.colored_vertex(card.left_bottom(), bottom);
                m.add_triangle(0, 1, 2);
                m.add_triangle(0, 2, 3);
                ui.painter().add(m);
                let on = self.settings.dna_style == id || (STYLES.iter().all(|s| s.0 != self.settings.dna_style) && id == "holo");
                ui.painter().rect_stroke(card, 3.0, Stroke::new(if on { 2.5 } else { 1.0 }, if on { frame } else { see_through(frame, 0.5) }));
                ui.painter().text(pos2(r.center().x, r.bottom() - 9.0), egui::Align2::CENTER_CENTER, super::i18n::s(name), egui::FontId::proportional(12.0), if on { TEXT() } else { DIM() });
                if resp.clicked() {
                    self.settings.dna_style = id.to_string();
                    self.save_settings();
                    super::feedback::play(&self.settings.feedback, super::feedback::Sfx::Tick);
                }
                resp.on_hover_cursor(egui::CursorIcon::PointingHand);
            }
        });
    }

    /// Full window while open. Returns true while it shows.
    pub fn aim_dna_screen(&mut self, ctx: &egui::Context) -> bool {
        if !self.aimdna.open {
            return false;
        }
        let acc = self.acc();
        let now = ctx.input(|i| i.time);
        let still = self.settings.calm() || self.tour.is_some();
        let t = if still { 10.0 } else { now - self.aimdna.since };
        if !still || self.aimdna.capturing || self.aimdna.want_shot {
            ctx.request_repaint();
        }
        // The picture: one flat frame has been drawn, now photograph it.
        if self.aimdna.want_shot {
            self.aimdna.want_shot = false;
            self.aimdna.capturing = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot);
        } else if self.aimdna.capturing {
            let shot = ctx.input(|i| i.events.iter().find_map(|e| if let egui::Event::Screenshot { image, .. } = e { Some(image.clone()) } else { None }));
            if let (Some(img), Some(card)) = (shot, self.aimdna.card) {
                self.aimdna.capturing = false;
                self.aimdna.flat = false;
                let ppp = ctx.pixels_per_point();
                let (x0, y0) = ((card.left() * ppp).round().max(0.0) as usize, (card.top() * ppp).round().max(0.0) as usize);
                let (x1, y1) = (((card.right() * ppp).round() as usize).min(img.size[0]), ((card.bottom() * ppp).round() as usize).min(img.size[1]));
                let (w, h) = (x1.saturating_sub(x0), y1.saturating_sub(y0));
                let mut rgba = Vec::with_capacity(w * h * 4);
                for y in y0..y1 {
                    for x in x0..x1 {
                        let c = img.pixels[y * img.size[0] + x];
                        rgba.extend_from_slice(&[c.r(), c.g(), c.b(), 255]);
                    }
                }
                let folder = dirs::picture_dir().unwrap_or_else(|| self.dir.clone()).join("AimJuster");
                let _ = std::fs::create_dir_all(&folder);
                let path = folder.join(format!("{}-{}.png", match self.aimdna.view { View::Dna => "AimDNA".to_string(), View::ThenNow => "AimDNA-then-and-now".into(), View::Year(i) => format!("AimJuster-year-{}", i + 1) }, aimjuster::core::store::now_stamp().replace([':', ' '], "-")));
                if w > 0 && h > 0 && aimjuster::core::png::save_rgba(&path, w, h, &rgba) {
                    self.toast(format!("{} {}", super::i18n::t("Saved"), super::theme::show_path(&path)), GOOD);
                    super::feedback::play(&self.settings.feedback, super::feedback::Sfx::Unlock);
                    self.aimdna.saved = Some(path);
                } else {
                    self.toast(super::i18n::s("Couldn't save the picture."), BAD);
                }
            }
        }
        let prog = self.progress().clone();
        let dna: Option<Dna> = aimdna::compute(&prog);
        let today = aimjuster::core::training::day_of(&aimjuster::core::store::now_stamp());
        let view = self.aimdna.view;
        let then_now = if view == View::ThenNow { insights::then_now(&prog, today) } else { ThenNow::Wait(0) };
        let show_year = insights::year_to_show(today);
        let year = insights::year(&prog, show_year).map(|y| year_cards(&y)).unwrap_or_default();
        // Is there anything on this card to save?
        let ready = match view {
            View::Dna => dna.is_some(),
            View::ThenNow => matches!(then_now, ThenNow::Both(_)),
            View::Year(_) => !year.is_empty(),
        };
        let g = &prog.growth;
        let name = self.account.session.as_ref().map(|s| s.username.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| if self.settings.profile.name.is_empty() { super::i18n::s("Player") } else { self.settings.profile.name.clone() });
        let (top, bottom, frame, title_col, shine) = style(&self.settings.dna_style, acc);
        let mut close = false;
        let mut save = false;
        onboard::ambient(ctx, frame, now, still);
        egui::CentralPanel::default().frame(egui::Frame::none()).show(ctx, |ui| {
            let area = ui.max_rect();
            let h = (area.height() - 100.0).clamp(480.0, 1040.0);
            let w = h * 9.0 / 16.0;
            let card = Rect::from_center_size(pos2(area.center().x - 170.0, area.center().y), vec2(w, h));
            self.aimdna.card = Some(card);
            // 3D: lean toward the cursor (up to 16°, smoothed), drift a little on its own.
            let flat = self.aimdna.flat || still;
            let mouse = ctx.input(|i| i.pointer.hover_pos()).filter(|p| card.expand(140.0).contains(*p));
            let (ty, tx) = match mouse {
                Some(m) => (((m.x - card.center().x) / (w * 0.6)).clamp(-1.0, 1.0) * 0.28, -((m.y - card.center().y) / (h * 0.6)).clamp(-1.0, 1.0) * 0.28),
                None => (0.0, 0.0),
            };
            let ry = ctx.animate_value_with_time(egui::Id::new("aimdna-ry"), ty, 0.18);
            let rx = ctx.animate_value_with_time(egui::Id::new("aimdna-rx"), tx, 0.18);
            let tt = now as f32;
            // The screenshot tour shows it leaning, without motion.
            let tl = if self.tour.is_some() && !self.aimdna.flat { Tilt { rx: -0.08, ry: 0.2, lift: 1.0 } } else if flat { Tilt::default() } else { Tilt { rx: rx + (tt * 0.7).sin() * 0.035, ry: ry + (tt * 0.53).cos() * 0.05, lift: if mouse.is_some() { 1.0 } else { 0.0 } } };
            let bob = if flat { Vec2::ZERO } else { vec2(0.0, (tt * 1.1).sin() * 6.0) };
            let c3 = Card3d { c: card.center(), t: tl, bob };
            let p = ui.painter();
            let s = h / 1100.0;
            // Shadow and glow under the card (the shadow moves against the lean, like light from above).
            let posed = !flat || (self.tour.is_some() && !self.aimdna.flat);
            if posed {
                let sh = card.center() + vec2(-tl.ry * 140.0, 30.0 + tl.rx * 70.0) - bob * 0.5;
                soft_blob(p, sh, w * 0.72, Color32::BLACK, 0.55);
                soft_blob(p, card.center() + bob, w * 0.95, frame, 0.16 + 0.06 * (tt * 2.0).sin());
            }
            // The card: background, a glow near the top, and a double frame.
            c3.quad(p, card, top, bottom);
            soft_blob(p, c3.p(card.center_top() + vec2(0.0, h * 0.18)), w * 0.8, frame, 0.20);
            let ring = |r: Rect| [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
            c3.line(p, &ring(card), Stroke::new(3.0, frame));
            c3.line(p, &ring(card.shrink(10.0 * s)), Stroke::new(1.0, see_through(frame, 0.45)));
            let mut y = card.top() + 74.0 * s;
            c3.text(p, pos2(card.center().x, y), egui::Align2::CENTER_CENTER, match view { View::Dna => "MY AIM DNA".to_string(), View::ThenNow => super::i18n::s("THEN AND NOW"), View::Year(_) => format!("{} {show_year}", super::i18n::t("MY YEAR IN AIM")) }, 28.0 * s, true, Color32::from_white_alpha(205));
            y += 48.0 * s;
            // Long names shrink to stay on the card (usernames can be 20 characters).
            let fit = |text: &str, size: f32| {
                let tw = ui.fonts(|f| f.layout_no_wrap(text.to_string(), strong_font(size * s), Color32::WHITE).size().x);
                size * s * ((w - 70.0 * s) / tw.max(1.0)).min(1.0)
            };
            c3.text(p, pos2(card.center().x, y), egui::Align2::CENTER_CENTER, &name, fit(&name, 46.0), true, Color32::WHITE);
            let k = onboard::ease((t / 0.9) as f32);
            let middle = |text: String| {
                c3.text(p, card.center(), egui::Align2::CENTER_CENTER, &text, fit(&text, 24.0), false, Color32::WHITE);
            };
            match &dna {
                _ if view == View::ThenNow => match &then_now {
                    ThenNow::Both(b) => {
                        let (a, d) = &**b;
                        // The headline: the trait that moved most.
                        let i = (0..6).max_by(|x, y| (d.traits[*x] - a.traits[*x]).total_cmp(&(d.traits[*y] - a.traits[*y]))).unwrap_or(0);
                        let up = d.traits[i] - a.traits[i];
                        let head = if up >= 0.5 { format!("{} +{up:.0}", TRAITS[i].to_uppercase()) } else { super::i18n::s("HOLDING STEADY") };
                        y += 76.0 * s;
                        c3.text(p, pos2(card.center().x, y), egui::Align2::CENTER_CENTER, &head, fit(&head, 52.0), true, title_col);
                        y += 48.0 * s;
                        c3.text(p, pos2(card.center().x, y), egui::Align2::CENTER_CENTER, super::i18n::s("White line: a month ago. Colour: now."), 20.0 * s, false, Color32::from_white_alpha(215));
                        radar(&c3, p, pos2(card.center().x, card.top() + h * 0.535), w * 0.27, &d.traits, k, frame, Some(&a.traits));
                        let sy = card.top() + h * 0.80;
                        for (i, (v, l)) in [(format!("{} → {}", a.archetype, d.archetype), super::i18n::s("AIM STYLE")), (format!("{} → {}", a.rounds, d.rounds), super::i18n::s("ROUNDS"))].iter().enumerate() {
                            let ly = sy - 22.0 * s + i as f32 * 58.0 * s;
                            c3.text(p, pos2(card.center().x, ly), egui::Align2::CENTER_CENTER, v, fit(v, 24.0), true, Color32::WHITE);
                            c3.text(p, pos2(card.center().x, ly + 24.0 * s), egui::Align2::CENTER_CENTER, l, 14.0 * s, false, Color32::from_white_alpha(165));
                        }
                    }
                    ThenNow::Wait(0) => middle(super::i18n::s("Play five rounds to compare with a month ago")),
                    ThenNow::Wait(d) => middle(format!("{} {d} {}", super::i18n::t("Ready in"), super::i18n::t(if *d == 1 { "day" } else { "days" }))),
                },
                _ if matches!(view, View::Year(_)) => {
                    let View::Year(i) = view else { unreachable!() };
                    match year.get(i) {
                        Some((big, what, line)) => {
                            let cy = card.top() + h * 0.47;
                            let size = fit(big, 210.0) * (0.85 + 0.15 * k);
                            c3.text(p, pos2(card.center().x, cy), egui::Align2::CENTER_CENTER, big, size, true, title_col);
                            c3.text(p, pos2(card.center().x, cy + 150.0 * s), egui::Align2::CENTER_CENTER, what, fit(what, 40.0), true, Color32::WHITE);
                            c3.text(p, pos2(card.center().x, cy + 205.0 * s), egui::Align2::CENTER_CENTER, line, fit(line, 24.0), false, Color32::from_white_alpha(200));
                        }
                        None => middle(format!("{} {} {}", super::i18n::t("Play"), aimdna::MIN_ROUNDS, super::i18n::t("rounds to start your year"))),
                    }
                }
                Some(d) => {
                    y += 76.0 * s;
                    c3.text(p, pos2(card.center().x, y), egui::Align2::CENTER_CENTER, d.archetype.to_uppercase(), 52.0 * s, true, title_col);
                    y += 48.0 * s;
                    c3.text(p, pos2(card.center().x, y), egui::Align2::CENTER_CENTER, d.tagline, 20.0 * s, false, Color32::from_white_alpha(215));
                    radar(&c3, p, pos2(card.center().x, card.top() + h * 0.535), w * 0.27, &d.traits, k, frame, None);
                    let sy = card.top() + h * 0.80;
                    let stats = [
                        (if g.ranked.placed() { pg::rank_name(g.ranked.step) } else { super::i18n::s("Unranked") }, super::i18n::s("RANK")),
                        (format!("{}", g.level().0), super::i18n::s("LEVEL")),
                        (format!("{}", d.rounds), super::i18n::s("ROUNDS")),
                        (format!("{:.1} h", d.hours), super::i18n::s("TRAINED")),
                    ];
                    for (i, (v, l)) in stats.iter().enumerate() {
                        let x = card.left() + w * (0.125 + 0.25 * i as f32);
                        c3.text(p, pos2(x, sy), egui::Align2::CENTER_CENTER, v, 26.0 * s, true, Color32::WHITE);
                        c3.text(p, pos2(x, sy + 30.0 * s), egui::Align2::CENTER_CENTER, l, 15.0 * s, false, Color32::from_white_alpha(165));
                    }
                }
                None => {
                    c3.text(p, card.center(), egui::Align2::CENTER_CENTER, format!("{} {} {}", super::i18n::t("Play"), aimdna::MIN_ROUNDS, super::i18n::t("rounds to read your aim style")), 22.0 * s, false, Color32::WHITE);
                }
            }
            // Footer: where to get it.
            let fy = card.bottom() - 70.0 * s;
            c3.line(p, &[pos2(card.left() + 40.0 * s, fy - 30.0 * s), pos2(card.right() - 40.0 * s, fy - 30.0 * s)], Stroke::new(1.0, Color32::from_white_alpha(45)));
            if let Some(tex) = &self.icon {
                let ir = Rect::from_center_size(pos2(card.left() + 70.0 * s, fy + 8.0 * s), vec2(46.0 * s, 46.0 * s));
                let mut m = egui::Mesh::with_texture(tex.id());
                for (q, uv) in [(ir.left_top(), pos2(0.0, 0.0)), (ir.right_top(), pos2(1.0, 0.0)), (ir.right_bottom(), pos2(1.0, 1.0)), (ir.left_bottom(), pos2(0.0, 1.0))] {
                    m.vertices.push(egui::epaint::Vertex { pos: c3.p(q), uv, color: Color32::WHITE });
                }
                m.add_triangle(0, 1, 2);
                m.add_triangle(0, 2, 3);
                p.add(m);
            }
            c3.text(p, pos2(card.left() + 106.0 * s, fy - 4.0 * s), egui::Align2::LEFT_CENTER, "AimJuster", 24.0 * s, true, Color32::WHITE);
            c3.text(p, pos2(card.left() + 106.0 * s, fy + 22.0 * s), egui::Align2::LEFT_CENTER, super::i18n::s("Free aim trainer · get it on GitHub"), 15.0 * s, false, Color32::from_white_alpha(175));
            // Holographic shine: a diagonal band that slides across as the card turns.
            if posed {
                let along = 0.5 + tl.ry / 0.28 * 0.65 + (tt * 0.25).sin() * 0.06;
                let x = card.left() + card.width() * along;
                for (wide, a) in [(70.0 * s, shine * 0.35), (24.0 * s, shine)] {
                    let band = [pos2(x - wide + h * 0.2, card.top() - 40.0), pos2(x + wide + h * 0.2, card.top() - 40.0), pos2(x + wide - h * 0.2, card.bottom() + 40.0), pos2(x - wide - h * 0.2, card.bottom() + 40.0)];
                    let poly = clip_to(card, &band);
                    if poly.len() >= 3 {
                        p.add(Shape::convex_polygon(poly.iter().map(|q| c3.p(*q)).collect(), Color32::from_white_alpha((a * 110.0) as u8), Stroke::NONE));
                    }
                }
            }

            // Beside the card: what it is, save, and the styles.
            let side = Rect::from_min_size(pos2(card.right() + 70.0, card.top() + 30.0), vec2(320.0, h - 60.0));
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(side), |ui| {
                ui.label(RichText::new(super::i18n::s("Aim DNA")).font(strong_font(26.0)));
                ui.label(RichText::new(super::i18n::t("Your aim style from the rounds you've played. Move your mouse over the card, then save it and post it.")).color(DIM()));
                ui.add_space(10.0);
                let mut to = view;
                ui.horizontal_wrapped(|ui| {
                    for (v, label) in [(View::Dna, "My card"), (View::ThenNow, "Then and now"), (View::Year(0), "My year")] {
                        let on = std::mem::discriminant(&v) == std::mem::discriminant(&view);
                        if ui.selectable_label(on, super::i18n::s(label)).clicked() && !on {
                            to = v;
                        }
                    }
                });
                if let View::Year(i) = view {
                    ui.horizontal(|ui| {
                        let n = year.len();
                        if ui.add_enabled(i > 0, egui::Button::new("◀")).clicked() {
                            to = View::Year(i - 1);
                        }
                        ui.label(RichText::new(format!("{} / {n}", (i + 1).min(n))).color(DIM()));
                        if ui.add_enabled(i + 1 < n, egui::Button::new("▶")).clicked() {
                            to = View::Year(i + 1);
                        }
                    });
                }
                if to != view && !self.aimdna.capturing && !self.aimdna.want_shot {
                    self.aimdna.view = to;
                    self.aimdna.since = self.time;
                    self.aimdna.saved = None;
                }
                ui.add_space(12.0);
                let busy = self.aimdna.capturing || self.aimdna.want_shot || self.aimdna.flat;
                if primary(ui, if busy { "Saving…" } else { "Save image" }, acc).clicked() && !busy && ready {
                    save = true;
                }
                if let Some(path) = self.aimdna.saved.clone() {
                    if secondary(ui, "Show in folder").clicked() {
                        let _ = std::process::Command::new("explorer").arg(format!("/select,{}", path.display())).spawn();
                    }
                }
                if secondary(ui, "Close  (Esc)").clicked() {
                    close = true;
                }
                ui.add_space(14.0);
                ui.label(RichText::new(super::i18n::s("CARD STYLE")).size(11.0).strong().color(FAINT()));
                self.dna_style_picker(ui);
                if let (Some(d), View::Dna) = (&dna, view) {
                    ui.add_space(12.0);
                    for (i, n) in TRAITS.iter().enumerate() {
                        ui.label(RichText::new(format!("{n}: {:.0}", d.traits[i])).size(13.0).color(DIM()));
                    }
                }
            });
        });
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            close = true;
        }
        if save {
            // Draw it flat this frame, photograph it next frame.
            self.aimdna.flat = true;
            self.aimdna.want_shot = true;
        }
        if close {
            self.aimdna.open = false;
            self.aimdna.flat = false;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shine_band_is_cut_to_the_card() {
        let r = Rect::from_min_max(pos2(0.0, 0.0), pos2(100.0, 200.0));
        let band = [pos2(40.0, -50.0), pos2(60.0, -50.0), pos2(60.0, 250.0), pos2(40.0, 250.0)];
        let poly = clip_to(r, &band);
        assert!(poly.len() >= 4);
        assert!(poly.iter().all(|p| r.expand(0.01).contains(*p)), "{poly:?}");
        assert!(clip_to(r, &[pos2(200.0, 0.0), pos2(300.0, 0.0), pos2(300.0, 50.0)]).is_empty(), "outside: nothing");
    }

    #[test]
    fn every_style_has_colours() {
        let acc = Color32::from_rgb(64, 214, 200);
        for (id, ..) in STYLES {
            let (top, bottom, frame, _, k) = style(id, acc);
            assert!(top != bottom && frame != Color32::TRANSPARENT && k > 0.0, "{id}");
        }
        assert_eq!(style("unknown", acc).2, style("holo", acc).2, "unknown style falls back to Holo");
    }
}
