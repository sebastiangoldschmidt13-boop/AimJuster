// SPDX-License-Identifier: MIT
//! The Aim DNA card: your aim style as a tall (9:16) card to post on TikTok, Instagram or
//! Discord. Your name, archetype, a radar of the six traits, rank, level and stats, and where to
//! get AimJuster. "Save image" photographs the card from the window (the same pixels you see) and
//! keeps it as a PNG in Pictures\AimJuster.

use super::onboard;
use super::theme::*;
use super::App;
use aimjuster::core::aimdna::{self, Dna, TRAITS};
use aimjuster::core::progression as pg;
use egui::{pos2, vec2, Color32, Pos2, Rect, RichText, Shape, Stroke};

#[derive(Default)]
pub struct AimDnaUi {
    pub open: bool,
    since: f64,
    /// Where the card is on screen (to cut it out of the screenshot).
    card: Option<Rect>,
    /// A screenshot was asked for; waiting for it.
    capturing: bool,
    saved: Option<std::path::PathBuf>,
}

fn grad(p: &egui::Painter, r: Rect, top: Color32, bottom: Color32) {
    let mut m = egui::Mesh::default();
    m.colored_vertex(r.left_top(), top);
    m.colored_vertex(r.right_top(), top);
    m.colored_vertex(r.right_bottom(), bottom);
    m.colored_vertex(r.left_bottom(), bottom);
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(m);
}

/// The six-trait radar (k = how far it has grown in, 0-1).
fn radar(p: &egui::Painter, c: Pos2, r: f32, traits: &[f32; 6], k: f32, acc: Color32) {
    let at = |i: usize, f: f32| {
        let a = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::TAU / 6.0;
        c + vec2(a.cos(), a.sin()) * r * f
    };
    for ring in [0.25, 0.5, 0.75, 1.0] {
        let pts: Vec<Pos2> = (0..=6).map(|i| at(i % 6, ring)).collect();
        p.add(Shape::line(pts, Stroke::new(1.0, Color32::from_white_alpha(28))));
    }
    for i in 0..6 {
        p.line_segment([c, at(i, 1.0)], Stroke::new(1.0, Color32::from_white_alpha(22)));
    }
    let shape: Vec<Pos2> = (0..6).map(|i| at(i, (traits[i] / 100.0).max(0.04) * k)).collect();
    // Filled as a fan from the middle (the shape may not be convex).
    let mut m = egui::Mesh::default();
    m.colored_vertex(c, see_through(acc, 0.35));
    for q in &shape {
        m.colored_vertex(*q, see_through(acc, 0.35));
    }
    for i in 0..6u32 {
        m.add_triangle(0, i + 1, (i + 1) % 6 + 1);
    }
    p.add(m);
    let mut outline = shape.clone();
    outline.push(shape[0]);
    p.add(Shape::line(outline, Stroke::new(3.0, acc)));
    for q in &shape {
        p.circle_filled(*q, 5.0, Color32::WHITE);
    }
    for (i, name) in TRAITS.iter().enumerate() {
        let q = at(i, 1.22);
        p.text(q, egui::Align2::CENTER_CENTER, format!("{}\n{:.0}", name.to_uppercase(), traits[i]), egui::FontId::proportional(r * 0.085), Color32::from_white_alpha(225));
    }
}

impl App {
    pub fn open_aim_dna(&mut self) {
        self.aimdna.open = true;
        self.aimdna.since = self.time;
        self.aimdna.saved = None;
    }

