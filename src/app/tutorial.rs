// SPDX-License-Identifier: MIT
//! The tutorial: a follow-along tour. The screen dims, a spotlight zooms in on the next thing to
//! click (with a soft pulse and an arrow from a short note), and the step goes on by itself once
//! you do it. "Show me" does it for you; Back, Skip and the step dots are always there. A soft tick
//! plays on each step (Settings: sound on or off, how dark the dimming is, replay).
//! Shown on first start after the welcome screen; replay it from Settings or Home.

use super::theme::*;
use super::{App, Page};
use egui::{pos2, vec2, Color32, Rect, RichText, Stroke};

/// What a step points at.
#[derive(Clone, Copy, PartialEq)]
pub enum Target {
    /// Nothing: the note sits in the middle.
    None,
    /// A page button in the sidebar; the step is done when that page is open.
    Nav(Page),
}

pub struct Step {
    pub title: &'static str,
    pub body: &'static str,
    pub target: Target,
}

pub const STEPS: &[Step] = &[
    Step { title: "Welcome to AimJuster", body: "A quick tour: follow the glowing spot and click what it shows. About a minute; skip any time.", target: Target::None },
    Step { title: "Your setup", body: "Open Settings: your account, language, look, devices and sound all live here.", target: Target::Nav(Page::Settings) },
    Step { title: "Make it feel like your game", body: "Open Calibrate and pick your game, mouse DPI and in-game sensitivity. Every round then turns exactly like your game.", target: Target::Nav(Page::Calibrate) },
    Step { title: "Train", body: "Open the Training path: levels with stars, from first flicks to mastery. Click a level to play it.", target: Target::Nav(Page::Training) },
    Step { title: "Skills and Minecraft", body: "Open Skills training: one skill at a time, plus Minecraft bridging and 1v1.", target: Target::Nav(Page::Skills) },
    Step { title: "Compete", body: "Open Ranked: five placement matches give you a division (Iron 1 to Grandmaster 5), then every match moves your rank points. The daily challenge and the league are next to it.", target: Target::Nav(Page::Rank) },
    Step { title: "See your progress", body: "Open Stats & progress: every round, your bests, and where your first clicks land.", target: Target::Nav(Page::Stats) },
    Step { title: "Make it yours", body: "Open Design: fifteen looks, colours, your crosshair and how the 3D room looks.", target: Target::Nav(Page::Design) },
    Step { title: "You're ready", body: "Play level 1 of the Training path to start. You can replay this tour any time from Settings.", target: Target::None },
];

/// Remember where a tutorial target was drawn this frame (the sidebar calls this for its pages).
pub fn mark(ctx: &egui::Context, page: Page, rect: Rect) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new(("tut-nav", page as u32)), rect));
}

fn marked(ctx: &egui::Context, page: Page) -> Option<Rect> {
    ctx.data(|d| d.get_temp::<Rect>(egui::Id::new(("tut-nav", page as u32))))
}

