// SPDX-License-Identifier: MIT
//! Block-game practice (bridging): a small voxel world and a player that moves like Minecraft Java
//! Edition, written from its publicly documented movement rules (no game code or assets):
//! 20 ticks a second; per tick the input adds acceleration (0.1 on the ground, x1.3 sprinting,
//! 0.02 in the air, 0.026 sprinting), the player moves with collisions, then gravity
//! (y: -0.08, x0.98) and friction (x0.546 on normal blocks, x0.91 in the air). Jumping sets the
//! vertical speed to 0.42 (sprint-jumping adds 0.2 forward). Sneaking moves at 0.3x and stops at
//! block edges. That gives 4.317 blocks/s walking, 5.612 sprinting, 1.295 sneaking and a
//! 1.25-block jump, which the tests check.
//!
//! Coordinates: x east, y up, z south; block (i, j, k) fills [i, i+1] x [j, j+1] x [k, k+1].
//! Yaw 0 faces +z and grows turning right; pitch is positive looking down.

use std::collections::HashMap;

pub const TICK: f64 = 0.05;
pub const WIDTH: f64 = 0.6;
pub const HEIGHT: f64 = 1.8;
pub const EYE: f64 = 1.62;
pub const EYE_SNEAK: f64 = 1.54;
pub const REACH: f64 = 4.5;
/// Holding right-click places again every 4 ticks.
pub const PLACE_DELAY: u32 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Block {
    Grass,
    Placed,
    Goal,
}

#[derive(Debug, Clone, Default)]
pub struct World {
    pub blocks: HashMap<(i32, i32, i32), Block>,
}

impl World {
    pub fn solid(&self, x: i32, y: i32, z: i32) -> bool {
        self.blocks.contains_key(&(x, y, z))
    }

    pub fn platform(&mut self, cx: i32, cz: i32, half: i32, y: i32, b: Block) {
        for x in cx - half..=cx + half {
            for z in cz - half..=cz + half {
                self.blocks.insert((x, y, z), b);
            }
        }
    }

