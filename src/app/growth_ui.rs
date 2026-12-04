// SPDX-License-Identifier: MIT
//! How progression looks: the rank emblem for every tier and division, the rewards panel on the
//! results screen (XP counting up, the level bar filling, rank points moving, promotions, streak,
//! quests and badges, each revealed in turn), the Ranked page, and the level / streak / quests
//! card beside the training path. The numbers come from `core::progression`.

use super::onboard;
use super::theme::*;
use super::App;
use aimjuster::core::progression::{self as pg, Growth, RankChange, Reward, StreakEvent};
use egui::{pos2, vec2, Color32, Pos2, RichText, Sense, Shape, Stroke};

/// Each tier's colour (dull iron up to the sunset of Grandmaster).
pub fn tier_color(tier: usize) -> Color32 {
    match tier {
        0 => Color32::from_rgb(150, 150, 162),
        1 => Color32::from_rgb(110, 205, 125),
        2 => Color32::from_rgb(64, 205, 200),
        3 => Color32::from_rgb(92, 152, 255),
        4 => Color32::from_rgb(165, 125, 255),
        5 => Color32::from_rgb(232, 96, 205),
        6 => Color32::from_rgb(255, 118, 84),
        7 => Color32::from_rgb(255, 192, 72),
        _ => Color32::from_rgb(255, 61, 127),
    }
}

pub const FLAME: Color32 = Color32::from_rgb(255, 140, 60);
const GOLD: Color32 = Color32::from_rgb(255, 205, 80);

fn hex(c: Pos2, r: f32) -> Vec<Pos2> {
    (0..6).map(|i| {
        let a = std::f32::consts::FRAC_PI_3 * i as f32 - std::f32::consts::FRAC_PI_2;
        c + vec2(a.cos(), a.sin()) * r
    }).collect()
}

fn mul(c: Color32, k: f32) -> Color32 {
    Color32::from_rgb((c.r() as f32 * k).min(255.0) as u8, (c.g() as f32 * k).min(255.0) as u8, (c.b() as f32 * k).min(255.0) as u8)
}

/// The rank emblem: a hexagon in the tier's colour with a crosshair, wings from Marksman up, a
/// crown from Elite up and a star for Grandmaster, five division pips below, and a soft glow
/// that breathes. `step` None = not placed yet (a grey emblem with a question mark).
pub fn emblem(p: &egui::Painter, c: Pos2, r: f32, step: Option<usize>, t: f64) {
    let (col, tier, div) = match step {
        Some(s) => (tier_color(pg::tier_of(s)), pg::tier_of(s), s % pg::DIVISIONS),
        None => (Color32::from_rgb(110, 110, 120), 0, 0),
    };
    let breathe = 0.5 + 0.5 * (t as f32 * 1.6).sin();
    soft_blob(p, c, r * 1.9, col, 0.10 + 0.08 * breathe);
    // Wings (Marksman and up), behind the hexagon.
    if step.is_some() && tier >= 3 {
        for sx in [-1.0f32, 1.0] {
            let n = if tier >= 6 { 3 } else { 2 };
            for i in 0..n {
                let y = -0.25 * r + i as f32 * 0.28 * r;
                let w = r * (0.95 - i as f32 * 0.18);
                let tri = vec![c + vec2(sx * 0.62 * r, y - 0.12 * r), c + vec2(sx * (0.62 * r + w), y - 0.02 * r), c + vec2(sx * 0.62 * r, y + 0.16 * r)];
                p.add(Shape::convex_polygon(tri, mul(col, 0.75 - i as f32 * 0.12), Stroke::NONE));
            }
        }
    }
    // Crown (Elite and up).
    if step.is_some() && tier >= 6 {
        let base = c.y - r * 0.92;
        for (i, dx) in [-0.42f32, 0.0, 0.42].iter().enumerate() {
            let h = if i == 1 { 0.5 } else { 0.34 };
            let tri = vec![pos2(c.x + dx * r - 0.16 * r, base), pos2(c.x + dx * r, base - h * r), pos2(c.x + dx * r + 0.16 * r, base)];
            p.add(Shape::convex_polygon(tri, GOLD, Stroke::NONE));
        }
    }
    p.add(Shape::convex_polygon(hex(c, r), mul(col, 0.45), Stroke::new(r * 0.07, col)));
    p.add(Shape::convex_polygon(hex(c, r * 0.78), mul(col, 0.7), Stroke::NONE));
    // A shine sweeping across now and then.
    let sweep = ((t as f32 * 0.35).fract() * 2.6 - 0.8) * r;
    if sweep.abs() < r * 0.7 {
        let a = 0.22 * (1.0 - (sweep.abs() / (r * 0.7)));
        p.line_segment([c + vec2(sweep - 0.25 * r, 0.55 * r), c + vec2(sweep + 0.25 * r, -0.55 * r)], Stroke::new(r * 0.16, see_through(Color32::WHITE, a)));
    }
    match step {
        None => {
            p.text(c, egui::Align2::CENTER_CENTER, "?", strong_font(r * 0.9), Color32::WHITE);
        }
        Some(_) => {
            let w = Color32::WHITE;
            p.circle_stroke(c, r * 0.36, Stroke::new(r * 0.08, w));
            for d in [vec2(1.0, 0.0), vec2(-1.0, 0.0), vec2(0.0, 1.0), vec2(0.0, -1.0)] {
                p.line_segment([c + d * r * 0.2, c + d * r * 0.52], Stroke::new(r * 0.08, w));
            }
            if tier >= 8 {
                super::training_page::star_shape(p, c, r * 0.2, GOLD);
            } else {
                p.circle_filled(c, r * 0.07, w);
            }
        }
    }
    // Division pips.
    let pip_y = c.y + r * 1.22;
    for i in 0..pg::DIVISIONS {
        let x = c.x + (i as f32 - 2.0) * r * 0.3;
        let on = step.is_some() && i <= div;
        let d = r * 0.09;
        let diamond = vec![pos2(x, pip_y - d * 1.4), pos2(x + d, pip_y), pos2(x, pip_y + d * 1.4), pos2(x - d, pip_y)];
        p.add(Shape::convex_polygon(diamond, if on { col } else { see_through(TEXT(), 0.15) }, Stroke::NONE));
    }
}