/// Draw the tutorial over everything and move it on.
pub fn show(app: &mut App, ctx: &egui::Context) {
    let Some(i) = app.tutorial else { return };
    let i = i.min(STEPS.len() - 1);
    let step = &STEPS[i];
    let acc = app.acc();
    let now = ctx.input(|inp| inp.time);
    let screen = ctx.screen_rect();
    // Step done by doing it: the page it points at is open.
    if let Target::Nav(pg) = step.target {
        if app.page == pg {
            go(app, i + 1);
            return;
        }
    }
    // The spotlight zooms from the whole window onto its target over 0.45 s.
    let started: f64 = ctx.data(|d| d.get_temp(egui::Id::new(("tut-start", i)))).unwrap_or_else(|| {
        ctx.data_mut(|d| d.insert_temp(egui::Id::new(("tut-start", i)), now));
        now
    });
    let k = (((now - started) / 0.45).clamp(0.0, 1.0)) as f32;
    let e = 1.0 - (1.0 - k).powi(3);
    let hole = match step.target {
        Target::Nav(pg) => marked(ctx, pg).map(|r| r.expand(4.0)),
        Target::None => None,
    };
    let shown_hole = hole.map(|h| Rect::from_min_max(screen.min + (h.min - screen.min) * e, screen.max + (h.max - screen.max) * e));
    let layer = egui::LayerId::new(egui::Order::Foreground, egui::Id::new("tutorial-dim"));
    let p = ctx.layer_painter(layer);
    let dim = Color32::from_black_alpha((255.0 * app.settings.feedback.tutorial_dim.clamp(0.2, 0.9)) as u8);
    match shown_hole {
        Some(h) => {
            // Dim everything but the hole (four rectangles around it).
            for r in [
                Rect::from_min_max(screen.min, pos2(screen.right(), h.top())),
                Rect::from_min_max(pos2(screen.left(), h.bottom()), screen.max),
                Rect::from_min_max(pos2(screen.left(), h.top()), pos2(h.left(), h.bottom())),
                Rect::from_min_max(pos2(h.right(), h.top()), pos2(screen.right(), h.bottom())),
            ] {
                p.rect_filled(r, 0.0, dim);
            }
            // A soft pulse around the spot.
            let pulse = ((now * 2.2).sin() * 0.5 + 0.5) as f32;
            p.rect_stroke(h, 8.0, Stroke::new(2.0, acc));
            p.rect_stroke(h.expand(3.0 + 5.0 * pulse), 10.0, Stroke::new(2.0, see_through(acc, 0.5 * (1.0 - pulse))));
        }
        None => {
            p.rect_filled(screen, 0.0, dim);
        }
    }
    ctx.request_repaint_after(std::time::Duration::from_millis(33));
    // The note: next to the spot (or in the middle), with an arrow to it.
    let w = 360.0;
    let note_pos = match hole {
        Some(h) => {
            let x = if h.right() + w + 40.0 < screen.right() { h.right() + 28.0 } else { (h.left() - w - 28.0).max(screen.left() + 12.0) };
            pos2(x, (h.center().y - 70.0).clamp(screen.top() + 12.0, screen.bottom() - 220.0))
        }
        None => pos2(screen.center().x - w / 2.0, screen.center().y - 110.0),
    };
    let mut next: Option<usize> = None;
    let mut close = false;
    let area = egui::Area::new(egui::Id::new("tutorial-note")).order(egui::Order::Tooltip).fixed_pos(note_pos).show(ctx, |ui| {
        egui::Frame::none().fill(opaque(CARD_HI())).stroke(Stroke::new(1.0, acc.linear_multiply(0.7))).rounding(12.0).inner_margin(16.0).show(ui, |ui| {
            ui.set_width(w);
            ui.horizontal(|ui| {
                // Step dots.
                for d in 0..STEPS.len() {
                    let (r, _) = ui.allocate_exact_size(vec2(8.0, 8.0), egui::Sense::hover());
                    ui.painter().circle_filled(r.center(), if d == i { 4.0 } else { 3.0 }, if d <= i { acc } else { FAINT() });
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button(super::i18n::t("Skip tour")).clicked() {
                        close = true;
                    }
                });
            });
            ui.add_space(6.0);
            ui.label(RichText::new(super::i18n::t(step.title)).font(strong_font(17.0)).color(TEXT()));
            ui.label(RichText::new(super::i18n::t(step.body)).color(DIM()));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if i > 0 && secondary(ui, "Back").clicked() {
                    next = Some(i - 1);
                }
                let last = i + 1 == STEPS.len();
                match step.target {
                    Target::Nav(pg) => {
                        if secondary(ui, "Show me").clicked() {
                            app.page = pg;
                        }
                    }
                    Target::None => {
                        if primary(ui, if last { "Finish" } else if i == 0 { "Let's go" } else { "Next" }, acc).clicked() {
                            if last {
                                close = true;
                            } else {
                                next = Some(i + 1);
                            }
                        }
                    }
                }
            });
        });
    });
    // Arrow from the note to the spot.
    if let Some(h) = hole {
        let from = if note_pos.x > h.right() { pos2(area.response.rect.left(), area.response.rect.top() + 40.0) } else { pos2(area.response.rect.right(), area.response.rect.top() + 40.0) };
        let to = if note_pos.x > h.right() { pos2(h.right() + 6.0, h.center().y) } else { pos2(h.left() - 6.0, h.center().y) };
        let ap = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("tutorial-arrow")));
        ap.line_segment([from, to], Stroke::new(2.0, acc));
        let dir = (to - from).normalized();
        let side = vec2(-dir.y, dir.x);
        ap.add(egui::Shape::convex_polygon(vec![to, to - dir * 10.0 + side * 5.0, to - dir * 10.0 - side * 5.0], acc, Stroke::NONE));
    }
    if ctx.input(|inp| inp.key_pressed(egui::Key::Escape)) {
        close = true;
    }
    if let Some(n) = next {
        go(app, n);
    }
    if close {
        app.tutorial = None;
        app.settings.tutorial_done = true;
        app.save_settings();
    }
}

fn opaque(c: Color32) -> Color32 {
    Color32::from_rgb(c.r(), c.g(), c.b())
}

fn go(app: &mut App, n: usize) {
    if n >= STEPS.len() {
        app.tutorial = None;
        app.settings.tutorial_done = true;
        app.save_settings();
        return;
    }
    app.tutorial = Some(n);
    if app.settings.feedback.tutorial_sounds {
        let fb = aimjuster::core::store::FeedbackPrefs { ui_sounds: true, ..app.settings.feedback.clone() };
        super::feedback::play(&fb, super::feedback::Sfx::Tick);
    }
}

/// Start (or restart) the tutorial from the first step.
pub fn start(app: &mut App) {
    app.tutorial = Some(0);
    app.page = Page::Home;
}
