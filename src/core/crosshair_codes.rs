// SPDX-License-Identifier: MIT
//! Crosshair codes of the games, to and from AimJuster's crosshair.
//!
//! Formats follow open-source implementations (checked 2026-11-30):
//! - VALORANT profile codes: key table and defaults as in LilyBergonzat/Crosshair
//!   (src/util/CrosshairUtil.ts), cross-checked with two other parsers and real codes.
//! - Counter-Strike share codes: base-57 alphabet, checksum and byte layouts as in akiver's
//!   csgo-sharecode 7.0.1 (src/share-code.ts, src/crosshair.ts, src/legacy-crosshair.ts,
//!   doc/code_layout.md). CS2 takes the new `CS…` code since its 30 Sept 2026 update; older
//!   `CSGO-…` codes are still read.
//! - Minecraft Java: the 15×15 sprite `textures/gui/sprites/hud/crosshair.png` (1.20.2 and
//!   newer) and pack.mcmeta format numbers from minecraft.wiki / misode/mcmeta.
//!
//! Each game measures its crosshair a little differently, so sizes are close, not identical.

use crate::core::crosshair::{Crosshair, Lines, Mode};
use std::path::{Path, PathBuf};

// ------------------------------------------------------------------ VALORANT

/// VALORANT's colour list (index = `c` value; 8 = custom from `u`).
pub const VALORANT_COLOURS: [[u8; 3]; 8] = [[255, 255, 255], [0, 255, 0], [127, 255, 0], [223, 255, 0], [255, 255, 0], [0, 255, 255], [255, 0, 255], [255, 0, 0]];

