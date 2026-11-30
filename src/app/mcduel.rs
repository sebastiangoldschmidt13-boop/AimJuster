// SPDX-License-Identifier: MIT
//! Block-game 1v1: you against a bot on a platform over the void, 90 seconds. Movement is the same
//! as bridging (core::mcphys); hits follow Minecraft 1.8's published combat rules: 3-block reach,
//! after a hit the target can't take damage again for 10 ticks, knockback halves the target's speed
//! then pushes it 0.4 away and 0.4 up, a sprinting hit adds 0.5 more and ends the sprint (release
//! W and press it again to sprint-hit again: the "w-tap"). Falling off counts as a kill.
//! The bot looks like a gray training dummy, Sebastian's Blender character, or the player's own
//! skin.

use super::mcrender::{self, Cam};
use super::rawinput::RawCapture;
use super::theme::*;
use aimjuster::core::mcphys::{self as mc, Block, Input, Player, World};
use aimjuster::core::profile::{Profile, V2};
use egui::{pos2, vec2, Color32, Stroke};
use std::sync::Arc;

pub const ROUND_SECONDS: f64 = 90.0;
const REACH: f64 = 3.0;
const HURT_TICKS: u32 = 10;
/// The platform reaches about this far from its middle (blocks -7..7).
const ARENA_EDGE: f64 = 7.0;

/// How the bot looks.
pub enum Look {
    Skin(Arc<super::mcskin::Skin>),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DuelEvent {
    Hit { combo: u32 },
    Taken,
    Kill,
    Died,
    Finished,
}

struct Fighter {
    body: Player,
    prev: [f64; 3],
    hp: f64,
    hurt: u32,
    /// The sprint ended by a sprint-hit: sprinting again needs W released first (w-tap).
    sprint_reset: bool,
}

impl Fighter {
    fn new(pos: [f64; 3], yaw: f64) -> Fighter {
        let body = Player::new(pos, yaw);
        Fighter { prev: body.pos, body, hp: 20.0, hurt: 0, sprint_reset: false }
    }
}

/// Knockback on `target` from a hit by `attacker` (Minecraft 1.8 rules).
fn knockback(target: &mut Fighter, attacker: &mut Fighter, sprinting: bool) {
    let (dx, dz) = (target.body.pos[0] - attacker.body.pos[0], target.body.pos[2] - attacker.body.pos[2]);
    let f = (dx * dx + dz * dz).sqrt().max(1e-4);
    let v = &mut target.body.vel;
    v[0] = v[0] / 2.0 + dx / f * 0.4;
    v[1] = (v[1] / 2.0 + 0.4).min(0.4);
    v[2] = v[2] / 2.0 + dz / f * 0.4;
    if sprinting {
        let (sy, cy) = attacker.body.yaw.to_radians().sin_cos();
        v[0] += -sy * 0.5;
        v[2] += cy * 0.5;
        v[1] += 0.1;
        attacker.body.vel[0] *= 0.6;
        attacker.body.vel[2] *= 0.6;
        attacker.sprint_reset = true;
    }
    target.body.on_ground = false;
}

/// Does a ray from `eye` along `dir` hit the target's box within `reach`?
fn ray_hits(eye: [f64; 3], dir: [f64; 3], pos: [f64; 3], reach: f64) -> bool {
    let h = mc::WIDTH / 2.0 + 0.1; // Minecraft grows the hit box by 0.1
    let min = [pos[0] - h, pos[1] - 0.1, pos[2] - h];
    let max = [pos[0] + h, pos[1] + mc::HEIGHT + 0.1, pos[2] + h];
    let (mut t0, mut t1) = (0.0f64, reach);
    for a in 0..3 {
        if dir[a].abs() < 1e-9 {
            if eye[a] < min[a] || eye[a] > max[a] {
                return false;
            }
        } else {
            let (mut ta, mut tb) = ((min[a] - eye[a]) / dir[a], (max[a] - eye[a]) / dir[a]);
            if ta > tb {
                std::mem::swap(&mut ta, &mut tb);
            }
            t0 = t0.max(ta);
            t1 = t1.min(tb);
            if t0 > t1 {
                return false;
            }
        }
    }
    true
}

pub struct McDuel {
    cap: Option<RawCapture>,
    world: World,
    me: Fighter,
    bot: Fighter,
    profile: Profile,
    gain: aimjuster::core::flick::Gain,
    deg_per_count: f64,
    acc: f64,
    last: f64,
    start: f64,
    pub finished: bool,
    grabbed: bool,
    pub events: Vec<DuelEvent>,
    look: Look,
    /// 0 easy, 1 normal, 2 hard.
    difficulty: u8,
    rng: u64,
    strafe: f64,
    strafe_until: f64,
    bot_next_swing: f64,
    /// When the bot last swung (its arm animation).
    bot_swung: f64,
    /// Screenshot tour: keep the bot sneaking (to show the pose).
    pub force_sneak: bool,
    walk_phase: f64,
    // Stats.
    pub hits: u32,
    pub clicks: u32,
    pub taken: u32,
    pub kills: u32,
    pub deaths: u32,
    combo: u32,
    pub best_combo: u32,
    swing: f64,
    demo: bool,
}

fn arena() -> World {
    let mut w = World::default();
    w.platform(0, 0, 7, -1, Block::Grass);
    w
}

impl McDuel {
    pub fn new(profile: Profile, gain: aimjuster::core::flick::Gain, deg_per_count: f64, look: Look, difficulty: u8, demo: bool) -> Result<McDuel, String> {
        let cap = if demo { None } else { Some(RawCapture::start()?) };
        let now = super::rawinput::now();
        let mut d = McDuel {
            cap,
            world: arena(),
            me: Fighter::new([0.5, 0.0, -3.5], 0.0),
            bot: Fighter::new([0.5, 0.0, 4.5], 180.0),
            profile,
            gain,
            deg_per_count,
            acc: 0.0,
            last: now,
            start: now,
            finished: false,
            grabbed: false,
            events: Vec::new(),
            look,
            difficulty: difficulty.min(2),
            rng: (now * 1e6) as u64 | 1,
            strafe: 1.0,
            strafe_until: 0.0,
            bot_next_swing: 0.0,
            bot_swung: -10.0,
            force_sneak: false,
            walk_phase: 0.0,
            hits: 0,
            clicks: 0,
            taken: 0,
            kills: 0,
            deaths: 0,
            combo: 0,
            best_combo: 0,
            swing: -10.0,
            demo,
        };
        if demo {
            // Screenshot: close to the bot, which turns a little away, just hit.
            d.me.body.pos = [0.5, 0.0, 1.9];
            d.bot.body.pos = [1.1, 0.0, 4.3];
            d.bot.body.yaw = 150.0;
            d.me.body.pitch = 8.0;
            d.me.body.yaw = 12.0;
            d.bot.hurt = 8;
            d.hits = 6;
            d.combo = 3;
            d.best_combo = 4;
            d.clicks = 8;
            d.me.prev = d.me.body.pos;
            d.bot.prev = d.bot.body.pos;
        }
        Ok(d)
    }

