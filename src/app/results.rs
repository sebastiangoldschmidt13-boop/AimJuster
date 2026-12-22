// SPDX-License-Identifier: MIT
//! The results screen after a round: the score counts up, the stars pop in, the numbers glide in
//! as tiles (hits, accuracy, time, first clicks, overshoot / undershoot or time on target), your
//! rank (on rank rounds) and a leaderboard of your best runs with this one marked. Play again (R),
//! next level (N) or back (Esc). The Friends tab shows you and your real friends' league points
//! this week (never made-up players).

use super::onboard;
use super::theme::*;
use super::App;
use aimjuster::core::training::{self as tr, Mode, Scenario};
use egui::{pos2, vec2, Color32, RichText, Sense, Stroke};

#[derive(Default, Clone, Copy, PartialEq)]
pub enum Board {
    #[default]
    Mine,
    Online,
}

#[derive(Default)]
pub struct ResultsUi {
    pub open: bool,
    pub since: f64,
    pub board: Board,
}

/// The level after this one (in its skill, or the next path level), if any.
pub fn next_level(s: &Scenario) -> Option<Scenario> {
    for sk in tr::skills() {
        if let Some(i) = sk.levels.iter().position(|l| l.id == s.id) {
            return sk.levels.get(i + 1).cloned();
        }
    }
    let path = tr::path_levels();
    let i = path.iter().position(|l| l.id == s.id)?;
    path.get(i + 1).cloned()
}

fn days_ago(day: i64, today: i64) -> String {
    match today - day {
        d if d <= 0 => super::i18n::s("today"),
        1 => super::i18n::s("yesterday"),
        d => format!("{d} {}", super::i18n::t("days ago")),
    }
}

/// Every first click of the round around one target, all flicks turned to go to the right.
fn miss_map(ui: &mut egui::Ui, offsets: &[(f32, f32)], radius: f64, acc: Color32) {
    use super::i18n;
    let m = aimjuster::core::insights::misses(offsets, radius);
    card(ui, "Miss map", |ui| {
        ui.horizontal(|ui| {
            let h = 190.0;
            let (rect, _) = ui.allocate_exact_size(vec2((ui.available_width() * 0.55).min(480.0), h), Sense::hover());
            let p = ui.painter_at(rect);
            p.rect_filled(rect, 10.0, WELL());
            let c = rect.center();
            // The target is a third of the height; clicks further out than the edge sit on the edge.
            let px = h / 6.0 / radius.max(0.05) as f32;
            p.line_segment([pos2(rect.left() + 12.0, c.y), pos2(rect.right() - 12.0, c.y)], Stroke::new(1.0, see_through(LINE(), 0.7)));
            p.circle_filled(c, radius as f32 * px, see_through(acc, 0.22));
            p.circle_stroke(c, radius as f32 * px, Stroke::new(2.0, acc));
            for (along, across) in offsets {
                let hit = along.hypot(*across) <= radius as f32;
                let q = c + vec2((along * px).clamp(8.0 - rect.width() / 2.0, rect.width() / 2.0 - 8.0), (-across * px).clamp(8.0 - h / 2.0, h / 2.0 - 8.0));
                if hit {
                    p.circle_filled(q, 3.5, TEXT());
                } else {
                    // A cross, so a miss also reads without colour.
                    for d in [vec2(4.0, 4.0), vec2(4.0, -4.0)] {
                        p.line_segment([q - d, q + d], Stroke::new(2.0, WARN));
                    }
                }
            }
            p.text(pos2(rect.left() + 12.0, rect.top() + 10.0), egui::Align2::LEFT_TOP, i18n::s("short of it"), egui::FontId::proportional(11.0), FAINT());
            p.text(pos2(rect.right() - 12.0, rect.top() + 10.0), egui::Align2::RIGHT_TOP, i18n::s("past the target"), egui::FontId::proportional(11.0), FAINT());
            ui.add_space(16.0);
            ui.vertical(|ui| {
                ui.label(RichText::new(format!("{} / {} {}", m.hit, offsets.len(), i18n::t("first clicks hit"))).font(strong_font(18.0)));
                for (n, label) in [(m.past, "past the target"), (m.short, "short of it"), (m.side, "to the side")] {
                    ui.label(RichText::new(format!("{n} {}", i18n::t(label))).size(13.5).color(if n > 0 { TEXT() } else { FAINT() }));
                }
                ui.add_space(4.0);
                ui.label(RichText::new(i18n::s("Every first click, with all flicks turned to go to the right.")).size(12.0).color(DIM()));
            });
        });
    });
}

