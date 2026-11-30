// SPDX-License-Identifier: MIT
//! The guns modelled in Blender (assets/guns, rebuilt by assets/guns/build_guns.py): 9 frames per
//! gun (idle, then the recoil or swing) and 3 muzzle-flash frames, carried inside the exe. Only the
//! chosen gun is decoded and uploaded, once, when a round or the Settings preview needs it.

use std::sync::Arc;

macro_rules! frames {
    ($g:literal) => {
        [
            include_bytes!(concat!("../../assets/guns/", $g, "/f00.png")).as_slice(),
            include_bytes!(concat!("../../assets/guns/", $g, "/f01.png")).as_slice(),
            include_bytes!(concat!("../../assets/guns/", $g, "/f02.png")).as_slice(),
            include_bytes!(concat!("../../assets/guns/", $g, "/f03.png")).as_slice(),
            include_bytes!(concat!("../../assets/guns/", $g, "/f04.png")).as_slice(),
            include_bytes!(concat!("../../assets/guns/", $g, "/f05.png")).as_slice(),
            include_bytes!(concat!("../../assets/guns/", $g, "/f06.png")).as_slice(),
            include_bytes!(concat!("../../assets/guns/", $g, "/f07.png")).as_slice(),
            include_bytes!(concat!("../../assets/guns/", $g, "/f08.png")).as_slice(),
        ]
    };
}
macro_rules! flash {
    ($g:literal) => {
        [
            include_bytes!(concat!("../../assets/guns/", $g, "/flash0.png")).as_slice(),
            include_bytes!(concat!("../../assets/guns/", $g, "/flash1.png")).as_slice(),
            include_bytes!(concat!("../../assets/guns/", $g, "/flash2.png")).as_slice(),
        ]
    };
}

const MANIFEST: &str = include_str!("../../assets/guns/manifest.json");

/// Folder name for a gun index (appearance::GUNS; usize::MAX = the sword).
fn folder(gun: usize) -> Option<&'static str> {
    Some(match gun {
        1 => "pistol",
        2 => "rifle",
        3 => "smg",
        4 => "sniper",
        5 => "shotgun",
        6 => "laser",
        7 => "revolver",
        8 => "marksman",
        9 => "lmg",
        usize::MAX => "sword",
        // The held grass block for bridging.
        x if x == usize::MAX - 1 => "block",
        _ => return None,
    })
}

fn files(name: &str) -> ([&'static [u8]; 9], Option<[&'static [u8]; 3]>) {
    match name {
        "pistol" => (frames!("pistol"), Some(flash!("pistol"))),
        "rifle" => (frames!("rifle"), Some(flash!("rifle"))),
        "smg" => (frames!("smg"), Some(flash!("smg"))),
        "sniper" => (frames!("sniper"), Some(flash!("sniper"))),
        "shotgun" => (frames!("shotgun"), Some(flash!("shotgun"))),
        "laser" => (frames!("laser"), None),
        "revolver" => (frames!("revolver"), Some(flash!("revolver"))),
        "marksman" => (frames!("marksman"), Some(flash!("marksman"))),
        "lmg" => (frames!("lmg"), Some(flash!("lmg"))),
        "block" => (frames!("block"), None),
        _ => (frames!("sword"), None),
    }
}