fn num(v: f32) -> String {
    let r = (v * 1000.0).round() / 1000.0;
    if (r - r.round()).abs() < 1e-6 {
        format!("{}", r.round() as i64)
    } else {
        let s = format!("{r:.3}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

/// VALORANT's own defaults (what a key means when the code leaves it out).
fn valorant_defaults() -> Crosshair {
    Crosshair {
        mode: Mode::Lines,
        color: [255, 255, 255],
        outline: true,
        outline_thickness: 1.0,
        outline_alpha: 0.5,
        outline_color: [0, 0, 0],
        dot: false,
        dot_size: 2.0,
        dot_alpha: 1.0,
        inner: Lines { show: true, length: 6.0, thickness: 2.0, gap: 3.0, alpha: 0.8 },
        outer: Lines { show: true, length: 2.0, thickness: 2.0, gap: 10.0, alpha: 0.35 },
        t_style: false,
        painted: Crosshair::default().painted,
    }
}

/// A VALORANT crosshair profile code for the primary crosshair. Lines only (VALORANT has no
/// painted or T-shaped crosshairs); firing and movement error are switched off so it stays as
/// drawn.
pub fn valorant_encode(c: &Crosshair) -> String {
    let d = valorant_defaults();
    let mut t: Vec<String> = vec!["0".into(), "P".into()];
    let mut kv = |k: &str, v: String| {
        t.push(k.into());
        t.push(v);
    };
    match VALORANT_COLOURS.iter().position(|x| *x == c.color) {
        Some(0) => {}
        Some(i) => kv("c", i.to_string()),
        None => {
            kv("c", "8".into());
            kv("u", format!("{:02X}{:02X}{:02X}FF", c.color[0], c.color[1], c.color[2]));
            kv("b", "1".into());
        }
    }
    if !c.outline {
        kv("h", "0".into());
    } else {
        let th = c.outline_thickness.round().clamp(1.0, 6.0);
        if th != d.outline_thickness {
            kv("t", num(th));
        }
        if (c.outline_alpha - d.outline_alpha).abs() > 1e-3 {
            kv("o", num(c.outline_alpha.clamp(0.0, 1.0)));
        }
    }
    if c.dot {
        kv("d", "1".into());
        let z = c.dot_size.round().clamp(1.0, 6.0);
        if z != d.dot_size {
            kv("z", num(z));
        }
        if (c.dot_alpha - 1.0).abs() > 1e-3 {
            kv("a", num(c.dot_alpha.clamp(0.0, 1.0)));
        }
    }
    kv("f", "0".into());
    for (prefix, l, dl, max_gap) in [("0", &c.inner, &d.inner, 20.0), ("1", &c.outer, &d.outer, 40.0)] {
        if !l.show {
            kv(&format!("{prefix}b"), "0".into());
            continue;
        }
        let th = l.thickness.round().clamp(0.0, 10.0);
        let len = l.length.round().clamp(0.0, 20.0);
        let gap = l.gap.round().clamp(0.0, max_gap);
        if th != dl.thickness {
            kv(&format!("{prefix}t"), num(th));
        }
        if len != dl.length {
            kv(&format!("{prefix}l"), num(len));
        }
        if gap != dl.gap {
            kv(&format!("{prefix}o"), num(gap));
        }
        if (l.alpha - dl.alpha).abs() > 1e-3 {
            kv(&format!("{prefix}a"), num(l.alpha.clamp(0.0, 1.0)));
        }
        // Static: no movement or firing error.
        if prefix == "1" {
            kv("1m", "0".into());
        }
        kv(&format!("{prefix}f"), "0".into());
    }
    t.join(";")
}

/// Read a VALORANT profile code (the primary crosshair).
pub fn valorant_decode(code: &str) -> Result<Crosshair, String> {
    let code = code.trim();
    let tokens: Vec<&str> = code.split(';').map(|s| s.trim()).collect();
    if tokens.first().copied() != Some("0") {
        return Err("A VALORANT crosshair code starts with \"0;\" (Settings → Crosshair → Export Profile Code).".into());
    }
    let mut c = valorant_defaults();
    let mut section = "";
    let mut custom: Option<[u8; 3]> = None;
    let mut colour_idx: Option<usize> = None;
    let mut custom_flag = false;
    let mut i = 1;
    let mut seen_primary = false;
    while i < tokens.len() {
        let k = tokens[i];
        if matches!(k, "P" | "A" | "S") {
            section = k;
            seen_primary |= k == "P";
            i += 1;
            continue;
        }
        let Some(v) = tokens.get(i + 1).copied() else { break };
        i += 2;
        if section != "P" {
            continue;
        }
        let f = || v.parse::<f32>().map_err(|_| format!("\"{k};{v}\" isn't a number."));
        match k {
            "c" => colour_idx = Some(f()? as usize),
            "u" => {
                let hex = v.trim_start_matches('#');
                if hex.len() >= 6 {
                    let b = |j: usize| u8::from_str_radix(&hex[j..j + 2], 16).ok();
                    if let (Some(r), Some(g), Some(bb)) = (b(0), b(2), b(4)) {
                        custom = Some([r, g, bb]);
                    }
                }
            }
            "b" => custom_flag = f()? >= 0.5,
            "h" => c.outline = f()? >= 0.5,
            "t" => c.outline_thickness = f()?.clamp(1.0, 6.0),
            "o" => c.outline_alpha = f()?.clamp(0.0, 1.0),
            "d" => c.dot = f()? >= 0.5,
            "z" => c.dot_size = f()?.clamp(1.0, 6.0),
            "a" => c.dot_alpha = f()?.clamp(0.0, 1.0),
            "0b" => c.inner.show = f()? >= 0.5,
            "0t" => c.inner.thickness = f()?.clamp(0.0, 10.0),
            "0l" => c.inner.length = f()?.clamp(0.0, 20.0),
            "0o" => c.inner.gap = f()?.clamp(0.0, 20.0),
            "0a" => c.inner.alpha = f()?.clamp(0.0, 1.0),
            "1b" => c.outer.show = f()? >= 0.5,
            "1t" => c.outer.thickness = f()?.clamp(0.0, 10.0),
            "1l" => c.outer.length = f()?.clamp(0.0, 20.0),
            "1o" => c.outer.gap = f()?.clamp(0.0, 40.0),
            "1a" => c.outer.alpha = f()?.clamp(0.0, 1.0),
            _ => {} // firing / movement error, fade, spectate: not part of how it looks
        }
    }
    if !seen_primary && tokens.len() > 1 {
        return Err("No primary crosshair (\"P\") in this code.".into());
    }
    c.color = match (colour_idx, custom) {
        (Some(8), Some(u)) => u,
        (None, Some(u)) if custom_flag => u,
        (Some(i), _) if i < 8 => VALORANT_COLOURS[i],
        (None, _) => VALORANT_COLOURS[0],
        _ => custom.unwrap_or(VALORANT_COLOURS[0]),
    };
    Ok(c)
}

// ------------------------------------------------------------------ Counter-Strike

const CS_ALPHABET: &[u8; 57] = b"ABCDEFGHJKLMNOPQRSTUVWXYZabcdefhijkmnopqrstuvwxyz23456789";

/// Base-57 text (least significant character first) to an N-byte big-endian number.
fn cs_decode_bytes(chars: &str, n: usize) -> Option<Vec<u8>> {
    let mut bytes = vec![0u8; n];
    for ch in chars.bytes().rev() {
        let digit = CS_ALPHABET.iter().position(|&a| a == ch)? as u32;
        // bytes = bytes * 57 + digit
        let mut carry = digit;
        for b in bytes.iter_mut().rev() {
            let v = *b as u32 * 57 + carry;
            *b = (v & 0xFF) as u8;
            carry = v >> 8;
        }
        if carry != 0 {
            return None; // too big for the format
        }
    }
    Some(bytes)
}

fn cs_encode_bytes(bytes: &[u8], chars: usize) -> String {
    let mut num = bytes.to_vec();
    let mut out = String::with_capacity(chars);
    for _ in 0..chars {
        // num, rem = divmod(num, 57)
        let mut rem = 0u32;
        for b in num.iter_mut() {
            let v = (rem << 8) | *b as u32;
            *b = (v / 57) as u8;
            rem = v % 57;
        }
        out.push(CS_ALPHABET[rem as usize] as char);
    }
    out
}

fn cs_checksum(bytes: &[u8]) -> u8 {
    (bytes[1..].iter().map(|&b| b as u32).sum::<u32>() % 256) as u8
}

/// A CS2 share code (the `CS…` code CS2 uses since 30 Sept 2026), drawn as a static cross.
pub fn cs2_encode(c: &Crosshair) -> String {
    let mut b = [0u8; 32];
    b[1] = 1; // version
    let h: u16 = 1080;
    b[2..4].copy_from_slice(&h.to_le_bytes());
    let style = 4u8; // Static Cross
    let dot = c.dot as u8;
    let t = c.t_style as u8;
    b[4] = style | (dot << 6) | (t << 7);
    let a = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
    let alpha = if c.inner.show { c.inner.alpha } else { c.dot_alpha };
    b[5..9].copy_from_slice(&[c.color[0], c.color[1], c.color[2], a(alpha)]);
    b[9..13].copy_from_slice(&[c.outline_color[0], c.outline_color[1], c.outline_color[2], a(c.outline_alpha)]);
    let thickness = if c.inner.show { c.inner.thickness } else { c.dot_size };
    let th = (thickness.round() as i32).clamp(0, 32) as u8;
    b[13] = th | ((c.outline as u8) << 6);
    let gap = (c.inner.gap.round() as i32).clamp(-3840, 3840) as i16;
    b[14..16].copy_from_slice(&gap.to_le_bytes());
    b[16] = if c.inner.show { (c.inner.length.round() as i32).clamp(0, 255) as u8 } else { 0 };
    b[17] = 181; // dynamic spread limit (unused by a static style)
    // split distance 3, inner alpha 1.0, outer alpha 0.35, split ratio 0, scope colour off
    let split: u32 = 3 | (100 << 7) | (5 << 14);
    b[18..22].copy_from_slice(&split.to_le_bytes());
    b[22] = 90; // scope dot scale 1.0
    b[0] = cs_checksum(&b);
    format!("CS{}", cs_encode_bytes(&b, 44))
}

/// CS2's colour presets for `cl_crosshaircolor` 0..4 in the old codes (5 = own RGB).
const CS_COLOURS: [[u8; 3]; 5] = [[250, 50, 50], [50, 250, 50], [250, 250, 50], [50, 50, 250], [50, 250, 250]];

/// Read a CS2 or CS:GO crosshair share code.
pub fn cs2_decode(code: &str) -> Result<Crosshair, String> {
    let s: String = code.trim().chars().filter(|c| !c.is_whitespace()).collect();
    let bytes = if let Some(body) = s.strip_prefix("CSGO") {
        let body: String = body.chars().filter(|&c| c != '-').collect();
        if body.len() != 25 {
            return Err("A CS:GO-style code has 25 letters after \"CSGO-\".".into());
        }
        cs_decode_bytes(&body, 18).ok_or("That code has letters CS doesn't use.")?
    } else if let Some(body) = s.strip_prefix("CS") {
        if body.len() != 44 {
            return Err("A CS2 crosshair code is \"CS\" and 44 letters.".into());
        }
        cs_decode_bytes(body, 32).ok_or("That code has letters CS doesn't use.")?
    } else {
        return Err("A Counter-Strike crosshair code starts with \"CS\" (or \"CSGO-\" for older ones).".into());
    };
    if bytes[0] != cs_checksum(&bytes) {
        return Err("The code's check number doesn't match: it may be mistyped.".into());
    }
    let mut c = Crosshair { outer: Lines { show: false, ..Lines::default() }, ..Crosshair::default() };
    let alpha = |x: u8| x as f32 / 255.0;
    match (bytes.len(), bytes[1]) {
        (32, 1) => {
            let b4 = bytes[4];
            c.dot = b4 & 0x40 != 0;
            c.t_style = b4 & 0x80 != 0;
            c.color = [bytes[5], bytes[6], bytes[7]];
            c.inner.alpha = alpha(bytes[8]);
            c.dot_alpha = c.inner.alpha;
            c.outline_color = [bytes[9], bytes[10], bytes[11]];
            c.outline_alpha = alpha(bytes[12]);
            c.inner.thickness = (bytes[13] & 0x3F) as f32;
            c.dot_size = c.inner.thickness.max(1.0);
            c.outline = bytes[13] >> 6 != 0;
            c.outline_thickness = 1.0;
            c.inner.gap = (i16::from_le_bytes([bytes[14], bytes[15]]) as f32).max(0.0);
            c.inner.length = bytes[16] as f32;
            c.inner.show = c.inner.length > 0.0 && c.inner.thickness > 0.0 && (b4 & 0x1F) != 6;
        }
        (18, 1) => {
            // CS:GO units: sizes are roughly doubled into screen pixels at 1080p.
            let gap = bytes[2] as i8 as f32 / 10.0;
            c.outline_thickness = (bytes[3] as f32 / 2.0).clamp(1.0, 6.0);
            let custom = [bytes[4], bytes[5], bytes[6]];
            let a = alpha(bytes[7]);
            let colour_idx = (bytes[10] & 0x07) as usize;
            c.outline = bytes[10] & 0x08 != 0;
            let thickness = bytes[12] as f32 / 10.0;
            let b13 = bytes[13];
            c.dot = b13 & 0x10 != 0;
            let use_alpha = b13 & 0x40 != 0;
            c.t_style = b13 & 0x80 != 0;
            let size = bytes[14] as f32 / 10.0;
            c.color = if colour_idx == 5 { custom } else { CS_COLOURS[colour_idx.min(4)] };
            c.inner.alpha = if use_alpha { a } else { 1.0 };
            c.dot_alpha = c.inner.alpha;
            c.outline_alpha = 1.0;
            c.inner.thickness = (thickness * 2.0).round().max(1.0);
            c.dot_size = c.inner.thickness;
            c.inner.length = (size * 2.0).round();
            c.inner.gap = (gap + 4.0).round().max(0.0);
            c.inner.show = c.inner.length > 0.0;
        }
        (18, 3) | (18, 4) => {
            let v4 = bytes[1] == 4;
            let b2 = bytes[2];
            c.dot = b2 & 0x40 != 0;
            c.t_style = b2 & 0x80 != 0;
            c.color = [bytes[3], bytes[4], bytes[5]];
            c.inner.alpha = alpha(bytes[6]);
            c.dot_alpha = c.inner.alpha;
            c.inner.gap = bytes[7] as f32;
            c.inner.length = bytes[8] as f32;
            let bits = u32::from_le_bytes([bytes[10], bytes[11], bytes[12], bytes[13]]);
            c.inner.thickness = ((bits >> 23) & 0x1F) as f32;
            c.dot_size = c.inner.thickness.max(1.0);
            c.outline = if v4 { (bits >> 28) & 0x3 != 0 } else { b2 & 0x20 != 0 };
            c.outline_alpha = 1.0;
            c.outline_thickness = 1.0;
            c.inner.show = c.inner.length > 0.0;
        }
        (_, v) => return Err(format!("This code uses a crosshair format AimJuster doesn't know (version {v}).")),
    }
    c.mode = Mode::Lines;
    Ok(c)
}

/// Console lines for the current CS2 (paste into the console, or into autoexec.cfg).
pub fn cs2_console(c: &Crosshair) -> String {
    let a = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!(
        "cl_crosshairstyle 4; cl_crosshair_screen_height 1080; cl_crosshair_length {}; cl_crosshair_thickness {}; cl_crosshair_gap {}; cl_crosshairdot {}; cl_crosshair_t {}; cl_crosshair_drawoutline {}; cl_crosshaircolor_r {}; cl_crosshaircolor_g {}; cl_crosshaircolor_b {}; cl_crosshaircolor_a {}; cl_crosshairoutline_r {}; cl_crosshairoutline_g {}; cl_crosshairoutline_b {}; cl_crosshairoutline_a {}",
        if c.inner.show { c.inner.length.round() as i32 } else { 0 },
        c.inner.thickness.round() as i32,
        c.inner.gap.round() as i32,
        c.dot as u8,
        c.t_style as u8,
        c.outline as u8,
        c.color[0],
        c.color[1],
        c.color[2],
        a(c.inner.alpha),
        c.outline_color[0],
        c.outline_color[1],
        c.outline_color[2],
        a(c.outline_alpha),
    )
}

// ------------------------------------------------------------------ Overwatch 2

/// The values to set in Overwatch 2's advanced reticle options (it has no codes).
pub fn overwatch_settings(c: &Crosshair) -> Vec<(String, String)> {
    let pct = |x: f32| format!("{}%", (x.clamp(0.0, 1.0) * 100.0).round() as i32);
    let kind = if !c.inner.show && c.dot { "Dot" } else { "Crosshair" };
    let mut v = vec![
        ("Type".to_string(), kind.to_string()),
        ("Show Accuracy".into(), "Off".into()),
        ("Color".into(), format!("#{:02X}{:02X}{:02X}", c.color[0], c.color[1], c.color[2])),
    ];
    if c.inner.show {
        v.push(("Thickness".into(), num(c.inner.thickness)));
        v.push(("Crosshair Length".into(), num(c.inner.length)));
        v.push(("Center Gap".into(), num(c.inner.gap)));
        v.push(("Opacity".into(), pct(c.inner.alpha)));
    }
    v.push(("Outline Opacity".into(), if c.outline { pct(c.outline_alpha) } else { "0%".into() }));
    if c.outline {
        v.push(("Outline Thickness".into(), num(c.outline_thickness)));
    }
    if c.dot {
        v.push(("Dot Size".into(), num(c.dot_size)));
        v.push(("Dot Opacity".into(), pct(c.dot_alpha)));
    }
    v.push(("Scale With Resolution".into(), "On".into()));
    v
}

// ------------------------------------------------------------------ Minecraft

/// Minecraft Java's resource pack folder, if Minecraft is installed in the usual place.
pub fn minecraft_dir() -> Option<PathBuf> {
    let base = if cfg!(windows) {
        dirs::config_dir().map(|d| d.join(".minecraft"))
    } else if cfg!(target_os = "macos") {
        dirs::home_dir().map(|d| d.join("Library/Application Support/minecraft"))
    } else {
        dirs::home_dir().map(|d| d.join(".minecraft"))
    }?;
    if base.is_dir() {
        Some(base.join("resourcepacks"))
    } else {
        None
    }
}

/// pack.mcmeta for Java 1.20.2 (format 18) through 26.3 (format 97).
pub const MINECRAFT_MCMETA: &str = r#"{
  "pack": {
    "description": "Your crosshair from AimJuster",
    "pack_format": 18,
    "supported_formats": [18, 97],
    "min_format": 18,
    "max_format": 97
  }
}
"#;

/// The 15×15 crosshair sprite (cut to Minecraft's size, centred). Second value: was anything cut?
pub fn minecraft_sprite(c: &Crosshair) -> (Vec<u8>, bool) {
    let r = c.raster(c.extent().max(15));
    let off = (r.size - 15) / 2;
    let mut out = vec![0u8; 15 * 15 * 4];
    let mut cut = false;
    for y in 0..r.size {
        for x in 0..r.size {
            let px = r.pixel(x, y);
            let inside = x >= off && x < off + 15 && y >= off && y < off + 15;
            if inside {
                let i = ((y - off) * 15 + (x - off)) * 4;
                out[i..i + 4].copy_from_slice(&px);
            } else if px[3] > 0 {
                cut = true;
            }
        }
    }
    (out, cut)
}

/// Write the resource pack folder "AimJuster Crosshair" into `dir` and return its path.
pub fn minecraft_write_pack(c: &Crosshair, dir: &Path) -> Result<PathBuf, String> {
    let pack = dir.join("AimJuster Crosshair");
    let tex = pack.join("assets").join("minecraft").join("textures").join("gui").join("sprites").join("hud");
    std::fs::create_dir_all(&tex).map_err(|e| format!("Couldn't create the pack folder: {e}"))?;
    std::fs::write(pack.join("pack.mcmeta"), MINECRAFT_MCMETA).map_err(|e| format!("Couldn't write pack.mcmeta: {e}"))?;
    let (sprite, _cut) = minecraft_sprite(c);
    if !crate::core::png::save_rgba(&tex.join("crosshair.png"), 15, 15, &sprite) {
        return Err("Couldn't write crosshair.png.".into());
    }
    // pack.png: the crosshair, big, on a dark tile (the icon in Minecraft's pack list).
    let mut icon = vec![0u8; 64 * 64 * 4];
    for y in 0..64 {
        for x in 0..64 {
            let (sx, sy) = (x * 15 / 64, y * 15 / 64);
            let s = &sprite[(sy * 15 + sx) * 4..(sy * 15 + sx) * 4 + 4];
            let a = s[3] as u32;
            let bg = [24u32, 28, 36];
            let i = (y * 64 + x) * 4;
            for k in 0..3 {
                icon[i + k] = ((s[k] as u32 * a + bg[k] * (255 - a)) / 255) as u8;
            }
            icon[i + 3] = 255;
        }
    }
    let _ = crate::core::png::save_rgba(&pack.join("pack.png"), 64, 64, &icon);
    Ok(pack)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valorant_reads_real_codes() {
        // Small solid cyan cross, no outlines, outer lines hidden.
        let c = valorant_decode("0;P;c;5;h;0;0l;4;0o;2;0a;1;0f;0;1b;0").unwrap();
        assert_eq!(c.color, [0, 255, 255]);
        assert!(!c.outline && !c.dot && !c.outer.show);
        assert_eq!((c.inner.length, c.inner.thickness, c.inner.gap, c.inner.alpha), (4.0, 2.0, 2.0, 1.0));
        // A white dot with a full outline, all lines hidden.
        let d = valorant_decode("0;P;o;1;d;1;0b;0;1b;0").unwrap();
        assert!(d.dot && !d.inner.show && !d.outer.show);
        assert_eq!(d.color, [255, 255, 255]);
        assert_eq!(d.outline_alpha, 1.0);
        // Custom colour.
        let s = valorant_decode("0;P;c;8;u;F0FF00FF;o;1;b;1;0t;8;0l;2;0v;2;0o;4;0a;1;0f;0;1o;5;1a;1;1m;0;1f;0").unwrap();
        assert_eq!(s.color, [0xF0, 0xFF, 0x00]);
        assert_eq!((s.inner.thickness, s.inner.length, s.inner.gap), (8.0, 2.0, 4.0));
        assert_eq!((s.outer.gap, s.outer.alpha), (5.0, 1.0));
        // Sections after the primary don't change it.
        let x = valorant_decode("0;s;1;P;c;5;h;0;m;1;0l;4;0o;2;0a;1;0f;0;1b;0;S;c;4;o;1").unwrap();
        assert_eq!(x.color, [0, 255, 255]);
        assert!(valorant_decode("hello").is_err());
    }

    #[test]
    fn valorant_round_trip() {
        let mut c = Crosshair::default();
        c.color = [12, 200, 99];
        c.dot = true;
        c.dot_size = 3.0;
        c.outer.show = true;
        c.outer.gap = 12.0;
        let code = valorant_encode(&c);
        assert!(code.starts_with("0;P;c;8;u;0CC863FF"), "{code}");
        let back = valorant_decode(&code).unwrap();
        assert_eq!(back.color, c.color);
        assert_eq!(back.inner, c.inner);
        assert_eq!(back.outer, c.outer);
        assert_eq!((back.dot, back.dot_size, back.outline, back.outline_alpha), (true, 3.0, c.outline, c.outline_alpha));
        assert_eq!(valorant_encode(&valorant_defaults()), "0;P;f;0;0f;0;1m;0;1f;0");
    }

    #[test]
    fn cs_base57_matches_published_vectors() {
        // From csgo-sharecode's tests (exported by CS / built to hit every field).
        let cases: [(&str, &[u8]); 3] = [
            ("CSGO-Cn37R-YE7vo-pLCAL-aURmZ-z6zkG", &[105, 1, 243, 4, 175, 81, 213, 137, 6, 30, 109, 84, 12, 244, 46, 0, 0, 0]),
            ("CSGO-LibdP-VCVEd-ESayK-rSivi-2UBtG", &[107, 1, 10, 2, 50, 250, 50, 200, 7, 30, 161, 53, 5, 6, 50, 0, 0, 0]),
            ("CSGO-G8oAC-RyvWc-Hi3CZ-voSwn-QJbfE", &[72, 4, 72, 124, 57, 57, 255, 25, 7, 181, 3, 26, 0, 26, 0, 3, 0, 0]),
        ];
        for (code, bytes) in cases {
            let body: String = code[4..].chars().filter(|&c| c != '-').collect();
            assert_eq!(cs_decode_bytes(&body, 18).unwrap(), bytes, "{code}");
            assert_eq!(cs_encode_bytes(bytes, 25), body);
        }
        let mut v1 = vec![206u8, 1, 0, 3, 66, 255, 0, 0, 255, 0, 0, 0, 255, 1, 0, 0, 5, 181, 3, 114, 1, 0, 90];
        v1.resize(32, 0);
        assert_eq!(cs_decode_bytes("vbPubOq37zTGqtsPTP5QTrp5CB4xFXiKRLfzJsm49ZRe", 32).unwrap(), v1);
        assert_eq!(cs_encode_bytes(&v1, 44), "vbPubOq37zTGqtsPTP5QTrp5CB4xFXiKRLfzJsm49ZRe");
    }

    #[test]
    fn cs2_reads_codes_from_the_game() {
        // Exported by CS2 1.41.8.8: red, dot, thickness 1, length 5, gap 0, no outline.
        let c = cs2_decode("CSvbPubOq37zTGqtsPTP5QTrp5CB4xFXiKRLfzJsm49ZRe").unwrap();
        assert_eq!(c.color, [255, 0, 0]);
        assert!(c.dot && !c.outline && !c.t_style);
        assert_eq!((c.inner.thickness, c.inner.length, c.inner.gap), (1.0, 5.0, 0.0));
        // Hand-made to exercise every field: T style, outline mode 2, gap -7 (shown as 0 here).
        let h = cs2_decode("CSAB6Oby2JUDOrBRy4jRcsR6JOQdhbszKF9GuKQGhKVwAc").unwrap();
        assert!(h.t_style && h.outline && !h.dot);
        assert_eq!(h.color, [10, 20, 30]);
        assert_eq!(h.outline_color, [40, 50, 60]);
        assert_eq!((h.inner.thickness, h.inner.length), (12.0, 255.0));
        // Old CS:GO code: colour 5 = own RGB, outline, dot, T.
        let g = cs2_decode("CSGO-Cn37R-YE7vo-pLCAL-aURmZ-z6zkG").unwrap();
        assert_eq!(g.color, [175, 81, 213]);
        assert!(g.outline && g.dot && g.t_style);
        // legacy-v4.
        let v4 = cs2_decode("CSGO-G8oAC-RyvWc-Hi3CZ-voSwn-QJbfE").unwrap();
        assert_eq!(v4.color, [124, 57, 57]);
        assert_eq!((v4.inner.gap, v4.inner.length, v4.inner.thickness), (25.0, 7.0, 20.0));
        assert!(v4.dot && v4.outline);
        // A typo breaks the check number.
        assert!(cs2_decode("CSvbPubOq37zTGqtsPTP5QTrp5CB4xFXiKRLfzJsm49ZRf").is_err());
        assert!(cs2_decode("nope").is_err());
    }

    #[test]
    fn cs2_round_trip() {
        let mut c = Crosshair::default();
        c.color = [40, 255, 120];
        c.dot = true;
        c.t_style = true;
        c.inner = Lines { show: true, length: 7.0, thickness: 3.0, gap: 4.0, alpha: 0.8 };
        let code = cs2_encode(&c);
        assert!(code.starts_with("CS") && code.len() == 46, "{code}");
        let back = cs2_decode(&code).unwrap();
        assert_eq!(back.color, c.color);
        assert_eq!((back.inner.length, back.inner.thickness, back.inner.gap), (7.0, 3.0, 4.0));
        assert!((back.inner.alpha - 0.8).abs() < 0.01);
        assert!(back.dot && back.t_style && back.outline == c.outline);
    }

    #[test]
    fn minecraft_sprite_is_15_and_centred() {
        let c = Crosshair::default();
        let (px, cut) = minecraft_sprite(&c);
        assert_eq!(px.len(), 15 * 15 * 4);
        assert!(!cut);
        // The default has a gap: the centre pixel is empty, arms are drawn.
        assert_eq!(px[(7 * 15 + 7) * 4 + 3], 0);
        assert!(px.chunks(4).any(|p| p[3] > 0));
        let big = Crosshair { inner: Lines { length: 20.0, ..Lines::default() }, ..Crosshair::default() };
        assert!(minecraft_sprite(&big).1, "a 20 px arm doesn't fit Minecraft's 15×15");
        let dir = std::env::temp_dir().join(format!("aj-mc-{}", std::process::id()));
        let p = minecraft_write_pack(&c, &dir).unwrap();
        assert!(p.join("pack.mcmeta").is_file());
        assert!(p.join("assets/minecraft/textures/gui/sprites/hud/crosshair.png").is_file());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn overwatch_card_lists_the_values() {
        let v = overwatch_settings(&Crosshair::default());
        assert!(v.iter().any(|(k, val)| k == "Color" && val == "#00FFFF"));
        assert!(v.iter().any(|(k, _)| k == "Center Gap"));
    }
}
