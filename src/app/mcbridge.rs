// SPDX-License-Identifier: MIT
//! Block-game practice: bridging and speed bridging in a small voxel world, with movement that
//! follows Minecraft Java's published rules (core::mcphys) at 20 ticks a second. WASD, Space to
//! jump, Shift to sneak, Ctrl to sprint, right-click to place (holding repeats every 4 ticks),
//! R to restart, Esc to leave. Mouse look uses your preset and game sensitivity like every round.
//! The world is drawn face by face with egui's painter (a few hundred faces), farthest first.

use super::rawinput::RawCapture;
use super::theme::*;
use aimjuster::core::mcphys::{self as mc, Block, Input, Player, World};
use aimjuster::core::profile::Profile;
use egui::{pos2, vec2, Color32, Pos2, Stroke};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BridgeMode {
    /// 30 blocks to the goal.
    Bridge,
    /// 50 blocks, timed.
    Speed,
    /// No goal: practice.
    Free,
}

impl BridgeMode {
    pub fn name(self) -> &'static str {
        match self {
            BridgeMode::Bridge => "Bridge · 30 blocks",
            BridgeMode::Speed => "Speed bridge · 50 blocks",
            BridgeMode::Free => "Free build",
        }
    }
    pub fn id(self) -> &'static str {
        match self {
            BridgeMode::Bridge => "mc-bridge-30",
            BridgeMode::Speed => "mc-bridge-50",
            BridgeMode::Free => "mc-free",
        }
    }
    fn goal(self) -> Option<i32> {
        match self {
            BridgeMode::Bridge => Some(32),
            BridgeMode::Speed => Some(52),
            BridgeMode::Free => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BridgeEvent {
    Placed,
    Fell,
    /// Reached the goal: seconds.
    Finished(f64),
}

pub struct McBridge {
    cap: Option<RawCapture>,
    pub mode: BridgeMode,
    world: World,
    player: Player,
    prev_pos: [f64; 3],
    profile: Profile,
    gain: aimjuster::core::flick::Gain,
    deg_per_count: f64,
    acc: f64,
    last: f64,
    started_at: Option<f64>,
    pub finished: Option<f64>,
    placed: u32,
    falls: u32,
    right_down: bool,
    cooldown: u32,
    swing: f64,
    grabbed: bool,
    pub events: Vec<BridgeEvent>,
    /// Best time for this mode (shown on the result).
    pub best: Option<f64>,
    /// The held block (Blender frames), if made.
    pub held: Option<std::sync::Arc<super::gunsprites::GunSprites>>,
    /// Screenshot tour: no mouse, no input, a half-built bridge.
    demo: bool,
    block_color: Color32,
}

fn fresh_world(mode: BridgeMode) -> World {
    let mut w = World::default();
    w.platform(0, 0, 1, -1, Block::Grass);
    if let Some(g) = mode.goal() {
        w.platform(0, g, 1, -1, Block::Goal);
    }
    w
}

impl McBridge {
    pub fn new(mode: BridgeMode, profile: Profile, gain: aimjuster::core::flick::Gain, deg_per_count: f64, block_color: Color32, demo: bool) -> Result<McBridge, String> {
        let cap = if demo { None } else { Some(RawCapture::start()?) };
        let player = Player::new([0.5, 0.0, 0.5], 180.0);
        let mut b = McBridge {
            cap,
            mode,
            world: fresh_world(mode),
            prev_pos: player.pos,
            player,
            profile,
            gain,
            deg_per_count,
            acc: 0.0,
            last: super::rawinput::now(),
            started_at: None,
            finished: None,
            placed: 0,
            falls: 0,
            right_down: false,
            cooldown: 0,
            swing: -10.0,
            grabbed: false,
            events: Vec::new(),
            best: None,
            held: None,
            demo,
            block_color,
        };
        if demo {
            // Half a bridge, standing sneaked at its edge, looking down at the bridging angle.
            for z in 2..12 {
                b.world.blocks.insert((0, -1, z), Block::Placed);
            }
            b.player = Player::new([0.5, 0.0, 12.29], 180.0);
            b.player.pitch = 79.0;
            b.player.yaw = 168.0;
            b.player.sneaking = true;
            b.player.on_ground = true;
            b.prev_pos = b.player.pos;
            b.placed = 10;
            b.started_at = Some(b.last - 4.2);
        }
        Ok(b)
    }

    pub fn release(&mut self, ctx: &egui::Context) {
        if self.grabbed {
            self.grabbed = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::CursorGrab(egui::CursorGrab::None));
            ctx.send_viewport_cmd(egui::ViewportCommand::CursorVisible(true));
        }
    }

    fn restart(&mut self) {
        self.world = fresh_world(self.mode);
        self.player = Player::new([0.5, 0.0, 0.5], self.player.yaw);
        self.prev_pos = self.player.pos;
        self.started_at = None;
        self.finished = None;
        self.placed = 0;
    }

    fn try_place(&mut self, now: f64) {
        if self.finished.is_some() {
            return;
        }
        if mc::place(&mut self.world, &self.player, Block::Placed).is_some() {
            self.placed += 1;
            self.swing = now;
            self.started_at.get_or_insert(now);
            self.events.push(BridgeEvent::Placed);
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
        // Mouse: look (your preset and curve, your game's degrees per count) and buttons.
        let events = self.cap.as_ref().map(|c| c.drain()).unwrap_or_default();
        for e in events {
            if e.device == 0 {
                continue;
            }
            let dt_ms = ((e.t - self.last).max(0.0) * 1000.0).clamp(0.05, 50.0);
            if e.dx != 0 || e.dy != 0 {
                let d = self.gain.apply(&self.profile, aimjuster::core::profile::V2::new(e.dx as f64, e.dy as f64), dt_ms);
                self.player.yaw += d.x * self.deg_per_count;
                self.player.pitch = (self.player.pitch + d.y * self.deg_per_count).clamp(-90.0, 90.0);
            }
            if e.buttons & 0x0004 != 0 {
                self.right_down = true;
                self.cooldown = mc::PLACE_DELAY;
                self.try_place(now);
            }
            if e.buttons & 0x0008 != 0 {
                self.right_down = false;
            }
        }
        if ctx.input(|i| i.key_pressed(egui::Key::R)) {
            self.restart();
        }
        let input = if self.demo {
            Input { sneak: true, ..Default::default() }
        } else {
            ctx.input(|i| Input {
                forward: (i.key_down(egui::Key::W) as i32 - i.key_down(egui::Key::S) as i32) as f64,
                left: (i.key_down(egui::Key::A) as i32 - i.key_down(egui::Key::D) as i32) as f64,
                jump: i.key_down(egui::Key::Space),
                sneak: i.modifiers.shift,
                sprint: i.modifiers.ctrl,
            })
        };
        // Fixed 20 ticks a second; drawing smooths between ticks.
        self.acc += (now - self.last).clamp(0.0, 0.25);
        self.last = now;
        while self.acc >= mc::TICK {
            self.acc -= mc::TICK;
            self.prev_pos = self.player.pos;
            if self.finished.is_none() {
                self.player.tick(&self.world, input);
                if self.right_down {
                    self.cooldown = self.cooldown.saturating_sub(1);
                    if self.cooldown == 0 {
                        self.cooldown = mc::PLACE_DELAY;
                        self.try_place(now);
                    }
                }
                if self.started_at.is_none() && self.player.pos[2] > 1.6 {
                    self.started_at = Some(now);
                }
                if self.player.pos[1] < -14.0 {
                    self.falls += 1;
                    self.events.push(BridgeEvent::Fell);
                    self.restart();
                }
                if let (Some(g), Some(t0)) = (self.mode.goal(), self.started_at) {
                    let on_goal = self.player.on_ground && self.player.pos[2] >= (g - 1) as f64 && self.player.pos[2] <= (g + 2) as f64 && self.player.pos[0].abs() < 2.0;
                    if on_goal {
                        let secs = now - t0;
                        self.finished = Some(secs);
                        self.events.push(BridgeEvent::Finished(secs));
                    }
                }
            }
        }
        let alpha = (self.acc / mc::TICK).clamp(0.0, 1.0);
        self.draw(ui, acc, alpha, now);
        false
    }

    fn draw(&self, ui: &mut egui::Ui, acc: Color32, alpha: f64, now: f64) {
        let rect = ui.max_rect();
        let p = ui.painter_at(rect);
        let lerp = |a: f64, b: f64| a + (b - a) * alpha;
        let pos = [lerp(self.prev_pos[0], self.player.pos[0]), lerp(self.prev_pos[1], self.player.pos[1]), lerp(self.prev_pos[2], self.player.pos[2])];
        let eye = [pos[0], pos[1] + if self.player.sneaking { mc::EYE_SNEAK } else { mc::EYE }, pos[2]];
        let (sy, cy) = self.player.yaw.to_radians().sin_cos();
        let (sp, cp) = self.player.pitch.to_radians().sin_cos();
        let fwd = [-sy * cp, -sp, cy * cp];
        let right = [-cy, 0.0, -sy];
        let up = [right[1] * fwd[2] - right[2] * fwd[1], right[2] * fwd[0] - right[0] * fwd[2], right[0] * fwd[1] - right[1] * fwd[0]];
        let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let c = rect.center();
        let fov: f64 = 70.0;
        let f = (rect.height() as f64 / 2.0) / (fov.to_radians() / 2.0).tan();
        let cam = |q: [f64; 3]| {
            let d = [q[0] - eye[0], q[1] - eye[1], q[2] - eye[2]];
            [dot(d, right), dot(d, up), dot(d, fwd)]
        };
        let proj = |v: [f64; 3]| pos2(c.x + (v[0] / v[2] * f) as f32, c.y - (v[1] / v[2] * f) as f32);
        // Sky: blue above, a dark void below the horizon.
        // Looking down (positive pitch) lifts the horizon.
        let horizon = c.y - (self.player.pitch.to_radians().tan() * f).clamp(-1e5, 1e5) as f32;
        let sky_top = Color32::from_rgb(120, 167, 255);
        let sky_low = Color32::from_rgb(192, 216, 255);
        let void = Color32::from_rgb(28, 36, 64);
        let mut m = egui::Mesh::default();
        let hy = horizon.clamp(rect.top(), rect.bottom());
        for (q, col) in [(rect.left_top(), sky_top), (rect.right_top(), sky_top), (pos2(rect.right(), hy), sky_low), (pos2(rect.left(), hy), sky_low)] {
            m.colored_vertex(q, col);
        }
        m.add_triangle(0, 1, 2);
        m.add_triangle(0, 2, 3);
        p.add(egui::Shape::mesh(m));
        if hy < rect.bottom() {
            p.rect_filled(egui::Rect::from_min_max(pos2(rect.left(), hy), rect.max), 0.0, void);
        }
        // Faces of every block facing the camera, farthest first.
        let fog = |col: Color32, dist: f64| {
            let k = ((dist - 12.0) / 40.0).clamp(0.0, 0.85) as f32;
            Color32::from_rgb((col.r() as f32 * (1.0 - k) + sky_low.r() as f32 * k) as u8, (col.g() as f32 * (1.0 - k) + sky_low.g() as f32 * k) as u8, (col.b() as f32 * (1.0 - k) + sky_low.b() as f32 * k) as u8)
        };
        let shade = |col: Color32, k: f32| Color32::from_rgb((col.r() as f32 * k) as u8, (col.g() as f32 * k) as u8, (col.b() as f32 * k) as u8);
        let mut faces: Vec<(f64, Vec<Pos2>, Color32)> = Vec::new();
        const DIRS: [([i32; 3], f32); 6] = [([0, 1, 0], 1.0), ([0, -1, 0], 0.5), ([1, 0, 0], 0.8), ([-1, 0, 0], 0.8), ([0, 0, 1], 0.65), ([0, 0, -1], 0.65)];
        for (&(x, y, z), &b) in &self.world.blocks {
            let centre = [x as f64 + 0.5, y as f64 + 0.5, z as f64 + 0.5];
            let dist2 = (centre[0] - eye[0]).powi(2) + (centre[1] - eye[1]).powi(2) + (centre[2] - eye[2]).powi(2);
            if dist2 > 70.0 * 70.0 {
                continue;
            }
            for (n, light) in DIRS {
                if self.world.solid(x + n[0], y + n[1], z + n[2]) {
                    continue;
                }
                let fc = [centre[0] + n[0] as f64 * 0.5, centre[1] + n[1] as f64 * 0.5, centre[2] + n[2] as f64 * 0.5];
                if dot([n[0] as f64, n[1] as f64, n[2] as f64], [eye[0] - fc[0], eye[1] - fc[1], eye[2] - fc[2]]) <= 0.0 {
                    continue;
                }
                // The face's four corners (unit square around its centre).
                let (u, v) = match n {
                    [0, _, 0] => ([0.5, 0.0, 0.0], [0.0, 0.0, 0.5]),
                    [_, 0, 0] => ([0.0, 0.5, 0.0], [0.0, 0.0, 0.5]),
                    _ => ([0.5, 0.0, 0.0], [0.0, 0.5, 0.0]),
                };
                let corner = |a: f64, bb: f64| [fc[0] + u[0] * a + v[0] * bb, fc[1] + u[1] * a + v[1] * bb, fc[2] + u[2] * a + v[2] * bb];
                let quad = [corner(-1.0, -1.0), corner(1.0, -1.0), corner(1.0, 1.0), corner(-1.0, 1.0)];
                // Clip against the near plane, then project.
                let near = 0.05;
                let cv: Vec<[f64; 3]> = quad.iter().map(|&q| cam(q)).collect();
                let mut clipped: Vec<[f64; 3]> = Vec::with_capacity(6);
                for i in 0..4 {
                    let (a, bq) = (cv[i], cv[(i + 1) % 4]);
                    if a[2] >= near {
                        clipped.push(a);
                    }
                    if (a[2] >= near) != (bq[2] >= near) {
                        let t = (near - a[2]) / (bq[2] - a[2]);
                        clipped.push([a[0] + (bq[0] - a[0]) * t, a[1] + (bq[1] - a[1]) * t, near]);
                    }
                }
                if clipped.len() < 3 {
                    continue;
                }
                let base = match (b, n[1]) {
                    (Block::Grass, 1) => Color32::from_rgb(106, 170, 64),
                    (Block::Grass, _) => Color32::from_rgb(134, 96, 67),
                    (Block::Goal, _) => Color32::from_rgb(240, 194, 60),
                    (Block::Placed, _) => self.block_color,
                };
                let d2 = (fc[0] - eye[0]).powi(2) + (fc[1] - eye[1]).powi(2) + (fc[2] - eye[2]).powi(2);
                if d2 < 12.0 * 12.0 && cv.iter().all(|q| q[2] >= near) {
                    // Near faces get a 4x4 pixel texture: small fixed shade changes per pixel.
                    for gy in 0..4 {
                        for gx in 0..4 {
                            let (a0, b0) = (-1.0 + gx as f64 * 0.5, -1.0 + gy as f64 * 0.5);
                            let sub = [corner(a0, b0), corner(a0 + 0.5, b0), corner(a0 + 0.5, b0 + 0.5), corner(a0, b0 + 0.5)];
                            let h = (x.wrapping_mul(73856093) ^ y.wrapping_mul(19349663) ^ z.wrapping_mul(83492791) ^ (gx * 7 + gy * 31 + n[0] * 3 + n[1] * 5 + n[2] * 11)) as u32;
                            let k = 0.9 + 0.1 * ((h.wrapping_mul(2654435761) >> 28) as f32 / 15.0);
                            // A grass top on the sides: the upper pixel row of grass blocks stays green.
                            let col = if b == Block::Grass && n[1] == 0 && gy == 3 { Color32::from_rgb(106, 170, 64) } else { base };
                            faces.push((d2 - 0.001, sub.iter().map(|&q| proj(cam(q))).collect(), fog(shade(col, light * k), d2.sqrt())));
                        }
                    }
                    continue;
                }
                faces.push((d2, clipped.iter().map(|&q| proj(q)).collect(), fog(shade(base, light), d2.sqrt())));
            }
        }
        faces.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
        for (_, pts, col) in faces {
            p.add(egui::Shape::convex_polygon(pts, col, Stroke::NONE));
        }
        // Outline of the block you'd place against.
        if let Some(((bx, by, bz), _)) = mc::raycast(&self.world, eye, fwd, mc::REACH) {
            let corners: Vec<[f64; 3]> = (0..8).map(|i| [bx as f64 + (i & 1) as f64, by as f64 + ((i >> 1) & 1) as f64, bz as f64 + ((i >> 2) & 1) as f64]).collect();
            for (a, bq) in [(0, 1), (2, 3), (4, 5), (6, 7), (0, 2), (1, 3), (4, 6), (5, 7), (0, 4), (1, 5), (2, 6), (3, 7)] {
                let (va, vb) = (cam(corners[a]), cam(corners[bq]));
                if va[2] > 0.05 && vb[2] > 0.05 {
                    p.line_segment([proj(va), proj(vb)], Stroke::new(2.0, Color32::from_black_alpha(160)));
                }
            }
        }
        // Held block, swinging forward when placing.
        let since = (now - self.swing) as f32;
        match &self.held {
            Some(h) => h.draw(&p, rect, since, false),
            None => {
                let k = (-since.max(0.0) * 14.0).exp();
                let s = rect.height() * 0.16;
                let o = pos2(rect.right() - s * 1.6, rect.bottom() - s * 1.05) + vec2(-k * s * 0.3, -k * s * 0.25);
                let front = egui::Rect::from_min_size(o, vec2(s, s));
                p.add(egui::Shape::convex_polygon(vec![front.left_top(), front.left_top() + vec2(s * 0.35, -s * 0.3), front.right_top() + vec2(s * 0.35, -s * 0.3), front.right_top()], shade(self.block_color, 1.1), Stroke::NONE));
                p.add(egui::Shape::convex_polygon(vec![front.right_top(), front.right_top() + vec2(s * 0.35, -s * 0.3), front.right_bottom() + vec2(s * 0.35, -s * 0.3), front.right_bottom()], shade(self.block_color, 0.6), Stroke::NONE));
                p.rect_filled(front, 0.0, shade(self.block_color, 0.85));
            }
        }
        // Crosshair.
        for (a, bq) in [(vec2(-9.0, 0.0), vec2(9.0, 0.0)), (vec2(0.0, -9.0), vec2(0.0, 9.0))] {
            p.line_segment([c + a, c + bq], Stroke::new(2.0, Color32::from_white_alpha(220)));
        }
        // HUD (with a shadow so it reads on the bright sky).
        let hud = |at: Pos2, align: egui::Align2, t: String, size: f32, col: Color32| {
            p.text(at + vec2(1.5, 1.5), align, &t, egui::FontId::proportional(size), Color32::from_black_alpha(150));
            p.text(at, align, t, egui::FontId::proportional(size), col);
        };
        let dist = (self.player.pos[2] - 0.5).max(0.0);
        let secs = self.finished.or_else(|| self.started_at.map(|t| now - t)).unwrap_or(0.0);
        hud(rect.left_top() + vec2(20.0, 18.0), egui::Align2::LEFT_TOP, self.mode.name().to_string(), 18.0, Color32::WHITE);
        let goal_txt = self.mode.goal().map(|g| format!(" / {}", g - 2)).unwrap_or_default();
        hud(rect.left_top() + vec2(20.0, 44.0), egui::Align2::LEFT_TOP, format!("{:.0}{goal_txt} blocks · {:.2} s · {} placed · {} falls", dist, secs, self.placed, self.falls), 15.0, Color32::WHITE);
        if secs > 0.5 {
            hud(rect.right_top() + vec2(-20.0, 18.0), egui::Align2::RIGHT_TOP, format!("{:.2} blocks/s", dist / secs), 16.0, Color32::WHITE);
        }
        if self.started_at.is_none() && self.finished.is_none() {
            hud(c + vec2(0.0, -90.0), egui::Align2::CENTER_CENTER, "Walk backwards off the edge with Shift held, look down, right-click to place".into(), 16.0, Color32::WHITE);
            hud(c + vec2(0.0, -64.0), egui::Align2::CENTER_CENTER, "WASD move · Space jump · Shift sneak · Ctrl sprint · R restart · Esc leave".into(), 13.5, Color32::from_white_alpha(210));
        }
        if let Some(t) = self.finished {
            let b = egui::Rect::from_center_size(c, vec2(420.0, 170.0));
            p.rect_filled(b, 14.0, Color32::from_rgba_unmultiplied(14, 18, 26, 230));
            p.rect_stroke(b, 14.0, Stroke::new(1.0, acc));
            hud(b.center_top() + vec2(0.0, 32.0), egui::Align2::CENTER_CENTER, format!("{:.2} s", t), 30.0, acc);
            let best = self.best.map(|bt| if t <= bt { "New best!".to_string() } else { format!("Best {bt:.2} s") }).unwrap_or_else(|| "First time".into());
            hud(b.center_top() + vec2(0.0, 74.0), egui::Align2::CENTER_CENTER, format!("{:.2} blocks/s · {} placed · {}", dist / t.max(0.01), self.placed, best), 15.0, TEXT());
            hud(b.center_bottom() - vec2(0.0, 26.0), egui::Align2::CENTER_CENTER, "R to go again · Esc to leave".into(), 13.0, DIM());
        }
    }
}