/// A rounded bar filled to `k` (0..1) in `col`.
fn bar(ui: &mut egui::Ui, k: f32, col: Color32, height: f32) -> egui::Rect {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    ui.painter().rect_filled(r, height / 2.0, see_through(TEXT(), 0.1));
    let mut f = r;
    f.set_width((r.width() * k.clamp(0.0, 1.0)).max(if k > 0.0 { height } else { 0.0 }));
    ui.painter().rect_filled(f, height / 2.0, col);
    r
}

/// A level badge: the number in a ring that fills with this level's progress.
fn level_badge(p: &egui::Painter, c: Pos2, r: f32, level: u32, frac: f32, acc: Color32) {
    p.circle_filled(c, r, see_through(acc, 0.14));
    p.circle_stroke(c, r, Stroke::new(r * 0.12, see_through(TEXT(), 0.12)));
    let n = 40;
    let pts: Vec<Pos2> = (0..=((n as f32 * frac.clamp(0.0, 1.0)) as usize)).map(|i| {
        let a = -std::f32::consts::FRAC_PI_2 + i as f32 / n as f32 * std::f32::consts::TAU;
        c + vec2(a.cos(), a.sin()) * r
    }).collect();
    if pts.len() > 1 {
        p.add(Shape::line(pts, Stroke::new(r * 0.12, acc)));
    }
    p.text(c - vec2(0.0, r * 0.18), egui::Align2::CENTER_CENTER, format!("{level}"), strong_font(r * 0.75), TEXT());
    p.text(c + vec2(0.0, r * 0.42), egui::Align2::CENTER_CENTER, "LEVEL", egui::FontId::proportional(r * 0.26), DIM());
}

fn streak_text(ev: StreakEvent, days: u32) -> String {
    match ev {
        StreakEvent::Started => "Streak started: come back tomorrow to keep it".into(),
        StreakEvent::Grew => format!("{days} day streak, keep it going"),
        StreakEvent::Saved(n) => format!("{days} day streak, saved by {n} freeze{}", if n == 1 { "" } else { "s" }),
        StreakEvent::Reset => "New streak started".into(),
        StreakEvent::Same => format!("{days} day streak"),
    }
}

