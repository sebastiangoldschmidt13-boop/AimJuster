// SPDX-License-Identifier: MIT
//! Drawing the block world (bridging and duels): the camera, the sky and the void, and every block
//! face that faces the camera, farthest first, with a 4x4 pixel texture on near blocks.

use aimjuster::core::mcphys::{Block, World};
use egui::{pos2, Color32, Pos2, Stroke};

#[derive(Clone, Copy)]
pub struct Cam {
    pub eye: [f64; 3],
    pub right: [f64; 3],
    pub up: [f64; 3],
    pub fwd: [f64; 3],
    pub centre: Pos2,
    pub focal: f64,
    pub pitch: f64,
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

impl Cam {
    /// Eye position, yaw and pitch (the game's convention: positive pitch looks down), 70° tall view.
    pub fn new(rect: egui::Rect, eye: [f64; 3], yaw: f64, pitch: f64) -> Cam {
        let (sy, cy) = yaw.to_radians().sin_cos();
        let (sp, cp) = pitch.to_radians().sin_cos();
        let fwd = [-sy * cp, -sp, cy * cp];
        let right = [-cy, 0.0, -sy];
        let up = [right[1] * fwd[2] - right[2] * fwd[1], right[2] * fwd[0] - right[0] * fwd[2], right[0] * fwd[1] - right[1] * fwd[0]];
        let focal = (rect.height() as f64 / 2.0) / 35f64.to_radians().tan();
        Cam { eye, right, up, fwd, centre: rect.center(), focal, pitch }
    }

    pub fn to_cam(&self, q: [f64; 3]) -> [f64; 3] {
        let d = [q[0] - self.eye[0], q[1] - self.eye[1], q[2] - self.eye[2]];
        [dot(d, self.right), dot(d, self.up), dot(d, self.fwd)]
    }