    /// Any block overlapping this box?
    fn hits(&self, min: [f64; 3], max: [f64; 3]) -> bool {
        let e = 1e-7;
        for x in (min[0] + e).floor() as i32..=(max[0] - e).floor() as i32 {
            for y in (min[1] + e).floor() as i32..=(max[1] - e).floor() as i32 {
                for z in (min[2] + e).floor() as i32..=(max[2] - e).floor() as i32 {
                    if self.solid(x, y, z) {
                        return true;
                    }
                }
            }
        }
        false
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Input {
    /// +1 forward (W), -1 back (S).
    pub forward: f64,
    /// +1 left (A), -1 right (D).
    pub left: f64,
    pub jump: bool,
    pub sneak: bool,
    pub sprint: bool,
}

#[derive(Debug, Clone)]
pub struct Player {
    /// Feet, centre.
    pub pos: [f64; 3],
    pub vel: [f64; 3],
    pub yaw: f64,
    pub pitch: f64,
    pub on_ground: bool,
    pub sneaking: bool,
    pub sprinting: bool,
}

impl Player {
    pub fn new(pos: [f64; 3], yaw: f64) -> Player {
        Player { pos, vel: [0.0; 3], yaw, pitch: 0.0, on_ground: false, sneaking: false, sprinting: false }
    }

    pub fn eye(&self) -> [f64; 3] {
        [self.pos[0], self.pos[1] + if self.sneaking { EYE_SNEAK } else { EYE }, self.pos[2]]
    }

    fn bbox_at(&self, p: [f64; 3]) -> ([f64; 3], [f64; 3]) {
        let h = WIDTH / 2.0;
        ([p[0] - h, p[1], p[2] - h], [p[0] + h, p[1] + HEIGHT, p[2] + h])
    }

    /// Where the player looks (unit vector).
    pub fn look(&self) -> [f64; 3] {
        let (y, p) = (self.yaw.to_radians(), self.pitch.to_radians());
        [-y.sin() * p.cos(), -p.sin(), y.cos() * p.cos()]
    }

    /// One game tick (1/20 s).
    pub fn tick(&mut self, w: &World, input: Input) {
        self.sneaking = input.sneak;
        // Sprinting needs forward movement and no sneaking.
        self.sprinting = input.sprint && input.forward > 0.0 && !input.sneak;
        let (sy, cy) = self.yaw.to_radians().sin_cos();
        if input.jump && self.on_ground {
            self.vel[1] = 0.42;
            if self.sprinting {
                self.vel[0] -= sy * 0.2;
                self.vel[2] += cy * 0.2;
            }
        }
        let mut fwd = input.forward.clamp(-1.0, 1.0) * 0.98;
        let mut strafe = input.left.clamp(-1.0, 1.0) * 0.98;
        if self.sneaking {
            fwd *= 0.3;
            strafe *= 0.3;
        }
        let slip = if self.on_ground { 0.6 * 0.91 } else { 0.91 };
        let accel = if self.on_ground {
            0.1 * if self.sprinting { 1.3 } else { 1.0 } * (0.16277136 / (slip * slip * slip))
        } else if self.sprinting {
            0.026
        } else {
            0.02
        };
        let d = fwd * fwd + strafe * strafe;
        if d >= 1e-4 {
            let f = accel / d.sqrt().max(1.0);
            let (s, fw) = (strafe * f, fwd * f);
            self.vel[0] += s * cy - fw * sy;
            self.vel[2] += fw * cy + s * sy;
        }
        let mut m = self.vel;
        // Sneaking on the ground: never walk off an edge (shrink the step until there's ground).
        if self.sneaking && self.on_ground {
            let support = |dx: f64, dz: f64| {
                let (mn, mx) = self.bbox_at([self.pos[0] + dx, self.pos[1] - 1.0, self.pos[2] + dz]);
                w.hits(mn, [mx[0], mn[1] + 1.0, mx[2]])
            };
            let step = 0.05;
            let shrink = |v: f64| if v.abs() < step { 0.0 } else { v - step * v.signum() };
            while m[0] != 0.0 && !support(m[0], 0.0) {
                m[0] = shrink(m[0]);
            }
            while m[2] != 0.0 && !support(0.0, m[2]) {
                m[2] = shrink(m[2]);
            }
            while m[0] != 0.0 && m[2] != 0.0 && !support(m[0], m[2]) {
                m[0] = shrink(m[0]);
                m[2] = shrink(m[2]);
            }
        }
        let wanted = m;
        // Move one axis at a time (y, x, z), stopping at blocks.
        for axis in [1usize, 0, 2] {
            let mut p = self.pos;
            p[axis] += m[axis];
            let (mn, mx) = self.bbox_at(p);
            if w.hits(mn, mx) {
                // Slide up to the block face.
                let mut lo = 0.0;
                let mut hi = 1.0;
                for _ in 0..20 {
                    let mid = (lo + hi) / 2.0;
                    let mut q = self.pos;
                    q[axis] += m[axis] * mid;
                    let (a, b) = self.bbox_at(q);
                    if w.hits(a, b) {
                        hi = mid;
                    } else {
                        lo = mid;
                    }
                }
                m[axis] *= lo;
            }
            self.pos[axis] += m[axis];
        }
        self.on_ground = wanted[1] < 0.0 && m[1] > wanted[1];
        if m[0] != wanted[0] {
            self.vel[0] = 0.0;
        }
        if m[2] != wanted[2] {
            self.vel[2] = 0.0;
        }
        if m[1] != wanted[1] {
            self.vel[1] = 0.0;
        }
        self.vel[1] = (self.vel[1] - 0.08) * 0.98;
        self.vel[0] *= slip;
        self.vel[2] *= slip;
    }
}

/// The block the player looks at (within reach) and the face hit, as a normal.
pub fn raycast(w: &World, from: [f64; 3], dir: [f64; 3], reach: f64) -> Option<((i32, i32, i32), (i32, i32, i32))> {
    let mut cell = [from[0].floor() as i32, from[1].floor() as i32, from[2].floor() as i32];
    let step: [i32; 3] = [dir[0].signum() as i32, dir[1].signum() as i32, dir[2].signum() as i32];
    let mut t_max = [0.0f64; 3];
    let mut t_delta = [0.0f64; 3];
    for a in 0..3 {
        if dir[a].abs() < 1e-12 {
            t_max[a] = f64::INFINITY;
            t_delta[a] = f64::INFINITY;
        } else {
            let next = if dir[a] > 0.0 { cell[a] as f64 + 1.0 } else { cell[a] as f64 };
            t_max[a] = (next - from[a]) / dir[a];
            t_delta[a] = 1.0 / dir[a].abs();
        }
    }
    let mut normal = (0, 0, 0);
    loop {
        if w.solid(cell[0], cell[1], cell[2]) {
            return Some(((cell[0], cell[1], cell[2]), normal));
        }
        let a = if t_max[0] < t_max[1] && t_max[0] < t_max[2] { 0 } else if t_max[1] < t_max[2] { 1 } else { 2 };
        if t_max[a] > reach {
            return None;
        }
        cell[a] += step[a];
        t_max[a] += t_delta[a];
        normal = match a {
            0 => (-step[0], 0, 0),
            1 => (0, -step[1], 0),
            _ => (0, 0, -step[2]),
        };
    }
}

/// Place a block against the face the player looks at. Returns the new block, or None when there
/// is nothing in reach or the spot is inside the player.
pub fn place(w: &mut World, p: &Player, b: Block) -> Option<(i32, i32, i32)> {
    let (hit, n) = raycast(w, p.eye(), p.look(), REACH)?;
    if n == (0, 0, 0) {
        return None;
    }
    let c = (hit.0 + n.0, hit.1 + n.1, hit.2 + n.2);
    if w.solid(c.0, c.1, c.2) {
        return None;
    }
    let (mn, mx) = p.bbox_at(p.pos);
    // (A small tolerance: after landing the feet can sit a hair inside the block below.)
    let e = 1e-4;
    let inside = (c.0 as f64) < mx[0] - e && (c.0 + 1) as f64 > mn[0] + e && (c.1 as f64) < mx[1] - e && (c.1 + 1) as f64 > mn[1] + e && (c.2 as f64) < mx[2] - e && (c.2 + 1) as f64 > mn[2] + e;
    if inside {
        return None;
    }
    w.blocks.insert(c, b);
    Some(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat() -> World {
        let mut w = World::default();
        w.platform(0, 0, 60, -1, Block::Grass);
        w
    }

    fn settle(p: &mut Player, w: &World) {
        for _ in 0..40 {
            p.tick(w, Input::default());
        }
    }

    fn speed(input: Input) -> f64 {
        let w = flat();
        let mut p = Player::new([0.5, 0.0, 0.5], 0.0);
        settle(&mut p, &w);
        for _ in 0..60 {
            p.tick(&w, input);
        }
        let z0 = p.pos[2];
        for _ in 0..20 {
            p.tick(&w, input);
        }
        p.pos[2] - z0 // blocks in one second
    }

    #[test]
    fn walking_sprinting_and_sneaking_speeds_match_the_game() {
        let walk = speed(Input { forward: 1.0, ..Default::default() });
        let sprint = speed(Input { forward: 1.0, sprint: true, ..Default::default() });
        let sneak = speed(Input { forward: 1.0, sneak: true, ..Default::default() });
        assert!((walk - 4.317).abs() < 0.02, "walk {walk}");
        assert!((sprint - 5.612).abs() < 0.03, "sprint {sprint}");
        assert!((sneak - 1.295).abs() < 0.02, "sneak {sneak}");
    }

    #[test]
    fn a_jump_is_one_and_a_quarter_blocks() {
        let w = flat();
        let mut p = Player::new([0.5, 0.0, 0.5], 0.0);
        settle(&mut p, &w);
        let mut top = 0.0f64;
        p.tick(&w, Input { jump: true, ..Default::default() });
        for _ in 0..20 {
            top = top.max(p.pos[1]);
            p.tick(&w, Input::default());
        }
        assert!((top - 1.2522).abs() < 0.01, "jump height {top}");
        assert!(p.on_ground && p.pos[1].abs() < 1e-6, "lands again");
    }

    #[test]
    fn sneaking_stops_at_the_edge_and_walking_falls_off() {
        let mut w = World::default();
        w.platform(0, 0, 0, -1, Block::Grass); // one block under (0, 0)
        let mut p = Player::new([0.5, 0.0, 0.5], 0.0);
        settle(&mut p, &w);
        for _ in 0..60 {
            p.tick(&w, Input { forward: 1.0, sneak: true, ..Default::default() });
        }
        assert!(p.on_ground && p.pos[1] > -0.01, "still standing");
        assert!(p.pos[2] > 1.2 && p.pos[2] < 1.31, "leaning over the edge, z {}", p.pos[2]);
        for _ in 0..30 {
            p.tick(&w, Input { forward: 1.0, ..Default::default() });
        }
        assert!(p.pos[1] < -0.5, "walks off and falls");
    }

    #[test]
    fn looking_down_at_the_edge_places_a_block_ahead() {
        let mut w = World::default();
        w.platform(0, 0, 0, -1, Block::Grass);
        let mut p = Player::new([0.5, 0.0, 0.5], 180.0); // facing north, back to +z
        settle(&mut p, &w);
        for _ in 0..60 {
            p.tick(&w, Input { forward: -1.0, sneak: true, ..Default::default() }); // walk back to the +z edge
        }
        p.pitch = 82.0; // bridging angle: just past the top corner of the edge block
        let c = place(&mut w, &p, Block::Placed);
        assert_eq!(c, Some((0, -1, 1)), "the bridge block goes behind, under the edge");
        assert_eq!(place(&mut w, &Player { pitch: -80.0, ..p.clone() }, Block::Placed), None, "nothing in reach above");
    }

    #[test]
    fn raycast_reports_the_face() {
        let mut w = World::default();
        w.blocks.insert((0, 0, 3), Block::Grass);
        let hit = raycast(&w, [0.5, 0.5, 0.5], [0.0, 0.0, 1.0], 4.5);
        assert_eq!(hit, Some(((0, 0, 3), (0, 0, -1))));
        assert_eq!(raycast(&w, [0.5, 0.5, 0.5], [0.0, 0.0, 1.0], 2.0), None);
    }
}