/// The rewards on the results screen. `t` = seconds since the screen opened; everything is
/// revealed in turn (XP from 1.0 s, the rank at 1.6 s, level-up and unlocks after).
pub fn reward_panel(ui: &mut egui::Ui, r: &Reward, g: &Growth, t: f64, acc: Color32) {
    let reveal = |start: f64| onboard::ease(((t - start) / 0.45) as f32);
    card(ui, "Rewards", |ui| {
        let total_after = g.xp;
        let total_before = total_after.saturating_sub(r.xp as u64);
        let k = onboard::ease(((t - 1.0) / 1.1) as f32);
        let shown_total = total_before + ((r.xp as f32) * k) as u64;
        let (lvl, into, need) = pg::level_of(shown_total);
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(84.0, 84.0), Sense::hover());
            level_badge(ui.painter(), rect.center(), 36.0, lvl, into as f32 / need as f32, acc);
            ui.vertical(|ui| {
                ui.label(RichText::new(format!("+{} XP", (r.xp as f32 * k).round() as u32)).font(strong_font(30.0)).color(acc));
                ui.label(RichText::new(format!("{into} / {need} XP to level {}", lvl + 1)).size(12.5).color(DIM()));
                if r.level_after > r.level_before {
                    let pop = reveal(2.2);
                    if pop > 0.0 {
                        onboard::rise(ui, pop, |ui| pill(ui, &format!("LEVEL UP · {}", r.level_after), GOLD));
                    }
                }
            });
        });
        bar(ui, into as f32 / need as f32, acc, 8.0);
        ui.add_space(6.0);
        // Wide (no rank card beside it): streak and badges on the left, the XP list on the right.
        let wide = ui.available_width() > 640.0;
        let extras = |ui: &mut egui::Ui| {
            let e = reveal(1.4);
            onboard::rise(ui, e, |ui| {
                ui.horizontal(|ui| {
                    let lit = r.streak_days > 0;
                    super::icons::show(ui, super::icons::Icon::Flame, 18.0, if lit { FLAME } else { FAINT() });
                    ui.label(RichText::new(super::i18n::t(&streak_text(r.streak, r.streak_days))).size(13.0).color(if matches!(r.streak, StreakEvent::Grew | StreakEvent::Saved(_)) { FLAME } else { TEXT() }));
                });
            });
            ui.horizontal_wrapped(|ui| {
                for (i, b) in r.badges.iter().enumerate() {
                    let e = reveal(2.6 + i as f64 * 0.2);
                    onboard::rise(ui, e, |ui| pill(ui, &format!("NEW BADGE · {}", pg::badge_name(b)), GOLD));
                }
            });
        };
        let list = |ui: &mut egui::Ui| {
            egui::Grid::new("xp-parts").num_columns(2).spacing([24.0, 3.0]).min_col_width(60.0).show(ui, |ui| {
                for (i, (label, xp)) in r.xp_parts.iter().enumerate() {
                    let e = reveal(1.0 + i as f64 * 0.1);
                    if e <= 0.0 {
                        break;
                    }
                    ui.label(RichText::new(super::i18n::t(label)).size(12.5).color(see_through(DIM(), e)));
                    ui.label(RichText::new(format!("+{xp}")).size(12.5).strong().color(see_through(TEXT(), e)));
                    ui.end_row();
                }
            });
        };
        if wide {
            ui.columns(2, |c| {
                extras(&mut c[0]);
                list(&mut c[1]);
            });
        } else {
            list(ui);
            ui.add_space(4.0);
            extras(ui);
        }
    });
}