    /// Full window while open. Returns true while it shows.
    pub fn aim_dna_screen(&mut self, ctx: &egui::Context) -> bool {
        if !self.aimdna.open {
            return false;
        }
        let acc = self.acc();
        let now = ctx.input(|i| i.time);
        let still = self.settings.reduce_motion || self.tour.is_some();
        let t = if still { 10.0 } else { now - self.aimdna.since };
        if t < 2.0 {
            ctx.request_repaint();
        }
        // A screenshot asked for last frame: cut the card out and keep it.
        if self.aimdna.capturing {
            let shot = ctx.input(|i| i.events.iter().find_map(|e| if let egui::Event::Screenshot { image, .. } = e { Some(image.clone()) } else { None }));
            if let (Some(img), Some(card)) = (shot, self.aimdna.card) {
                self.aimdna.capturing = false;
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
                let path = folder.join(format!("AimDNA-{}.png", aimjuster::core::store::now_stamp().replace([':', ' '], "-")));
                if w > 0 && h > 0 && aimjuster::core::png::save_rgba(&path, w, h, &rgba) {
                    self.toast(format!("{} {}", super::i18n::t("Saved"), super::theme::show_path(&path)), GOOD);
                    super::feedback::play(&self.settings.feedback, super::feedback::Sfx::Unlock);
                    self.aimdna.saved = Some(path);
                } else {
                    self.toast(super::i18n::s("Couldn't save the picture."), BAD);
                }
            } else {
                ctx.request_repaint();
            }
        }
        let prog = self.progress().clone();
        let dna: Option<Dna> = aimdna::compute(&prog);
        let g = &prog.growth;
        let name = self.account.session.as_ref().map(|s| s.username.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| if self.settings.profile.name.is_empty() { super::i18n::s("Player") } else { self.settings.profile.name.clone() });
        let mut close = false;
        let mut save = false;
        onboard::ambient(ctx, acc, now, still);
        egui::CentralPanel::default().frame(egui::Frame::none()).show(ctx, |ui| {
            let area = ui.max_rect();
            let h = (area.height() - 60.0).clamp(480.0, 1100.0);
            let w = h * 9.0 / 16.0;
            let card = Rect::from_center_size(pos2(area.center().x - 140.0, area.center().y), vec2(w, h));
            self.aimdna.card = Some(card);
            let p = ui.painter_at(card);
            let k = onboard::ease((t / 0.9) as f32);
            grad(&p, card, hue_shift(acc, -20.0).linear_multiply(0.55), Color32::from_rgb(10, 8, 18));
            soft_blob(&p, card.center_top() + vec2(0.0, h * 0.18), w * 0.9, acc, 0.22);
            let s = h / 1100.0;
            let mut y = card.top() + 70.0 * s;
            p.text(pos2(card.center().x, y), egui::Align2::CENTER_CENTER, "MY AIM DNA", strong_font(30.0 * s), Color32::from_white_alpha(200));
            y += 46.0 * s;
            p.text(pos2(card.center().x, y), egui::Align2::CENTER_CENTER, &name, strong_font(46.0 * s), Color32::WHITE);
            match &dna {
                Some(d) => {
                    y += 74.0 * s;
                    p.text(pos2(card.center().x, y), egui::Align2::CENTER_CENTER, d.archetype.to_uppercase(), strong_font(52.0 * s), Color32::from_rgb(255, 214, 102));
                    y += 50.0 * s;
                    let tag = p.layout(d.tagline.to_string(), egui::FontId::proportional(22.0 * s), Color32::from_white_alpha(210), w - 80.0 * s);
                    let tw = tag.size().x;
                    p.galley(pos2(card.center().x - tw / 2.0, y - 12.0 * s), tag, Color32::WHITE);
                    let rc = pos2(card.center().x, card.top() + h * 0.535);
                    radar(&p, rc, w * 0.27, &d.traits, k, acc);
                    // Stats row.
                    let sy = card.top() + h * 0.80;
                    let stats = [
                        (if g.ranked.placed() { pg::rank_name(g.ranked.step) } else { super::i18n::s("Unranked") }, super::i18n::s("RANK")),
                        (format!("{}", g.level().0), super::i18n::s("LEVEL")),
                        (format!("{}", d.rounds), super::i18n::s("ROUNDS")),
                        (format!("{:.1} h", d.hours), super::i18n::s("TRAINED")),
                    ];
                    for (i, (v, l)) in stats.iter().enumerate() {
                        let x = card.left() + w * (0.125 + 0.25 * i as f32);
                        p.text(pos2(x, sy), egui::Align2::CENTER_CENTER, v, strong_font(26.0 * s), Color32::WHITE);
                        p.text(pos2(x, sy + 30.0 * s), egui::Align2::CENTER_CENTER, l, egui::FontId::proportional(15.0 * s), Color32::from_white_alpha(160));
                    }
                }
                None => {
                    p.text(card.center(), egui::Align2::CENTER_CENTER, format!("{} {} {}", super::i18n::t("Play"), aimdna::MIN_ROUNDS, super::i18n::t("rounds to read your aim style")), egui::FontId::proportional(22.0 * s), Color32::WHITE);
                }
            }
            // Footer: where to get it.
            let fy = card.bottom() - 70.0 * s;
            p.line_segment([pos2(card.left() + 40.0 * s, fy - 30.0 * s), pos2(card.right() - 40.0 * s, fy - 30.0 * s)], Stroke::new(1.0, Color32::from_white_alpha(40)));
            if let Some(tex) = &self.icon {
                p.image(tex.id(), Rect::from_center_size(pos2(card.left() + 70.0 * s, fy + 8.0 * s), vec2(46.0 * s, 46.0 * s)), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            }
            p.text(pos2(card.left() + 106.0 * s, fy - 4.0 * s), egui::Align2::LEFT_CENTER, "AimJuster", strong_font(24.0 * s), Color32::WHITE);
            p.text(pos2(card.left() + 106.0 * s, fy + 22.0 * s), egui::Align2::LEFT_CENTER, super::i18n::s("Free aim trainer · get it on GitHub"), egui::FontId::proportional(15.0 * s), Color32::from_white_alpha(170));
            p.rect_stroke(card, 0.0, Stroke::new(1.5, see_through(acc, 0.6)));

            // Buttons beside the card.
            let side = Rect::from_min_size(pos2(card.right() + 40.0, card.top() + 40.0), vec2(300.0, h - 80.0));
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(side), |ui| {
                ui.label(RichText::new(super::i18n::s("Aim DNA")).font(strong_font(26.0)));
                ui.label(RichText::new(super::i18n::t("Your aim style from the rounds you've played. Save it and post it: TikTok, Instagram, Discord.")).color(DIM()));
                ui.add_space(12.0);
                if primary(ui, if self.aimdna.capturing { "Saving…" } else { "Save image" }, acc).clicked() && !self.aimdna.capturing && dna.is_some() {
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
                if let Some(d) = &dna {
                    ui.add_space(16.0);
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
            self.aimdna.capturing = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot);
        }
        if close {
            self.aimdna.open = false;
        }
        true
    }
}