impl App {
    pub fn open_results(&mut self) {
        self.results.open = true;
        self.results.since = self.time;
        self.results.board = Board::Mine;
    }

    /// The results screen, full window over the page. Returns true while it shows.
    pub fn results_screen(&mut self, ctx: &egui::Context) -> bool {
        if !self.results.open {
            return false;
        }
        let Some(last) = self.training.last.as_ref().map(|l| (l.scenario.clone(), l.score, l.stars, l.best, l.result.clone(), l.reward.clone(), l.seed, l.vs.clone(), l.tally.clone())) else {
            self.results.open = false;
            return false;
        };
        let (s, score, stars, best, rr, reward, seed, vs, tally) = last;
        let my_name = self.account.session.as_ref().map(|x| x.username.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| if self.settings.profile.name.is_empty() { "Player".into() } else { self.settings.profile.name.clone() });
        // Ranked matches and daily rounds can't become challenges (no rank points from codes).
        let challengeable = !s.id.starts_with("ranked-") && !s.id.starts_with("daily-") && aimjuster::core::training::Progress::find(&s.id).is_some();
        let acc = self.acc();
        let now = ctx.input(|i| i.time);
        let still = self.settings.calm() || self.tour.is_some();
        let t = if still { 10.0 } else { now - self.results.since };
        if t < 4.0 {
            ctx.request_repaint();
        }
        let prog = self.progress().clone();
        let runs: Vec<(usize, &tr::Record)> = prog.history.iter().enumerate().filter(|(_, h)| h.scenario == s.id).collect();
        let this_idx = runs.last().map(|r| r.0);
        let mut top: Vec<(usize, &tr::Record)> = runs.clone();
        top.sort_by(|a, b| b.1.score.partial_cmp(&a.1.score).unwrap_or(std::cmp::Ordering::Equal));
        let place = top.iter().position(|r| Some(r.0) == this_idx).map(|i| i + 1).unwrap_or(1);
        let rec = this_idx.and_then(|i| prog.history.get(i)).cloned().unwrap_or_default();
        let today = tr::day_of(&aimjuster::core::store::now_stamp());
        let rank_round = s.id.starts_with("ranked-");
        // In a warm-up the next round is the warm-up's.
        let warm = self.training.warmup.clone();
        let next = if let Some((left, _)) = &warm { left.get(1).cloned() } else if rank_round { None } else { next_level(&s) };
        // Scores well below the start of this session: suggest a break (at most every 20 minutes).
        let since = self.results.since;
        let tired = match self.training.break_checked {
            Some((at, d)) if at == since => d,
            _ => {
                let quiet = self.training.break_told.map(|t| since - t < 1200.0).unwrap_or(false);
                let d = if quiet { None } else { aimjuster::core::session::tired(&prog.history, self.training.session_rounds) };
                if d.is_some() {
                    self.training.break_told = Some(since);
                }
                self.training.break_checked = Some((since, d));
                d
            }
        };
        let mut action: Option<u8> = None; // 1 again, 2 next, 3 back, 4 the same exercise on new targets
        if !ctx.wants_keyboard_input() {
            ctx.input(|i| {
                if i.key_pressed(egui::Key::R) || i.key_pressed(egui::Key::Enter) {
                    action = Some(1);
                } else if i.key_pressed(egui::Key::N) && next.is_some() {
                    action = Some(2);
                } else if i.key_pressed(egui::Key::Escape) {
                    action = Some(3);
                }
            });
        }
        onboard::ambient(ctx, if stars >= 3 { GOOD } else { acc }, now, true);
        egui::CentralPanel::default().frame(egui::Frame::none()).show(ctx, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                let w = ui.available_width().min(1100.0);
                ui.add_space(20.0);
                ui.horizontal(|ui| {
                    ui.add_space(((ui.available_width() - w) / 2.0).max(0.0));
                    ui.vertical(|ui| {
                        ui.set_width(w);
                        // Header: what was played.
                        let mode = match s.mode {
                            Mode::Flick if s.scope => "QUICKSCOPE",
                            Mode::Flick if s.zone => "ZONE",
                            Mode::Flick if s.movement && s.target_move > 0.0 => "BOTH MOVING",
                            Mode::Flick if s.movement => "MOVEMENT",
                            Mode::Flick if s.target_move > 0.0 => "MOVING TARGETS",
                            Mode::Flick => "FLICK",
                            Mode::Tracking if s.hp_seconds > 0.0 => "HEALTH TARGETS",
                            Mode::Tracking if s.hold_fire => "LASER",
                            Mode::Tracking => "TRACKING",
                        };
                        ui.horizontal(|ui| {
                            pill(ui, mode, acc);
                            if rank_round {
                                pill(ui, "RANKED", Color32::from_rgb(240, 180, 70));
                            }
                            ui.label(RichText::new(super::i18n::s("Results")).size(13.0).color(FAINT()));
                        });
                        ui.label(RichText::new(super::i18n::t(&s.name)).font(strong_font(28.0)));
                        ui.add_space(10.0);
                        // Hero: score counting up, stars popping in, new best.
                        egui::Frame::none().fill(card_fill()).stroke(Stroke::new(1.0, LINE())).rounding(16.0).inner_margin(22.0).show(ui, |ui| {
                            ui.set_width(w - 44.0);
                            ui.horizontal(|ui| {
                                let k = onboard::ease((t / 0.9) as f32);
                                ui.vertical(|ui| {
                                    ui.label(RichText::new(super::i18n::s("POINTS")).size(11.5).strong().color(FAINT()));
                                    ui.label(RichText::new(format!("{:.0}", score * k as f64)).font(strong_font(64.0)).color(acc));
                                    ui.label(RichText::new(super::i18n::t("100 = par for this size and distance")).size(12.0).color(DIM()));
                                });
                                ui.add_space(30.0);
                                let (r, _) = ui.allocate_exact_size(vec2(220.0, 90.0), Sense::hover());
                                for i in 0..3u8 {
                                    let c = pos2(r.left() + 36.0 + i as f32 * 74.0, r.center().y);
                                    let pop = onboard::ease(((t - 0.6 - i as f64 * 0.18) / 0.3) as f32);
                                    let earned = i < stars;
                                    let size = if earned { 26.0 * (0.6 + 0.4 * pop) * (1.0 + 0.25 * (1.0 - pop) * (pop * 3.0).sin()) } else { 22.0 };
                                    super::training_page::star_shape(ui.painter(), c, size, if earned && pop > 0.0 { Color32::from_rgb(255, 205, 80) } else { see_through(TEXT(), 0.15) });
                                }
                                ui.vertical(|ui| {
                                    if best {
                                        let b = onboard::ease(((t - 1.1) / 0.3) as f32);
                                        onboard::rise(ui, b, |ui| pill(ui, "NEW BEST", GOOD));
                                    }
                                    ui.label(RichText::new(format!("#{place} {} {}", super::i18n::t("of your"), runs.len())).size(14.0).color(TEXT()));
                                    ui.label(RichText::new(super::i18n::t("runs on this exercise")).size(12.0).color(DIM()));
                                });
                            });
                        });
                        ui.add_space(12.0);
                        // Stat tiles, gliding in one after another.
                        let mut tiles: Vec<(&str, String, String)> = vec![];
                        if s.mode == Mode::Flick {
                            let acc_pct = if rr.clicks > 0 { rr.hits as f64 / rr.clicks as f64 * 100.0 } else { 0.0 };
                            tiles.push(("Hits", format!("{}/{}", rr.hits, s.targets), super::i18n::s("targets")));
                            tiles.push(("Accuracy", format!("{acc_pct:.0}%"), format!("{} {}", rr.clicks, super::i18n::t("clicks"))));
                            tiles.push(("Time to hit", format!("{:.0} ms", rr.time * 1000.0), super::i18n::s("per target")));
                            tiles.push(("First-click hits", format!("{:.0}%", rr.first_hit * 100.0), super::i18n::s("hit with the first click")));
                            tiles.push(("Overshoot", format!("{:.0}%", rec.overshoot * 100.0), super::i18n::s("first clicks past the target")));
                            tiles.push(("Undershoot", format!("{:.0}%", rec.undershoot * 100.0), super::i18n::s("first clicks short of it")));
                        } else {
                            tiles.push(("On target", format!("{:.0}%", rr.on_target * 100.0), format!("{} {:.0}%", super::i18n::t("par"), s.par_on_target() * 100.0)));
                            tiles.push(("Round", format!("{:.0} s", s.duration), super::i18n::s("length")));
                            tiles.push(("Target speed", format!("{:.0}°/s", s.speed_deg), super::i18n::s("how fast it moved")));
                            if s.hold_fire {
                                tiles.push(("Trigger", super::i18n::s("held"), super::i18n::s("only beam time on target counts")));
                            }
                        }
                        let cols = 3;
                        for (row, chunk) in tiles.chunks(cols).enumerate() {
                            ui.columns(cols, |c| {
                                for (i, (cap, val, sub)) in chunk.iter().enumerate() {
                                    let e = onboard::entrance(now, self.results.since, 0.25 + (row * cols + i) as f64 * 0.07, still);
                                    onboard::rise(&mut c[i], e, |ui| stat_fill(ui, cap, val, sub, acc));
                                }
                            });
                            ui.add_space(8.0);
                        }
                        ui.add_space(6.0);
                        if s.mode == Mode::Flick && rr.offsets.len() >= 3 {
                            miss_map(ui, &rr.offsets, s.radius_deg, acc);
                            ui.add_space(10.0);
                        }
                        if let Some(d) = tired {
                            card(ui, "Time for a break", |ui| {
                                ui.label(RichText::new(format!("{} {d}% {}", super::i18n::t("Your last five rounds are"), super::i18n::t("below how you started this session. A few minutes away from the screen helps more than another round."))).color(DIM()));
                            });
                            ui.add_space(10.0);
                        }
                        if let Some((_, all)) = warm.as_ref().filter(|w| w.0.len() <= 1) {
                            card(ui, "Warm-up done", |ui| {
                                ui.label(RichText::new(format!("{all} / {all}. {}", super::i18n::t("You're warm: go and play."))).color(GOOD));
                            });
                            ui.add_space(10.0);
                        }
                        // A friend's challenge: who won. Or make a code for this round.
                        if vs.is_some() || challengeable {
                            card(ui, "Challenge a friend", |ui| {
                                if let Some(ch) = &vs {
                                    let won = score >= ch.score;
                                    let k = onboard::ease(((t - 0.8) / 0.5) as f32);
                                    ui.horizontal(|ui| {
                                        ui.label(RichText::new(format!("{} {:.0}", super::i18n::t("You"), score)).font(strong_font(26.0)).color(if won { GOOD } else { TEXT() }));
                                        ui.label(RichText::new("vs").size(16.0).color(FAINT()));
                                        ui.label(RichText::new(format!("{} {:.0}", ch.name, ch.score)).font(strong_font(26.0)).color(if won { TEXT() } else { BAD }));
                                        onboard::rise(ui, k, |ui| pill(ui, if won { "YOU WIN" } else { "THEY WIN" }, if won { GOOD } else { BAD }));
                                    });
                                    if let Some((name, (theirs, mine))) = tally.as_ref().filter(|t| t.1 .0 + t.1 .1 > 0) {
                                        ui.label(RichText::new(format!("{}: {name} {theirs} : {mine} {}", super::i18n::t("Rematches"), super::i18n::t("You"))).font(strong_font(15.0)));
                                    }
                                    ui.label(RichText::new(if won { format!("{} {:.0} {}", super::i18n::t("You beat their score by"), score - ch.score, super::i18n::t("points. Send them a code back:")) } else { format!("{:.0} {}", ch.score - score, super::i18n::t("points short. Try again (R) or send your own challenge:")) }).size(12.5).color(DIM()));
                                } else if let Some((name, (theirs, mine))) = tally.as_ref().filter(|t| t.1 .0 + t.1 .1 > 0) {
                                    ui.label(RichText::new(format!("{} {name} ({theirs} : {mine}). {}", super::i18n::t("Rematch with"), super::i18n::t("Copy the link and send them this round."))).size(12.5).color(DIM()));
                                } else {
                                    ui.label(RichText::new(if s.plain_flick() { super::i18n::t("Send the link to a friend: they play exactly this round in their browser, no install needed, or paste it here in AimJuster.") } else { super::i18n::t("Send the link to a friend: it opens exactly this round in their AimJuster.") }).size(12.5).color(DIM()));
                                }
                                if challengeable {
                                    let mine = aimjuster::core::challenge::Challenge { scenario: s.id.clone(), seed: seed as u32, score, name: my_name.clone() };
                                    let code = aimjuster::core::challenge::encode(&mine);
                                    let channel = self.settings.profile.links.iter().find_map(|l| aimjuster::core::challenge::channel_of(&l.url));
                                    let more = aimjuster::core::challenge::extras(tally.as_ref().map(|t| t.1), channel.as_deref().filter(|_| self.settings.link_channel));
                                    ui.horizontal(|ui| {
                                        if primary(ui, "Copy challenge link", acc).clicked() {
                                            let ghost = self.training.run_ghost.as_ref().filter(|g| s.mode == aimjuster::core::training::Mode::Flick && g.targets.len() == s.targets);
                                            let dare = if ghost.is_some() { super::i18n::t("on AimJuster. Race my ghost:") } else { super::i18n::t("on AimJuster. Can you beat it?") };
                                            ui.ctx().copy_text(format!("{} {:.0} {} {}", super::i18n::t("I hit"), score, dare, aimjuster::core::challenge::link(&mine, ghost) + &more));
                                            self.toast(super::i18n::s("Link copied: paste it in Discord or a chat."), GOOD);
                                        }
                                        // The browser page replays the ghost and records it as a vertical MP4.
                                        let run = self.training.run_ghost.as_ref().filter(|g| s.plain_flick() && g.targets.len() == s.targets);
                                        if let Some(g) = run {
                                            if secondary(ui, "Make a video").on_hover_text(super::i18n::t("Your best streak as a 10-second vertical clip for TikTok, Shorts or Reels. Opens in your browser.")).clicked() {
                                                ui.ctx().open_url(egui::OpenUrl::new_tab(format!("{}&clip=1", aimjuster::core::challenge::link(&mine, Some(g)))));
                                            }
                                        }
                                        ui.label(RichText::new(&code).monospace().size(15.0).color(acc));
                                        if secondary(ui, "Copy code").clicked() {
                                            ui.ctx().copy_text(code.clone());
                                            self.toast(super::i18n::s("Code copied: paste it in Discord or a chat."), GOOD);
                                        }
                                    });
                                    if vs.is_some() && secondary(ui, "Rematch on new targets").clicked() {
                                        action = Some(4);
                                    }
                                    if let Some(c) = &channel {
                                        if ui.checkbox(&mut self.settings.link_channel, format!("{} ({})", super::i18n::t("Show my channel on the challenge page"), c.split_once(':').map(|x| x.1).unwrap_or(c))).changed() {
                                            self.save_settings();
                                        }
                                    }
                                }
                            });
                            // The screenshot tour looks at this card too.
                            if self.tour.is_some() && self.scroll_to_bottom {
                                ui.scroll_to_cursor(Some(egui::Align::BOTTOM));
                            }
                            ui.add_space(10.0);
                        }
                        // Rewards: XP, level, ranked, streak, quests, badges.
                        if let Some(rw) = &reward {
                            let g = &prog.growth;
                            match &rw.rank {
                                Some(ch) => ui.columns(2, |c| {
                                    super::growth_ui::reward_panel(&mut c[0], rw, g, t, acc);
                                    super::growth_ui::rank_change_card(&mut c[1], ch, g, t);
                                }),
                                None => super::growth_ui::reward_panel(ui, rw, g, t, acc),
                            }
                            ui.add_space(10.0);
                        }
                        ui.columns(2, |c| {
                            // Rank.
                            card(&mut c[0], "Your rank here", |ui| {
                                {
                                    ui.label(RichText::new(format!("#{place}")).font(strong_font(26.0)).color(acc));
                                    ui.label(RichText::new(format!("{} {}", super::i18n::t("of your runs on this exercise:"), runs.len())).size(12.5).color(DIM()));
                                    if let Some(b) = top.first() {
                                        ui.label(RichText::new(format!("{} {:.0}", super::i18n::t("Best:"), b.1.score)).size(12.5).color(DIM()));
                                    }
                                }
                            });
                            // Leaderboard.
                            card(&mut c[1], "Leaderboard", |ui| {
                                ui.horizontal(|ui| {
                                    if ui.selectable_label(self.results.board == Board::Mine, super::i18n::s("My best runs")).clicked() {
                                        self.results.board = Board::Mine;
                                    }
                                    if ui.selectable_label(self.results.board == Board::Online, super::i18n::s("Friends")).clicked() {
                                        self.results.board = Board::Online;
                                    }
                                });
                                ui.add_space(4.0);
                                match self.results.board {
                                    Board::Mine => {
                                        egui::Grid::new("lb").num_columns(4).spacing([16.0, 4.0]).striped(true).show(ui, |ui| {
                                            for (i, (idx, r)) in top.iter().take(10).enumerate() {
                                                let me = Some(*idx) == this_idx;
                                                let col = if me { acc } else { TEXT() };
                                                ui.label(RichText::new(format!("{}", i + 1)).color(if i < 3 { Color32::from_rgb(240, 180, 70) } else { FAINT() }).strong());
                                                ui.label(RichText::new(format!("{:.0}", r.score)).color(col).strong());
                                                ui.label(RichText::new("★".repeat(r.stars as usize)).color(Color32::from_rgb(255, 205, 80)));
                                                ui.label(RichText::new(if me { super::i18n::s("this run") } else { days_ago(r.day, today) }).size(12.0).color(if me { acc } else { DIM() }));
                                                ui.end_row();
                                            }
                                        });
                                    }
                                    Board::Online => {
                                        // You and your friends: league points this week (real players only).
                                        let signed = self.account.session.is_some();
                                        if !signed {
                                            ui.label(RichText::new(super::i18n::t("Sign in and add friends to compare your points this week.")).color(DIM()));
                                            if secondary(ui, "Sign in").clicked() {
                                                self.open_account_screen(false);
                                            }
                                        } else if !self.league_online.loaded {
                                            ui.label(RichText::new(super::i18n::t("Loading…")).color(DIM()));
                                        } else {
                                            let rows = self.league_online.rows.clone();
                                            egui::Grid::new("lb-friends").num_columns(3).spacing([16.0, 4.0]).striped(true).show(ui, |ui| {
                                                for (i, r) in rows.iter().take(10).enumerate() {
                                                    let col = if r.me { acc } else { TEXT() };
                                                    ui.label(RichText::new(format!("{}", i + 1)).color(if i < 3 && r.points > 0 { Color32::from_rgb(240, 180, 70) } else { FAINT() }).strong());
                                                    ui.label(RichText::new(&r.username).color(col).strong());
                                                    ui.label(RichText::new(format!("{} {}", r.points, super::i18n::t("pts"))).color(col));
                                                    ui.end_row();
                                                }
                                            });
                                            if rows.iter().all(|r| r.me) {
                                                ui.label(RichText::new(super::i18n::t("Add friends to see them here.")).size(12.0).color(DIM()));
                                            }
                                        }
                                    }
                                }
                            });
                        });
                        ui.add_space(14.0);
                        ui.horizontal(|ui| {
                            if let Some((left, all)) = warm.as_ref().filter(|w| w.0.len() > 1) {
                                if primary(ui, &format!("{} ({} / {all})  (N)", super::i18n::t("Next warm-up round"), all - left.len() + 2), acc).clicked() {
                                    action = Some(2);
                                }
                                if secondary(ui, "Play again  (R)").clicked() {
                                    action = Some(1);
                                }
                            } else {
                                if primary(ui, if rank_round { "Next ranked match  (R)" } else { "Play again  (R)" }, acc).clicked() {
                                    action = Some(1);
                                }
                                if next.is_some() && secondary(ui, "Next level  (N)").clicked() {
                                    action = Some(2);
                                }
                            }
                            if secondary(ui, "Back  (Esc)").clicked() {
                                action = Some(3);
                            }
                            if secondary(ui, "My Aim DNA card").clicked() {
                                self.results.open = false;
                                self.open_aim_dna();
                            }
                        });
                        ui.add_space(20.0);
                    });
                });
            });
        });
        match action {
            Some(1) => {
                self.results.open = false;
                if rank_round {
                    // A new ranked match (fresh targets), not a replay of this one.
                    let n = self.progress().growth.ranked.matches;
                    self.start_scenario(aimjuster::core::progression::ranked_match(n));
                } else {
                    self.start_scenario(s);
                }
            }
            Some(2) => {
                self.results.open = false;
                if let Some((left, _)) = &mut self.training.warmup {
                    if !left.is_empty() {
                        left.remove(0);
                    }
                }
                if let Some(n) = next {
                    self.start_scenario(n);
                }
            }
            Some(4) => {
                self.results.open = false;
                self.start_scenario(Scenario { seed: None, ..s });
            }
            Some(3) => {
                self.training.warmup = None;
                self.results.open = false;
                self.training.detail = Some(s);
            }
            _ => {}
        }
        true
    }
}