/// The ranked part of the results screen: the emblem, RP moving, promotions and placements.
pub fn rank_change_card(ui: &mut egui::Ui, ch: &RankChange, g: &Growth, t: f64) {
    let k = onboard::ease(((t - 1.6) / 1.0) as f32);
    let placed = g.ranked.placed();
    card(ui, "Ranked", |ui| {
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(110.0, 120.0), Sense::hover());
            let pop = if ch.promoted || ch.placed_now { 1.0 + 0.18 * (1.0 - k) * (k * 9.0).sin().abs() } else { 1.0 };
            let show_step = if k < 0.5 && !ch.placed_now { Some(ch.before) } else { Some(ch.after) };
            emblem(ui.painter(), rect.center() - vec2(0.0, 10.0), 38.0 * pop, if placed || ch.placed_now { show_step } else { None }, ui.input(|i| i.time));
            ui.vertical(|ui| {
                if let Some(n) = ch.placing {
                    ui.label(RichText::new(format!("Placement {n} / {}", pg::PLACEMENTS)).font(strong_font(22.0)));
                    ui.label(RichText::new(super::i18n::t("Your rank appears after your placement matches.")).size(12.5).color(DIM()));
                    ui.horizontal(|ui| {
                        for i in 0..pg::PLACEMENTS {
                            pill(ui, if i < n { "●" } else { "○" }, if i < n { GOLD } else { FAINT() });
                        }
                    });
                    return;
                }
                let name = pg::rank_name(if k < 0.5 { ch.before } else { ch.after });
                let col = tier_color(pg::tier_of(ch.after));
                ui.label(RichText::new(name).font(strong_font(24.0)).color(col));
                if ch.placed_now {
                    onboard::rise(ui, k, |ui| pill(ui, "PLACED", GOLD));
                    ui.label(RichText::new(super::i18n::t("Every match from now on moves your rank points.")).size(12.5).color(DIM()));
                } else {
                    let (txt, c) = if ch.delta >= 0 { (format!("+{} RP", ch.delta), GOOD) } else { (format!("{} RP", ch.delta), BAD) };
                    ui.label(RichText::new(txt).font(strong_font(20.0)).color(c));
                    // RP bar: glides from before to after (through a full bar on a promotion).
                    let from = ch.rp_before as f32 / pg::RP_PER_DIVISION as f32;
                    let to = ch.rp_after as f32 / pg::RP_PER_DIVISION as f32;
                    let shown = if ch.promoted {
                        if k < 0.5 { from + (1.0 - from) * (k * 2.0) } else { to * ((k - 0.5) * 2.0) }
                    } else if ch.demoted {
                        if k < 0.5 { from * (1.0 - k * 2.0) } else { 1.0 - (1.0 - to) * ((k - 0.5) * 2.0) }
                    } else {
                        from + (to - from) * k
                    };
                    bar(ui, shown, col, 9.0);
                    ui.label(RichText::new(format!("{} / {} RP", ch.rp_after.max(0), pg::RP_PER_DIVISION)).size(12.0).color(DIM()));
                    if ch.promoted && k > 0.5 {
                        onboard::rise(ui, (k - 0.5) * 2.0, |ui| pill(ui, "PROMOTED", GOOD));
                    } else if ch.demoted && k > 0.5 {
                        pill(ui, "DIVISION DOWN", BAD);
                    } else if ch.shield_used {
                        pill(ui, "SHIELD SAVED YOU", GOLD);
                    } else if g.ranked.win_streak >= 2 {
                        pill(ui, &format!("{} WINS IN A ROW", g.ranked.win_streak), FLAME);
                    }
                }
            });
        });
    });
}