    pub fn screen(&self, v: [f64; 3]) -> Pos2 {
        pos2(self.centre.x + (v[0] / v[2] * self.focal) as f32, self.centre.y - (v[1] / v[2] * self.focal) as f32)
    }
}

impl super::mcskin::Project for Cam {
    fn project(&self, q: [f64; 3]) -> Option<(Pos2, f64)> {
        let v = self.to_cam(q);
        (v[2] > 0.05).then(|| (self.screen(v), (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()))
    }
    fn eye(&self) -> [f64; 3] {
        self.eye
    }
}

pub const SKY_LOW: Color32 = Color32::from_rgb(192, 216, 255);

/// Blue sky above the horizon, a dark void below.
pub fn sky(p: &egui::Painter, rect: egui::Rect, cam: &Cam) {
    let horizon = cam.centre.y - (cam.pitch.to_radians().tan() * cam.focal).clamp(-1e5, 1e5) as f32;
    let hy = horizon.clamp(rect.top(), rect.bottom());
    let top = Color32::from_rgb(120, 167, 255);
    let mut m = egui::Mesh::default();
    for (q, col) in [(rect.left_top(), top), (rect.right_top(), top), (pos2(rect.right(), hy), SKY_LOW), (pos2(rect.left(), hy), SKY_LOW)] {
        m.colored_vertex(q, col);
    }
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(egui::Shape::mesh(m));
    if hy < rect.bottom() {
        p.rect_filled(egui::Rect::from_min_max(pos2(rect.left(), hy), rect.max), 0.0, Color32::from_rgb(28, 36, 64));
    }
}

/// Every visible block face, farthest first. `placed` colours the player's own blocks.
pub fn blocks(p: &egui::Painter, world: &World, cam: &Cam, placed: Color32) {
    let eye = cam.eye;
    let fog = |col: Color32, dist: f64| {
        let k = ((dist - 12.0) / 40.0).clamp(0.0, 0.85) as f32;
        let mix = |a: u8, b: u8| (a as f32 * (1.0 - k) + b as f32 * k) as u8;
        Color32::from_rgb(mix(col.r(), SKY_LOW.r()), mix(col.g(), SKY_LOW.g()), mix(col.b(), SKY_LOW.b()))
    };
    let shade = |col: Color32, k: f32| Color32::from_rgb((col.r() as f32 * k).min(255.0) as u8, (col.g() as f32 * k).min(255.0) as u8, (col.b() as f32 * k).min(255.0) as u8);
    let mut faces: Vec<(f64, Vec<Pos2>, Color32)> = Vec::new();
    const DIRS: [([i32; 3], f32); 6] = [([0, 1, 0], 1.0), ([0, -1, 0], 0.5), ([1, 0, 0], 0.8), ([-1, 0, 0], 0.8), ([0, 0, 1], 0.65), ([0, 0, -1], 0.65)];
    let near = 0.05;
    for (&(x, y, z), &b) in &world.blocks {
        let centre = [x as f64 + 0.5, y as f64 + 0.5, z as f64 + 0.5];
        let d2c = (centre[0] - eye[0]).powi(2) + (centre[1] - eye[1]).powi(2) + (centre[2] - eye[2]).powi(2);
        if d2c > 70.0 * 70.0 {
            continue;
        }
        for (n, light) in DIRS {
            if world.solid(x + n[0], y + n[1], z + n[2]) {
                continue;
            }
            let fc = [centre[0] + n[0] as f64 * 0.5, centre[1] + n[1] as f64 * 0.5, centre[2] + n[2] as f64 * 0.5];
            if dot([n[0] as f64, n[1] as f64, n[2] as f64], [eye[0] - fc[0], eye[1] - fc[1], eye[2] - fc[2]]) <= 0.0 {
                continue;
            }
            let (u, v) = match n {
                [0, _, 0] => ([0.5, 0.0, 0.0], [0.0, 0.0, 0.5]),
                [_, 0, 0] => ([0.0, 0.5, 0.0], [0.0, 0.0, 0.5]),
                _ => ([0.5, 0.0, 0.0], [0.0, 0.5, 0.0]),
            };
            let corner = |a: f64, bb: f64| [fc[0] + u[0] * a + v[0] * bb, fc[1] + u[1] * a + v[1] * bb, fc[2] + u[2] * a + v[2] * bb];
            let quad = [corner(-1.0, -1.0), corner(1.0, -1.0), corner(1.0, 1.0), corner(-1.0, 1.0)];
            let cv: Vec<[f64; 3]> = quad.iter().map(|&q| cam.to_cam(q)).collect();
            let base = match (b, n[1]) {
                (Block::Grass, 1) => Color32::from_rgb(106, 170, 64),
                (Block::Grass, _) => Color32::from_rgb(134, 96, 67),
                (Block::Goal, _) => Color32::from_rgb(240, 194, 60),
                (Block::Placed, _) => placed,
            };
            let d2 = (fc[0] - eye[0]).powi(2) + (fc[1] - eye[1]).powi(2) + (fc[2] - eye[2]).powi(2);
            if d2 < 12.0 * 12.0 && cv.iter().all(|q| q[2] >= near) {
                // Near faces: a 4x4 pixel texture (fixed small shade changes; grass sides keep a green top row).
                for gy in 0..4 {
                    for gx in 0..4 {
                        let (a0, b0) = (-1.0 + gx as f64 * 0.5, -1.0 + gy as f64 * 0.5);
                        let sub = [corner(a0, b0), corner(a0 + 0.5, b0), corner(a0 + 0.5, b0 + 0.5), corner(a0, b0 + 0.5)];
                        let h = (x.wrapping_mul(73856093) ^ y.wrapping_mul(19349663) ^ z.wrapping_mul(83492791) ^ (gx * 7 + gy * 31 + n[0] * 3 + n[1] * 5 + n[2] * 11)) as u32;
                        let k = 0.9 + 0.1 * ((h.wrapping_mul(2654435761) >> 28) as f32 / 15.0);
                        let col = if b == Block::Grass && n[1] == 0 && gy == 3 { Color32::from_rgb(106, 170, 64) } else { base };
                        faces.push((d2 - 0.001, sub.iter().map(|&q| cam.screen(cam.to_cam(q))).collect(), fog(shade(col, light * k), d2.sqrt())));
                    }
                }
                continue;
            }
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
            faces.push((d2, clipped.iter().map(|&q| cam.screen(q)).collect(), fog(shade(base, light), d2.sqrt())));
        }
    }
    faces.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    for (_, pts, col) in faces {
        p.add(egui::Shape::convex_polygon(pts, col, Stroke::NONE));
    }
}

/// A HUD line with a shadow, so it reads on the bright sky.
pub fn hud(p: &egui::Painter, at: Pos2, align: egui::Align2, t: &str, size: f32, col: Color32) {
    p.text(at + egui::vec2(1.5, 1.5), align, t, egui::FontId::proportional(size), Color32::from_black_alpha(150));
    p.text(at, align, t, egui::FontId::proportional(size), col);
}
