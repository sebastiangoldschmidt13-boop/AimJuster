// SPDX-License-Identifier: MIT
//! Minecraft-style player model from a skin picture (the standard 64x64 layout, or the older
//! 64x32 one). The model is the usual six boxes (head, body, two arms, two legs); each face is drawn
//! pixel by pixel from the skin, so any skin the player drops on the window works. Includes a gray
//! training-dummy skin made in code (the default bot).

use egui::{Color32, Pos2};

#[derive(Clone)]
pub struct Skin {
    px: Vec<[u8; 4]>,
    /// Old 64x32 skins have no own left arm and leg: the right ones are mirrored.
    legacy: bool,
}

impl Skin {
    fn at(&self, x: u32, y: u32) -> [u8; 4] {
        self.px.get((y * 64 + x) as usize).copied().unwrap_or([0, 0, 0, 0])
    }

    /// A skin PNG (64x64 or 64x32).
    pub fn from_png(bytes: &[u8]) -> Result<Skin, String> {
        let img = super::gunsprites::decode(bytes).ok_or("That picture can't be read.")?;
        let [w, h] = img.size;
        if w != 64 || (h != 64 && h != 32) {
            return Err(format!("A Minecraft skin is 64x64 (or 64x32) pixels; this one is {w}x{h}."));
        }
        let mut px = vec![[0u8; 4]; 64 * 64];
        for y in 0..h {
            for x in 0..64 {
                let c = img.pixels[y * 64 + x];
                let [r, g, b, a] = c.to_srgba_unmultiplied();
                px[y * 64 + x] = [r, g, b, a];
            }
        }
        Ok(Skin { px, legacy: h == 32 })
    }

    /// The gray training dummy: light gray cloth with darker seams, a stitched face and a red and
    /// white target on the chest.
    pub fn dummy() -> Skin {
        let mut px = vec![[0u8; 4]; 64 * 64];
        let mut set = |x: u32, y: u32, c: [u8; 3]| px[(y * 64 + x) as usize] = [c[0], c[1], c[2], 255];
        let boxes: [(u32, u32, u32, u32, u32); 6] = [(0, 0, 8, 8, 8), (16, 16, 8, 12, 4), (40, 16, 4, 12, 4), (32, 48, 4, 12, 4), (0, 16, 4, 12, 4), (16, 48, 4, 12, 4)];
        for (u, v, w, h, d) in boxes {
            for (fx, fy, fw, fh) in faces(u, v, w, h, d) {
                for y in 0..fh {
                    for x in 0..fw {
                        let edge = x == 0 || y == 0 || x == fw - 1 || y == fh - 1;
                        let noise = ((x * 7 + y * 13 + fx * 3 + fy) % 5) as u8 * 3;
                        let g = if edge { 112 } else { 158 + noise };
                        set(fx + x, fy + y, [g, g, g.saturating_add(4)]);
                    }
                }
            }
        }
        // Face: two dark stitched eyes and a seam for a mouth (front of the head is at 8,8).
        for (x, y) in [(10, 11), (13, 11), (10, 12), (13, 12)] {
            set(x, y, [60, 60, 66]);
        }
        for x in 10..14 {
            set(x, 14, [96, 96, 100]);
        }
        // Chest target (front of the body is at 20,20, 8x12).
        for y in 0..8 {
            for x in 0..8 {
                let (dx, dy) = (x as f32 - 3.5, y as f32 - 3.5);
                let r = (dx * dx + dy * dy).sqrt();
                let c = if r < 1.3 { [210, 60, 60] } else if r < 2.5 { [235, 235, 235] } else if r < 3.6 { [210, 60, 60] } else { continue };
                set(20 + x, 22 + y, c);
            }
        }
        Skin { px, legacy: false }
    }
}

/// The six face rectangles of a box in the skin layout: top, bottom, right, front, left, back.
fn faces(u: u32, v: u32, w: u32, h: u32, d: u32) -> [(u32, u32, u32, u32); 6] {
    [(u + d, v, w, d), (u + d + w, v, w, d), (u, v + d, d, h), (u + d, v + d, w, h), (u + d + w, v + d, d, h), (u + d + w + d, v + d, w, h)]
}

/// A camera: turns a world point into a screen point (None behind the camera).
pub trait Project {
    /// Screen point and distance from the eye (None behind the camera).
    fn project(&self, q: [f64; 3]) -> Option<(Pos2, f64)>;
    fn eye(&self) -> [f64; 3];
}

/// How the model stands this frame.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Pose {
    /// Walking: arms and legs swing by this (radians).
    pub swing: f64,
    /// 0 standing .. 1 sneaking (Minecraft 1.8's pose: body leaned 0.5 rad forward, arms 0.4 rad
    /// forward, legs 4 px back, the model 0.2 blocks lower).
    pub sneak: f64,
    /// 0 on the ground .. 1 in the air (legs tuck a little, arms lift: a small jump pose).
    pub air: f64,
    /// Attack swing of the right arm, 0..1 through the swing (0 = none).
    pub punch: f64,
}

