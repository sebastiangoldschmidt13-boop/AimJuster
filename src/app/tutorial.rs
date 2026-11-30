// SPDX-License-Identifier: MIT
//! The guided tutorial: a small panel that walks through every page, opens it for you, and runs a
//! 10-target practice round with on-screen tips. Shown on first launch; restart it any time from
//! Home or About.

use super::theme::*;
use super::trainer::Kind;
use super::{App, Page};
use aimjuster::core::profile::Profile;
use egui::{Align2, RichText};

pub struct Step {
    pub title: &'static str,
    pub body: &'static str,
    pub page: Page,
    /// Button that does this step's action, if any.
    pub action: Option<(&'static str, Action)>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Practice,
    Calibrate,
}

pub const STEPS: &[Step] = &[
    Step {
        title: "Welcome to AimJuster",
        body: "In about two minutes you'll know every part of the app. AimJuster watches where your flicks land in each direction and builds a profile that cancels your steady overshoot — then it gets out of the way: nothing runs after you close it.",
        page: Page::Home,
        action: None,
    },
    Step {
        title: "1 · Your setup",
        body: "Pick your game and enter your mouse DPI and in-game sensitivity (or your cm per 360° turn). This makes the trainer turn exactly like your game, so the flicks you practise are the flicks you play.",
        page: Page::Settings,
        action: None,
    },
    Step {
        title: "2 · Try the trainer",
        body: "The crosshair stays in the middle and the world turns with your mouse, like a shooter. Hold still, a target appears, flick and click. This practice round has 10 targets and isn't recorded.",
        page: Page::Calibrate,
        action: Some(("Start 10-target practice", Action::Practice)),
    },
    Step {
        title: "3 · Calibrate",
        body: "A real calibration shows about 100 targets in 16 directions and 3 distances. Only your first, ballistic movement of each flick is measured — that's your hand before your eyes correct it. Misfires are ignored automatically.",
        page: Page::Calibrate,
        action: Some(("Start calibration now", Action::Calibrate)),
    },
    Step {
        title: "4 · Read your results",
        body: "The left chart shows where your first flick lands by direction (outside the ring = overshoot). The right chart is your profile. Every number has a 90% range; anything your data can't support stays at 'no change'. You can compare calculation methods at the bottom.",
        page: Page::Results,
        action: None,
    },
    Step {
        title: "5 · Let the Coach help",
        body: "The Coach finds what holds your aim back — distance control, weak directions, consistency, early clicks, fatigue — with your own numbers as evidence. What a profile can fix goes to your profile; the rest gets a personal 40-target drill, and the Coach shows whether it improved.",
        page: Page::Coach,
        action: None,
    },
    Step {
        title: "6 · Verify, blind",
        body: "Run a blind A/B round: half the flicks with the profile, half without, in random order. AimJuster tells you honestly whether the difference is real or just noise.",
        page: Page::Verify,
        action: None,
    },
    Step {
        title: "7 · Apply it everywhere",
        body: "Raw Accel's signed driver runs your full profile in every game with no app open (AimJuster writes and activates it, with a backup). Or set the X/Y DPI it gives you in your mouse software, or use a game's own vertical setting.",
        page: Page::Apply,
        action: None,
    },
    Step {
        title: "8 · Presets and your data",
        body: "Every calibration is saved as a preset you can tune by hand, test drive, export or share as a code. Settings, presets and every session stay on this PC in your data folder; make a full backup from Settings.",
        page: Page::Presets,
        action: None,
    },
    Step {
        title: "You're ready",
        body: "Warm up for a minute, then run a Standard calibration. Recalibrate every few weeks — your aim changes as you play.",
        page: Page::Calibrate,
        action: None,
    },
];

/// Draw the tutorial panel and handle its buttons.
pub fn show(app: &mut App, ctx: &egui::Context) {
    let Some(i) = app.tutorial else { return };
    let i = i.min(STEPS.len() - 1);
    let step = &STEPS[i];
    let acc = app.acc();
    let mut next = None;
    let mut close = false;
    let mut action = None;
    egui::Window::new("tutorial")
        .title_bar(false)
        .resizable(false)
        .collapsible(false)
        .anchor(Align2::RIGHT_BOTTOM, egui::vec2(-24.0, -24.0))
        .fixed_size(egui::vec2(400.0, 0.0))
        .frame(egui::Frame::window(&ctx.style()).fill(CARD_HI()).stroke(egui::Stroke::new(1.0, acc.linear_multiply(0.6))).inner_margin(egui::Margin::same(18.0)))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                pill(ui, &format!("Tutorial {}/{}", i + 1, STEPS.len()), acc);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("Skip").clicked() {
                        close = true;
                    }
                });
            });
            ui.add_space(4.0);
            ui.label(RichText::new(step.title).font(strong_font(17.0)).color(TEXT()));
            ui.label(RichText::new(step.body).color(DIM()));
            ui.add_space(8.0);
            if let Some((label, a)) = step.action {
                if primary(ui, label, acc).clicked() {
                    action = Some(a);
                }
                ui.add_space(4.0);
            }
            ui.horizontal(|ui| {
                if i > 0 && secondary(ui, "Back").clicked() {
                    next = Some(i - 1);
                }
                let last = i + 1 == STEPS.len();
                if secondary(ui, if last { "Finish" } else { "Next" }).clicked() {
                    if last {
                        close = true;
                    } else {
                        next = Some(i + 1);
                    }
                }
            });
        });
    if let Some(n) = next {
        app.tutorial = Some(n);
        app.page = STEPS[n].page;
    }
    match action {
        Some(Action::Practice) => {
            app.start_trainer(Kind::Practice, Profile::IDENTITY);
            if let Some(t) = &mut app.trainer {
                t.limit = Some(10);
                t.tip = Some("Tutorial practice — not recorded".into());
            }
            app.tutorial = Some(i + 1);
        }
        Some(Action::Calibrate) => {
            app.tutorial = None;
            app.settings.tutorial_done = true;
            app.save_settings();
            app.start_trainer(Kind::Calibration, Profile::IDENTITY);
        }
        None => {}
    }
    if close {
        app.tutorial = None;
        app.settings.tutorial_done = true;
        app.save_settings();
    }
}

/// Start (or restart) the tutorial from the first step.
pub fn start(app: &mut App) {
    app.tutorial = Some(0);
    app.page = STEPS[0].page;
}