impl App {
    /// The Ranked page: your emblem, division and RP, play a match, placements, recent matches
    /// and the ladder.
    pub fn page_ranked(&mut self, ui: &mut egui::Ui) {
        let acc = self.acc();
        heading(ui, "Ranked", "Every ranked match moves your rank points: beat what your division expects and you climb, fall short and you drop. 100 RP is a division.");
        let g = self.progress().growth.clone();
        let rk = &g.ranked;
        let now = ui.input(|i| i.time);
        let mut play = false;
        egui::Frame::none().fill(card_fill()).stroke(Stroke::new(1.0, LINE())).rounding(16.0).inner_margin(22.0).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(170.0, 180.0), Sense::hover());
                emblem(ui.painter(), rect.center() - vec2(0.0, 14.0), 58.0, rk.placed().then_some(rk.step), now);
                ui.add_space(10.0);
                ui.vertical(|ui| {
                    if rk.placed() {
                        let col = tier_color(pg::tier_of(rk.step));
                        ui.label(RichText::new(pg::rank_name(rk.step)).font(strong_font(34.0)).color(col));
                        ui.label(RichText::new(format!("{} / {} RP{}", rk.rp, pg::RP_PER_DIVISION, if rk.shield { "  ·  shield on" } else { "" })).size(13.5).color(DIM()));
                        ui.set_max_width(420.0);
                        bar(ui, rk.rp as f32 / pg::RP_PER_DIVISION as f32, col, 10.0);
                        ui.label(RichText::new(format!("This division expects about {:.0} points a match.", pg::expected(rk.step))).size(12.5).color(DIM()));
                    } else {
                        ui.label(RichText::new(super::i18n::t("Unranked")).font(strong_font(34.0)));
                        ui.label(RichText::new(format!("{} {} / {}", super::i18n::t("Placement matches:"), rk.placements.len(), pg::PLACEMENTS)).size(14.0).color(DIM()));
                        ui.label(RichText::new(super::i18n::t("Play your placement matches to get a division (placements go up to Sharpshooter 5; the rest you climb).")).size(12.5).color(DIM()));
                    }
                    ui.add_space(10.0);
                    if primary(ui, if rk.placed() { "Play a ranked match" } else { "Play a placement match" }, acc).clicked() {
                        play = true;
                    }
                    ui.label(RichText::new(format!("{}: {}", super::i18n::t("Next match"), pg::ranked_match(rk.matches).name)).size(12.0).color(FAINT()));
                });
            });
        });
        ui.add_space(10.0);
        let win_pct = if rk.matches as usize > rk.placements.len().min(pg::PLACEMENTS) { rk.wins as f64 / (rk.matches as usize - rk.placements.len().min(pg::PLACEMENTS)).max(1) as f64 * 100.0 } else { 0.0 };
        ui.columns(4, |c| {
            stat_fill(&mut c[0], "Matches", &format!("{}", rk.matches), "ranked and placement", acc);
            stat_fill(&mut c[1], "Wins", &format!("{win_pct:.0}%"), "matches above your division", acc);
            stat_fill(&mut c[2], "Best rank", &if rk.placed() { pg::rank_name(rk.best_step) } else { "—".into() }, "highest so far", acc);
            stat_fill(&mut c[3], "Win streak", &format!("{}", rk.win_streak), "bonus RP from the 2nd win", acc);
        });
        ui.add_space(10.0);
        ui.columns(2, |c| {
            card(&mut c[0], "Recent matches", |ui| {
                if rk.history.is_empty() {
                    ui.label(RichText::new(super::i18n::t("No ranked matches yet.")).color(DIM()));
                }
                egui::Grid::new("ranked-history").num_columns(4).spacing([14.0, 5.0]).striped(true).show(ui, |ui| {
                    for m in rk.history.iter().rev().take(10) {
                        ui.label(RichText::new(super::i18n::t(&m.name)).size(12.5));
                        ui.label(RichText::new(format!("{:.0}", m.score)).size(12.5).strong());
                        if m.placement {
                            ui.label(RichText::new(super::i18n::t("placement")).size(12.0).color(FAINT()));
                        } else {
                            ui.label(RichText::new(format!("{:+} RP", m.delta)).size(12.5).color(if m.delta >= 0 { GOOD } else { BAD }));
                        }
                        if m.placing {
                            ui.label(RichText::new(super::i18n::t("placing")).size(12.0).color(FAINT()));
                        } else {
                            ui.label(RichText::new(pg::rank_name(m.step_after)).size(12.0).color(tier_color(pg::tier_of(m.step_after))));
                        }
                        ui.end_row();
                    }
                });
            });
            card(&mut c[1], "The ladder", |ui| {
                for (i, name) in pg::TIERS.iter().enumerate().rev() {
                    let mine = rk.placed() && pg::tier_of(rk.step) == i;
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::hover());
                        emblem(ui.painter(), r.center() - vec2(0.0, 3.0), 10.0, Some(i * pg::DIVISIONS + 4), 0.0);
                        ui.label(RichText::new(format!("{name} 1–5")).size(13.5).strong().color(if mine { tier_color(i) } else { TEXT() }));
                        ui.label(RichText::new(format!("{:.0}–{:.0} points", pg::expected(i * pg::DIVISIONS), pg::expected(i * pg::DIVISIONS + 4))).size(12.0).color(DIM()));
                        if mine {
                            pill(ui, "YOU", tier_color(i));
                        }
                    });
                }
            });
        });
        if play {
            let n = self.progress().growth.ranked.matches;
            self.start_scenario(pg::ranked_match(n));
        }
    }

    /// Level, streak and today's quests (beside the training path and on Home).
    pub fn growth_card(&mut self, ui: &mut egui::Ui) {
        let acc = self.acc();
        let day = aimjuster::core::training::day_of(&aimjuster::core::store::now_stamp());
        let mut g = self.progress().growth.clone();
        let quests = g.quests_today(day).clone();
        let (lvl, into, need) = g.level();
        let streak = g.streak.current(day);
        card(ui, "Your progress", |ui| {
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(60.0, 60.0), Sense::hover());
                level_badge(ui.painter(), rect.center(), 26.0, lvl, into as f32 / need as f32, acc);
                ui.vertical(|ui| {
                    ui.label(RichText::new(format!("{into} / {need} XP")).size(13.0).strong());
                    ui.horizontal(|ui| {
                        super::icons::show(ui, super::icons::Icon::Flame, 16.0, if streak > 0 { FLAME } else { FAINT() });
                        ui.label(RichText::new(format!("{streak} {}", super::i18n::t("day streak"))).size(12.5).color(if streak > 0 { FLAME } else { DIM() }));
                        if g.streak.freezes > 0 {
                            ui.label(RichText::new(format!("· {} ❄", g.streak.freezes)).size(12.5).color(Color32::from_rgb(120, 200, 255))).on_hover_text(super::i18n::s("Streak freezes: each saves your streak for one missed day. You earn one every 7 days (up to 2)."));
                        }
                    });
                    if g.ranked.placed() {
                        ui.label(RichText::new(pg::rank_name(g.ranked.step)).size(12.5).color(tier_color(pg::tier_of(g.ranked.step))));
                    }
                });
            });
            ui.add_space(6.0);
            ui.label(RichText::new(super::i18n::t("TODAY'S QUESTS")).size(11.0).strong().color(FAINT()));
            for q in &quests {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                    if q.done {
                        ui.painter().circle_filled(r.center(), 7.0, GOOD);
                        ui.painter().add(Shape::line(vec![r.center() + vec2(-3.5, 0.0), r.center() + vec2(-1.0, 2.5), r.center() + vec2(3.5, -2.5)], Stroke::new(1.8, Color32::WHITE)));
                    } else {
                        ui.painter().circle_stroke(r.center(), 6.5, Stroke::new(1.5, FAINT()));
                    }
                    ui.label(RichText::new(super::i18n::t(&q.title)).size(12.5).color(if q.done { DIM() } else { TEXT() }));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new(format!("+{} XP", q.xp)).size(11.5).color(if q.done { FAINT() } else { acc }));
                        if !q.done && q.goal > 1 {
                            ui.label(RichText::new(format!("{}/{}", q.progress, q.goal)).size(11.5).color(DIM()));
                        }
                    });
                });
            }
            ui.add_space(4.0);
            if ui.link(super::i18n::s("My Aim DNA card →")).clicked() {
                self.open_aim_dna();
            }
            let earned = g.badges.len();
            ui.label(RichText::new(format!("{} {} / {}", super::i18n::t("Badges"), earned, pg::BADGES.len())).size(12.0).color(DIM())).on_hover_text(pg::BADGES.iter().map(|b| format!("{} {} — {}", if g.badges.iter().any(|x| x == b.0) { "★" } else { "☆" }, b.1, b.2)).collect::<Vec<_>>().join("\n"));
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tier_has_its_own_colour() {
        let cols: std::collections::HashSet<[u8; 3]> = (0..pg::TIERS.len()).map(|i| {
            let c = tier_color(i);
            [c.r(), c.g(), c.b()]
        }).collect();
        assert_eq!(cols.len(), pg::TIERS.len());
    }

    #[test]
    fn streak_lines_read_well() {
        assert!(streak_text(StreakEvent::Grew, 4).starts_with("4 day streak"));
        assert!(streak_text(StreakEvent::Saved(1), 9).contains("1 freeze"));
        assert!(streak_text(StreakEvent::Saved(2), 9).contains("2 freezes"));
    }
}