/// Draw the model standing at `pos` (feet), facing `yaw` (degrees, the game's convention), in
/// `pose`, tinted red by `hurt` (0-1). Every skin pixel is a quad; they go out as one mesh.
pub fn draw<C: Project>(p: &egui::Painter, cam: &C, skin: &Skin, pos: [f64; 3], yaw: f64, pose: Pose, hurt: f32) {
    // 1 skin pixel = 1.8 / 32 blocks (the model is 32 pixels tall).
    let s = 1.8 / 32.0;
    let (sy, cy) = yaw.to_radians().sin_cos();
    // Model axes in the world: +x is the model's left, +z its front.
    let to_world = |m: [f64; 3]| [pos[0] + (m[0] * cy - m[2] * sy) * s, pos[1] + m[1] * s, pos[2] + (m[0] * sy + m[2] * cy) * s];
    // (uv origin, size w h d, box min corner in model pixels, pivot y, swing sign, mirror uv origin)
    let left_arm = if skin.legacy { (40, 16) } else { (32, 48) };
    let left_leg = if skin.legacy { (0, 16) } else { (16, 48) };
    // (uv origin, size, box min corner, pivot y, swing sign, inflate in pixels). The second six are
    // the skin's outer layer (hat, jacket, sleeves, trousers), drawn a little larger, as in the game.
    let mut parts: Vec<((u32, u32), [u32; 3], [f64; 3], f64, f64, f64)> = vec![
        ((0, 0), [8, 8, 8], [-4.0, 24.0, -4.0], 24.0, 0.0, 0.0),
        ((16, 16), [8, 12, 4], [-4.0, 12.0, -2.0], 24.0, 0.0, 0.0),
        ((40, 16), [4, 12, 4], [-8.0, 12.0, -2.0], 22.0, 1.0, 0.0),
        (left_arm, [4, 12, 4], [4.0, 12.0, -2.0], 22.0, -1.0, 0.0),
        ((0, 16), [4, 12, 4], [-4.0, 0.0, -2.0], 12.0, -1.0, 0.0),
        (left_leg, [4, 12, 4], [0.0, 0.0, -2.0], 12.0, 1.0, 0.0),
    ];
    if !skin.legacy {
        parts.extend([
            ((32, 0), [8, 8, 8], [-4.0, 24.0, -4.0], 24.0, 0.0, 0.5),
            ((16, 32), [8, 12, 4], [-4.0, 12.0, -2.0], 24.0, 0.0, 0.25),
            ((40, 32), [4, 12, 4], [-8.0, 12.0, -2.0], 22.0, 1.0, 0.25),
            ((48, 48), [4, 12, 4], [4.0, 12.0, -2.0], 22.0, -1.0, 0.25),
            ((0, 32), [4, 12, 4], [-4.0, 0.0, -2.0], 12.0, -1.0, 0.25),
            ((0, 48), [4, 12, 4], [0.0, 0.0, -2.0], 12.0, 1.0, 0.25),
        ]);
    }
    let mut quads: Vec<(f64, [Pos2; 4], Color32)> = Vec::with_capacity(900);
    let sn = pose.sneak.clamp(0.0, 1.0);
    let air = pose.air.clamp(0.0, 1.0);
    for (idx, ((u, v), [w, h, d], min0, pivot, sw, inflate)) in parts.into_iter().enumerate() {
        // 0 head, 1 body, 2 right arm, 3 left arm, 4 right leg, 5 left leg (outer layer the same).
        let role = idx % 6;
        // Angle around the model x axis at the part's pivot (positive swings the lower end back).
        let a = match role {
            0 => 0.0,
            1 => 0.5 * sn,
            2 => pose.swing * sw - 0.4 * sn - 0.35 * air - (pose.punch * std::f64::consts::PI).sin() * 1.3,
            3 => pose.swing * sw - 0.4 * sn - 0.35 * air,
            _ => pose.swing * sw * (1.0 - 0.6 * air) + if role == 4 { -0.35 } else { 0.25 } * air,
        };
        let (sa, ca) = a.sin_cos();
        // Pose offsets in model pixels (y up, z front): the sneak lowers the upper body 3.55 px
        // (0.2 blocks), the head 1 px more, and moves the legs 4 px back.
        let (oy, oz) = match role {
            0 => (-4.55 * sn, 0.0),
            1..=3 => (-3.55 * sn, 0.0),
            _ => (-0.55 * sn, -4.0 * sn),
        };
        let rot = |m: [f64; 3]| {
            let (y, z) = (m[1] - pivot, m[2]);
            [m[0], pivot + y * ca - z * sa + oy, y * sa + z * ca + oz]
        };
        // An inflated box: same pixels, spread over a slightly bigger box.
        let min = [min0[0] - inflate, min0[1] - inflate, min0[2] - inflate];
        let (gw, gh, gd) = ((w as f64 + 2.0 * inflate) / w as f64, (h as f64 + 2.0 * inflate) / h as f64, (d as f64 + 2.0 * inflate) / d as f64);
        let (wf, hf, df) = (w as f64 * gw, h as f64 * gh, d as f64 * gd);
        let fr = faces(u, v, w, h, d);
        // For each face: (texture rect, corner at texture (0,0), u step, v step, normal, light).
        let faces_3d: [((u32, u32, u32, u32), [f64; 3], [f64; 3], [f64; 3], [f64; 3], f32); 6] = [
            (fr[0], [min[0], min[1] + hf, min[2]], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0], 1.0),
            (fr[1], [min[0], min[1], min[2]], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, -1.0, 0.0], 0.55),
            (fr[2], [min[0], min[1] + hf, min[2]], [0.0, 0.0, 1.0], [0.0, -1.0, 0.0], [-1.0, 0.0, 0.0], 0.75),
            (fr[3], [min[0], min[1] + hf, min[2] + df], [1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0], 0.95),
            (fr[4], [min[0] + wf, min[1] + hf, min[2] + df], [0.0, 0.0, -1.0], [0.0, -1.0, 0.0], [1.0, 0.0, 0.0], 0.75),
            (fr[5], [min[0] + wf, min[1] + hf, min[2]], [-1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, -1.0], 0.65),
        ];
        for ((tx, ty, tw, th), o, du0, dv0, n, light) in faces_3d {
            let g = |v: [f64; 3]| [v[0] * gw, v[1] * gh, v[2] * gd];
            let (du, dv) = (g(du0), g(dv0));
            // Skip faces turned away from the camera (checked at the face's centre).
            let c_m = [o[0] + du[0] * tw as f64 / 2.0 + dv[0] * th as f64 / 2.0, o[1] + du[1] * tw as f64 / 2.0 + dv[1] * th as f64 / 2.0, o[2] + du[2] * tw as f64 / 2.0 + dv[2] * th as f64 / 2.0];
            let tip = [c_m[0] + n[0], c_m[1] + n[1], c_m[2] + n[2]];
            let world_c = to_world(rot(c_m));
            let Some((_, dc)) = cam.project(world_c) else { continue };
            let world_t = to_world(rot(tip));
            let nrm = [world_t[0] - world_c[0], world_t[1] - world_c[1], world_t[2] - world_c[2]];
            let e = cam.eye();
            let eye_dir = [e[0] - world_c[0], e[1] - world_c[1], e[2] - world_c[2]];
            if nrm[0] * eye_dir[0] + nrm[1] * eye_dir[1] + nrm[2] * eye_dir[2] <= 0.0 {
                continue;
            }
            for py in 0..th {
                for pxx in 0..tw {
                    let [r, g, b, al] = skin.at(tx + pxx, ty + py);
                    if al < 128 {
                        continue;
                    }
                    let corner = |a: f64, bb: f64| {
                        let m = [o[0] + du[0] * a + dv[0] * bb, o[1] + du[1] * a + dv[1] * bb, o[2] + du[2] * a + dv[2] * bb];
                        cam.project(to_world(rot(m)))
                    };
                    let (x0, y0) = (pxx as f64, py as f64);
                    let pts = [corner(x0, y0), corner(x0 + 1.0, y0), corner(x0 + 1.0, y0 + 1.0), corner(x0, y0 + 1.0)];
                    if pts.iter().any(|q| q.is_none()) {
                        continue;
                    }
                    let k = light;
                    let (rr, gg, bbb) = (r as f32 * k, g as f32 * k * (1.0 - 0.55 * hurt), b as f32 * k * (1.0 - 0.55 * hurt));
                    let col = Color32::from_rgb(rr.min(255.0) as u8, gg as u8, bbb as u8);
                    quads.push((dc, [pts[0].unwrap().0, pts[1].unwrap().0, pts[2].unwrap().0, pts[3].unwrap().0], col));
                }
            }
        }
    }
    quads.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    // One mesh for the whole model (hundreds of separate shapes cost far more to draw).
    let mut m = egui::Mesh::default();
    m.reserve_triangles(quads.len() * 2);
    m.reserve_vertices(quads.len() * 4);
    for (_, q, col) in quads {
        let i = m.vertices.len() as u32;
        for v in q {
            m.colored_vertex(v, col);
        }
        m.add_triangle(i, i + 1, i + 2);
        m.add_triangle(i, i + 2, i + 3);
    }
    p.add(m);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dummy_skin_has_a_face_and_a_target() {
        let s = Skin::dummy();
        assert_eq!(s.at(10, 11)[0], 60, "an eye");
        assert_eq!(s.at(23, 25), [210, 60, 60, 255], "the target centre");
        assert_eq!(s.at(60, 0)[3], 0, "unused parts stay see-through");
    }

    #[test]
    fn skins_must_be_64_wide() {
        // A 2x2 PNG is refused with a clear message (made with the app's own PNG writer).
        let path = std::env::temp_dir().join(format!("aj-skin-{}.png", std::process::id()));
        assert!(aimjuster::core::png::save_rgba(&path, 2, 2, &[255; 16]));
        let bytes = std::fs::read(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert!(matches!(Skin::from_png(&bytes), Err(e) if e.contains("64x64")));
    }
}