    pub fn release(&mut self, ctx: &egui::Context) {
        if self.grabbed {
            self.grabbed = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::CursorGrab(egui::CursorGrab::None));
            ctx.send_viewport_cmd(egui::ViewportCommand::CursorVisible(true));
        }
    }

    /// A fresh round (R).
    fn reset(&mut self, now: f64) {
        self.me = Fighter::new([0.5, 0.0, -3.5], 0.0);
        self.bot = Fighter::new([0.5, 0.0, 4.5], 180.0);
        self.start = now;
        self.finished = false;
        (self.hits, self.clicks, self.taken, self.kills, self.deaths, self.combo, self.best_combo) = (0, 0, 0, 0, 0, 0, 0);
    }

    fn rand(&mut self) -> f64 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        (self.rng >> 11) as f64 / (1u64 << 53) as f64
    }

    fn respawn(f: &mut Fighter, pos: [f64; 3], yaw: f64) {
        *f = Fighter::new(pos, yaw);
    }

    fn attack(&mut self) {
        self.clicks += 1;
        let eye = self.me.body.eye();
        if !ray_hits(eye, self.me.body.look(), self.bot.body.pos, REACH) {
            self.combo = 0;
            return;
        }
        // A hit during the bot's short invulnerability does nothing (as in the game).
        if self.bot.hurt > HURT_TICKS / 2 {
            return;
        }
        let sprinting = self.me.body.sprinting;
        knockback(&mut self.bot, &mut self.me, sprinting);
        self.bot.hurt = HURT_TICKS;
        self.bot.hp -= 4.0;
        self.hits += 1;
        self.combo += 1;
        self.best_combo = self.best_combo.max(self.combo);
        self.events.push(DuelEvent::Hit { combo: self.combo });
        if self.bot.hp <= 0.0 {
            self.kills += 1;
            self.events.push(DuelEvent::Kill);
            Self::respawn(&mut self.bot, [0.5, 0.0, 4.5], 180.0);
        }
    }

    /// The bot: faces you, keeps about 2.6 blocks away, strafes, sprints in and hits back.
    fn bot_tick(&mut self, now: f64) {
        let (dx, dz) = (self.me.body.pos[0] - self.bot.body.pos[0], self.me.body.pos[2] - self.bot.body.pos[2]);
        let dist = (dx * dx + dz * dz).sqrt();
        let want_yaw = (-dx).atan2(dz).to_degrees();
        let turn = [6.0, 12.0, 22.0][self.difficulty as usize];
        let diff = (want_yaw - self.bot.body.yaw + 540.0).rem_euclid(360.0) - 180.0;
        self.bot.body.yaw += diff.clamp(-turn, turn);
        if now > self.strafe_until {
            self.strafe = if self.rand() < 0.5 { 1.0 } else { -1.0 };
            self.strafe_until = now + 0.5 + self.rand() * 1.0;
        }
        let forward = if dist > 2.8 { 1.0 } else if dist < 1.8 { -0.6 } else { 0.0 };
        let input = Input {
            forward,
            left: if self.difficulty == 0 { 0.0 } else { self.strafe },
            jump: self.bot.body.on_ground && self.rand() < 0.01,
            // Like a player: sneak when backing up near the edge (sneaking can't walk off it).
            sneak: self.force_sneak || forward < 0.0 && self.bot.body.pos[0].abs().max(self.bot.body.pos[2].abs()) > ARENA_EDGE - 1.2,
            sprint: dist > 3.0 && !self.bot.sprint_reset,
        };
        if input.forward <= 0.0 {
            self.bot.sprint_reset = false;
        }
        self.bot.prev = self.bot.body.pos;
        self.bot.body.tick(&self.world, input);
        // Hit back at its own pace, when in reach and roughly facing you.
        let cps = [3.0, 6.0, 9.0][self.difficulty as usize];
        if dist < REACH && diff.abs() < 30.0 && now >= self.bot_next_swing {
            self.bot_next_swing = now + 1.0 / cps * (0.7 + 0.6 * self.rand());
            self.bot_swung = now;
            let aim_ok = self.rand() < [0.45, 0.65, 0.85][self.difficulty as usize];
            if aim_ok && self.me.hurt <= HURT_TICKS / 2 {
                let sprinting = self.bot.body.sprinting;
                knockback(&mut self.me, &mut self.bot, sprinting);
                self.me.hurt = HURT_TICKS;
                self.me.hp -= 3.0;
                self.taken += 1;
                self.combo = 0;
                self.events.push(DuelEvent::Taken);
                if self.me.hp <= 0.0 {
                    self.deaths += 1;
                    self.events.push(DuelEvent::Died);
                    Self::respawn(&mut self.me, [0.5, 0.0, -3.5], 0.0);
                }
            }
        }
    }

    /// One frame. Returns true when the player leaves (Esc).
    pub fn ui(&mut self, ui: &mut egui::Ui, acc: Color32) -> bool {
        let ctx = ui.ctx().clone();
        ctx.request_repaint();
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.release(&ctx);
            return true;
        }
        if !self.grabbed && !self.demo {
            self.grabbed = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::CursorGrab(egui::CursorGrab::Confined));
            ctx.send_viewport_cmd(egui::ViewportCommand::CursorVisible(false));
        }
        let now = super::rawinput::now();
        if !self.finished && now - self.start >= ROUND_SECONDS {
            self.finished = true;
            self.events.push(DuelEvent::Finished);
        }
        for e in self.cap.as_ref().map(|c| c.drain()).unwrap_or_default() {
            if e.device == 0 {
                continue;
            }
            let dt_ms = ((e.t - self.last).max(0.0) * 1000.0).clamp(0.05, 50.0);
            if e.dx != 0 || e.dy != 0 {
                let d = self.gain.apply(&self.profile, V2::new(e.dx as f64, e.dy as f64), dt_ms);
                self.me.body.yaw += d.x * self.deg_per_count;
                self.me.body.pitch = (self.me.body.pitch + d.y * self.deg_per_count).clamp(-90.0, 90.0);
            }
            if e.buttons & 0x0001 != 0 && !self.finished {
                self.swing = now;
                self.attack();
            }
        }
        if ctx.input(|i| i.key_pressed(egui::Key::R)) {
            self.reset(now);
        }
        let keys = if self.demo {
            Input::default()
        } else {
            ctx.input(|i| Input {
                forward: (i.key_down(egui::Key::W) as i32 - i.key_down(egui::Key::S) as i32) as f64,
                left: (i.key_down(egui::Key::A) as i32 - i.key_down(egui::Key::D) as i32) as f64,
                jump: i.key_down(egui::Key::Space),
                sneak: i.modifiers.shift,
                sprint: i.modifiers.ctrl,
            })
        };
        self.acc += (now - self.last).clamp(0.0, 0.25);
        self.last = now;
        while self.acc >= mc::TICK && !self.finished {
            self.acc -= mc::TICK;
            // W-tap: after a sprint-hit, sprinting needs W released first.
            if keys.forward <= 0.0 {
                self.me.sprint_reset = false;
            }
            let mut input = keys;
            input.sprint &= !self.me.sprint_reset;
            self.me.prev = self.me.body.pos;
            self.me.body.tick(&self.world, input);
            if !self.demo {
                self.bot_tick(now);
            }
            self.me.hurt = self.me.hurt.saturating_sub(1);
            self.bot.hurt = self.bot.hurt.saturating_sub(1);
            let moving = (self.bot.body.pos[0] - self.bot.prev[0]).abs() + (self.bot.body.pos[2] - self.bot.prev[2]).abs() > 0.02;
            self.walk_phase = if moving { self.walk_phase + 0.45 } else { self.walk_phase * 0.7 };
            // Into the void.
            if self.bot.body.pos[1] < -12.0 {
                self.kills += 1;
                self.events.push(DuelEvent::Kill);
                Self::respawn(&mut self.bot, [0.5, 0.0, 4.5], 180.0);
            }
            if self.me.body.pos[1] < -12.0 {
                self.deaths += 1;
                self.events.push(DuelEvent::Died);
                Self::respawn(&mut self.me, [0.5, 0.0, -3.5], 0.0);
            }
        }
        self.draw(ui, acc, (self.acc / mc::TICK).clamp(0.0, 1.0), now);
        false
    }

    fn draw(&self, ui: &mut egui::Ui, acc: Color32, alpha: f64, now: f64) {
        let rect = ui.max_rect();
        let p = ui.painter_at(rect);
        let lerp3 = |a: [f64; 3], b: [f64; 3]| [a[0] + (b[0] - a[0]) * alpha, a[1] + (b[1] - a[1]) * alpha, a[2] + (b[2] - a[2]) * alpha];
        let me = lerp3(self.me.prev, self.me.body.pos);
        let eye = [me[0], me[1] + if self.me.body.sneaking { mc::EYE_SNEAK } else { mc::EYE }, me[2]];
        let cam = Cam::new(rect, eye, self.me.body.yaw, self.me.body.pitch);
        mcrender::sky(&p, rect, &cam);
        mcrender::blocks(&p, &self.world, &cam, acc);
        // The bot.
        let bp = lerp3(self.bot.prev, self.bot.body.pos);
        let hurt = (self.bot.hurt as f32 / HURT_TICKS as f32).clamp(0.0, 1.0);
        match &self.look {
            Look::Skin(skin) => {
                let pose = super::mcskin::Pose {
                    swing: self.walk_phase.sin() * if self.bot.body.sneaking { 0.35 } else { 0.7 },
                    sneak: if self.bot.body.sneaking { 1.0 } else { 0.0 },
                    air: if self.bot.body.on_ground { 0.0 } else { 1.0 },
                    punch: { let k = (now - self.bot_swung) / 0.3; if (0.0..1.0).contains(&k) { k } else { 0.0 } },
                };
                super::mcskin::draw(&p, &cam, skin, bp, self.bot.body.yaw, pose, hurt)
            }
        }
        // Bot health above its head.
        {
            use super::mcskin::Project;
            if let Some((top, _)) = cam.project([bp[0], bp[1] + mc::HEIGHT + 0.35, bp[2]]) {
                let w = 70.0;
                let r = egui::Rect::from_center_size(top, vec2(w, 7.0));
                p.rect_filled(r, 3.0, Color32::from_black_alpha(140));
                let mut f = r;
                f.set_width(w * (self.bot.hp / 20.0).clamp(0.0, 1.0) as f32);
                p.rect_filled(f, 3.0, Color32::from_rgb(230, 70, 70));
            }
        }
        // Your arm swing hint, crosshair, your health and the numbers.
        let since = (now - self.swing) as f32;
        let c = rect.center();
        for (a, b) in [(vec2(-9.0, 0.0), vec2(9.0, 0.0)), (vec2(0.0, -9.0), vec2(0.0, 9.0))] {
            p.line_segment([c + a, c + b], Stroke::new(2.0, Color32::from_white_alpha(220)));
        }
        if since < 0.15 {
            p.circle_stroke(c, 14.0, Stroke::new(2.0, Color32::from_white_alpha((200.0 * (1.0 - since / 0.15)) as u8)));
        }
        let hp = egui::Rect::from_min_size(pos2(c.x - 160.0, rect.bottom() - 44.0), vec2(320.0, 12.0));
        p.rect_filled(hp, 4.0, Color32::from_black_alpha(150));
        let mut fill = hp;
        fill.set_width(320.0 * (self.me.hp / 20.0).clamp(0.0, 1.0) as f32);
        p.rect_filled(fill, 4.0, if self.me.hurt > 0 { Color32::from_rgb(255, 120, 120) } else { Color32::from_rgb(230, 70, 70) });
        let left = (ROUND_SECONDS - (now - self.start)).max(0.0);
        let difficulty = ["Easy", "Normal", "Hard"][self.difficulty as usize];
        mcrender::hud(&p, rect.left_top() + vec2(20.0, 18.0), egui::Align2::LEFT_TOP, &format!("1v1 · {difficulty} bot · {left:.0} s"), 18.0, Color32::WHITE);
        let accuracy = if self.clicks > 0 { self.hits as f64 / self.clicks as f64 * 100.0 } else { 0.0 };
        mcrender::hud(&p, rect.left_top() + vec2(20.0, 44.0), egui::Align2::LEFT_TOP, &format!("{} hits · {:.0}% of clicks · {} kills · {} deaths · best combo {}", self.hits, accuracy, self.kills, self.deaths, self.best_combo), 15.0, Color32::WHITE);
        if self.combo >= 2 {
            mcrender::hud(&p, c + vec2(30.0, 28.0), egui::Align2::LEFT_CENTER, &format!("{} combo", self.combo), 18.0, acc);
        }
        if now - self.start < 4.0 && !self.demo {
            mcrender::hud(&p, c + vec2(0.0, -90.0), egui::Align2::CENTER_CENTER, "Left-click to hit · sprint (Ctrl) for more knockback · let go of W and press it again to sprint-hit again · Shift sneaks (won't fall off edges) · Space jumps", 15.0, Color32::WHITE);
            mcrender::hud(&p, c + vec2(0.0, -64.0), egui::Align2::CENTER_CENTER, "Knock the bot off the platform for a kill · R restart · Esc leave", 13.5, Color32::from_white_alpha(210));
        }
        if self.finished {
            let b = egui::Rect::from_center_size(c, vec2(440.0, 180.0));
            p.rect_filled(b, 14.0, Color32::from_rgba_unmultiplied(14, 18, 26, 230));
            p.rect_stroke(b, 14.0, Stroke::new(1.0, acc));
            mcrender::hud(&p, b.center_top() + vec2(0.0, 34.0), egui::Align2::CENTER_CENTER, &format!("{} kills · {} deaths", self.kills, self.deaths), 26.0, acc);
            mcrender::hud(&p, b.center_top() + vec2(0.0, 78.0), egui::Align2::CENTER_CENTER, &format!("{} hits · {:.0}% of clicks hit · best combo {} · hit {} times", self.hits, accuracy, self.best_combo, self.taken), 15.0, TEXT());
            mcrender::hud(&p, b.center_bottom() - vec2(0.0, 26.0), egui::Align2::CENTER_CENTER, "R to go again · Esc to leave", 13.0, DIM());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knockback_follows_the_rules() {
        let mut a = Fighter::new([0.0, 0.0, 0.0], 0.0);
        let mut t = Fighter::new([0.0, 0.0, 2.0], 180.0);
        knockback(&mut t, &mut a, false);
        assert!((t.body.vel[2] - 0.4).abs() < 1e-9 && (t.body.vel[1] - 0.4).abs() < 1e-9, "0.4 away and 0.4 up");
        let mut t2 = Fighter::new([0.0, 0.0, 2.0], 180.0);
        a.body.vel = [0.0, 0.0, 0.3];
        knockback(&mut t2, &mut a, true);
        assert!((t2.body.vel[2] - 0.9).abs() < 1e-9, "sprinting adds 0.5");
        assert!(a.sprint_reset && (a.body.vel[2] - 0.18).abs() < 1e-9, "and slows and stops the attacker's sprint");
    }

    #[test]
    fn reach_is_three_blocks() {
        let eye = [0.0, 1.62, 0.0];
        assert!(ray_hits(eye, [0.0, 0.0, 1.0], [0.0, 0.0, 2.9], REACH));
        assert!(!ray_hits(eye, [0.0, 0.0, 1.0], [0.0, 0.0, 3.6], REACH));
        assert!(!ray_hits(eye, [0.0, 0.0, -1.0], [0.0, 0.0, 2.0], REACH), "behind you");
    }
}