/// A PNG (palette with transparency, or RGBA) as an egui image.
/// Pictures from outside (skins) are checked before decoding: at most 2048 x 2048 and 32 MB of
/// pixels, so a crafted file can't use up memory (a "decompression bomb").
pub fn decode(bytes: &[u8]) -> Option<egui::ColorImage> {
    let mut dec = png::Decoder::new_with_limits(std::io::Cursor::new(bytes), png::Limits { bytes: 32 * 1024 * 1024 });
    dec.set_transformations(png::Transformations::EXPAND);
    let mut reader = dec.read_info().ok()?;
    let (iw, ih) = (reader.info().width, reader.info().height);
    if iw == 0 || ih == 0 || iw > 2048 || ih > 2048 {
        return None;
    }
    let mut buf = vec![0u8; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buf).ok()?;
    let (w, h) = (info.width as usize, info.height as usize);
    let px = &buf[..info.buffer_size()];
    let rgba: Vec<u8> = match info.color_type {
        png::ColorType::Rgba => px.to_vec(),
        png::ColorType::Rgb => px.chunks_exact(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect(),
        png::ColorType::GrayscaleAlpha => px.chunks_exact(2).flat_map(|c| [c[0], c[0], c[0], c[1]]).collect(),
        png::ColorType::Grayscale => px.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        png::ColorType::Indexed => return None, // EXPAND turns palettes into RGB(A)
    };
    (rgba.len() == w * h * 4).then(|| egui::ColorImage::from_rgba_unmultiplied([w, h], &rgba))
}

#[derive(Clone)]
pub struct GunSprites {
    pub gun: usize,
    pub frames: Vec<egui::TextureHandle>,
    pub flash: Vec<egui::TextureHandle>,
    /// Muzzle point per frame, in the 512 px frame (None for the sword).
    pub muzzle: Vec<[f32; 2]>,
}

impl GunSprites {
    /// Decode and upload one gun (about 10 ms; done once per gun and kept).
    pub fn load(ctx: &egui::Context, gun: usize) -> Option<Arc<GunSprites>> {
        let name = folder(gun)?;
        let (fr, fl) = files(name);
        let tex = |i: usize, b: &[u8], kind: &str| decode(b).map(|img| ctx.load_texture(format!("gun-{name}-{kind}{i}"), img, egui::TextureOptions::LINEAR));
        let frames: Vec<_> = fr.iter().enumerate().filter_map(|(i, b)| tex(i, b, "f")).collect();
        if frames.len() != 9 {
            return None;
        }
        let flash: Vec<_> = fl.map(|f| f.iter().enumerate().filter_map(|(i, b)| tex(i, b, "flash")).collect()).unwrap_or_default();
        let v: serde_json::Value = serde_json::from_str(MANIFEST).ok()?;
        let muzzle = v
            .pointer(&format!("/guns/{name}/muzzle"))
            .and_then(|m| m.as_array())
            .map(|a| a.iter().filter_map(|p| Some([p.get(0)?.as_f64()? as f32, p.get(1)?.as_f64()? as f32])).collect())
            .unwrap_or_default();
        Some(Arc::new(GunSprites { gun, frames, flash, muzzle }))
    }

    /// Where the barrel's tip is on screen for the frame `draw` shows (same placement, mirrored
    /// for the left hand). None for guns without a muzzle (the sword, the block).
    pub fn muzzle_point(&self, rect: egui::Rect, since_shot: f32, left: bool) -> Option<egui::Pos2> {
        let size = (rect.height() * 0.52).min(rect.width() * 0.45);
        let k = (since_shot.max(0.0) * 60.0) as usize;
        let f = if k < self.frames.len() { k } else { 0 };
        let m = self.muzzle.get(f).or_else(|| self.muzzle.first())?;
        let img = egui::Rect::from_min_size(if left { egui::pos2(rect.left(), rect.bottom() - size) } else { egui::pos2(rect.right() - size, rect.bottom() - size) }, egui::vec2(size, size));
        let s = size / 512.0;
        let x = if left { img.right() - m[0] * s } else { img.left() + m[0] * s };
        Some(egui::pos2(x, img.top() + m[1] * s))
    }

    /// Draw it in the lower corner of `rect`: 9 frames at 60 fps after a shot, idle otherwise,
    /// the flash on the first frames. `left` mirrors it to the left hand.
    pub fn draw(&self, p: &egui::Painter, rect: egui::Rect, since_shot: f32, left: bool) {
        let size = (rect.height() * 0.52).min(rect.width() * 0.45);
        let k = (since_shot.max(0.0) * 60.0) as usize;
        let f = if k < self.frames.len() { k } else { 0 };
        let img = egui::Rect::from_min_size(if left { egui::pos2(rect.left(), rect.bottom() - size) } else { egui::pos2(rect.right() - size, rect.bottom() - size) }, egui::vec2(size, size));
        let uv = if left { egui::Rect::from_min_max(egui::pos2(1.0, 0.0), egui::pos2(0.0, 1.0)) } else { egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)) };
        p.image(self.frames[f].id(), img, uv, egui::Color32::WHITE);
        if k < self.flash.len() {
            if let Some(m) = self.muzzle.get(f) {
                let s = size / 512.0;
                let x = if left { img.right() - m[0] * s } else { img.left() + m[0] * s };
                let c = egui::pos2(x, img.top() + m[1] * s);
                let fs = size * 0.42;
                let fr = egui::Rect::from_center_size(c, egui::vec2(fs, fs));
                p.image(self.flash[k].id(), fr, uv, egui::Color32::WHITE);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_gun_frame_decodes_with_transparency() {
        for name in ["pistol", "rifle", "smg", "sniper", "shotgun", "laser", "revolver", "marksman", "lmg", "block", "sword"] {
            let (fr, fl) = files(name);
            for (i, b) in fr.iter().enumerate() {
                let img = decode(b).unwrap_or_else(|| panic!("{name} f{i} decodes"));
                assert_eq!(img.size, [512, 512], "{name} f{i} size");
                assert!(img.pixels.iter().any(|p| p.a() == 0) && img.pixels.iter().any(|p| p.a() == 255), "{name} f{i} has see-through and solid parts");
            }
            if let Some(fl) = fl {
                for b in fl {
                    assert_eq!(decode(b).unwrap().size, [256, 256]);
                }
            }
        }
        let v: serde_json::Value = serde_json::from_str(MANIFEST).unwrap();
        assert_eq!(v.pointer("/guns/rifle/muzzle").unwrap().as_array().unwrap().len(), 9);
    }
}
