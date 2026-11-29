// SPDX-License-Identifier: MIT
//! The AimJuster icon, drawn in code: a crosshair inside an uneven "gain shape" (the polar curve
//! of a directional profile). Used for the window icon and written to `assets/aimjuster.ico`.

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

fn smooth(edge0: f64, edge1: f64, x: f64) -> f64 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Colour (premultiplied-free RGBA, 0..1) at a point of the unit square.
fn shade(x: f64, y: f64) -> [f64; 4] {
    let (cx, cy) = (x - 0.5, y - 0.5);
    // Rounded square mask.
    let half = 0.47;
    let rad = 0.21;
    let qx = (cx.abs() - (half - rad)).max(0.0);
    let qy = (cy.abs() - (half - rad)).max(0.0);
    let outside = (qx * qx + qy * qy).sqrt() - rad;
    if outside > 0.0 {
        return [0.0; 4];
    }
    // Background: deep navy gradient with a faint centre glow.
    let rho = (cx * cx + cy * cy).sqrt();
    let glow = (1.0 - rho / 0.5).max(0.0).powi(2) * 0.18;
    let mut c = [lerp(0.043, 0.078, y) + glow * 0.25, lerp(0.059, 0.106, y) + glow * 0.85, lerp(0.090, 0.165, y) + glow * 0.80, 1.0];
    // Thin inner border.
    let border = smooth(-0.022, -0.012, outside) * (1.0 - smooth(-0.012, -0.004, outside));
    for k in 0..3 {
        c[k] = lerp(c[k], [0.30, 0.95, 0.88][k], border * 0.35);
    }
    // Gain shape: uneven polar curve.
    let theta = cy.atan2(cx);
    let r = 0.285 * (1.0 + 0.13 * (2.0 * (theta - 0.45)).cos() + 0.08 * theta.cos() - 0.05 * theta.sin());
    let fill = 1.0 - smooth(r - 0.004, r + 0.004, rho);
    // Seamless teal→violet sweep around the ring.
    let t = 0.5 * (1.0 - (theta + 0.9).cos());
    let ring_col = [lerp(0.25, 0.62, t), lerp(0.88, 0.45, t), lerp(0.82, 1.0, t)];
    for k in 0..3 {
        c[k] = lerp(c[k], ring_col[k], fill * 0.13);
    }
    let ring = 1.0 - smooth(0.016, 0.026, (rho - r).abs());
    for k in 0..3 {
        c[k] = lerp(c[k], ring_col[k], ring);
    }
    // Crosshair with a centre gap, plus a dot.
    let arm = |a: f64, b: f64| -> f64 {
        let along = a.abs();
        let across = b.abs();
        (1.0 - smooth(0.011, 0.018, across)) * smooth(0.055, 0.065, along) * (1.0 - smooth(0.175, 0.185, along))
    };
    let cross = arm(cx, cy).max(arm(cy, cx));
    let dot = 1.0 - smooth(0.020, 0.028, rho);
    let white = cross.max(dot);
    for k in 0..3 {
        c[k] = lerp(c[k], 0.96, white);
    }
    // Anti-aliased outer edge.
    c[3] = 1.0 - smooth(-0.004, 0.0, outside);
    c
}

/// Render the icon at `size`x`size` with 4x4 supersampling. Returns RGBA bytes.
pub fn render(size: usize) -> Vec<u8> {
    let ss = 4;
    let mut out = vec![0u8; size * size * 4];
    for py in 0..size {
        for px in 0..size {
            let mut acc = [0.0f64; 4];
            for sy in 0..ss {
                for sx in 0..ss {
                    let x = (px as f64 + (sx as f64 + 0.5) / ss as f64) / size as f64;
                    let y = (py as f64 + (sy as f64 + 0.5) / ss as f64) / size as f64;
                    let c = shade(x, y);
                    for k in 0..3 {
                        acc[k] += c[k] * c[3];
                    }
                    acc[3] += c[3];
                }
            }
            let n = (ss * ss) as f64;
            let a = acc[3] / n;
            let i = (py * size + px) * 4;
            for k in 0..3 {
                let v = if acc[3] > 0.0 { acc[k] / acc[3] } else { 0.0 };
                out[i + k] = (v.clamp(0.0, 1.0) * 255.0).round() as u8;
            }
            out[i + 3] = (a.clamp(0.0, 1.0) * 255.0).round() as u8;
        }
    }
    out
}

/// A Windows .ico holding PNG images at the usual sizes.
pub fn ico_bytes() -> Vec<u8> {
    let sizes = [16usize, 20, 24, 32, 40, 48, 64, 96, 128, 256];
    let images: Vec<Vec<u8>> = sizes.iter().map(|&s| crate::core::png::encode_rgba(s, s, &render(s))).collect();
    let mut out = Vec::new();
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&(sizes.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * sizes.len();
    for (s, img) in sizes.iter().zip(&images) {
        let dim = if *s >= 256 { 0u8 } else { *s as u8 };
        out.extend_from_slice(&[dim, dim, 0, 0]);
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&32u16.to_le_bytes());
        out.extend_from_slice(&(img.len() as u32).to_le_bytes());
        out.extend_from_slice(&(offset as u32).to_le_bytes());
        offset += img.len();
    }
    for img in &images {
        out.extend_from_slice(img);
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn icon_is_opaque_in_the_middle_and_clear_in_the_corner() {
        let px = super::render(64);
        let at = |x: usize, y: usize| px[(y * 64 + x) * 4 + 3];
        assert_eq!(at(0, 0), 0);
        assert_eq!(at(32, 32), 255);
        let ico = super::ico_bytes();
        assert_eq!(&ico[0..4], &[0, 0, 1, 0]);
    }
}
