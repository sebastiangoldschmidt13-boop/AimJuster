// SPDX-License-Identifier: MIT
//! The ghost crosshair: your best run on a round with fixed targets (daily challenges, challenge
//! codes, rank rounds) replayed as a faint crosshair, so you race your own best. Targets appear
//! relative to where you look, so the ghost keeps where its crosshair was RELATIVE to each target
//! and when (seconds since that target showed): the next try shows "best you" flicking into the
//! same target, and a ghost already sitting on the target means best you was faster.
//! Saved as `ghosts/<round>.json` in the data folder, only for a better score.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Samples a second while recording.
pub const RATE: f32 = 30.0;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ghost {
    /// The run's score (only a better score replaces a ghost).
    pub score: f64,
    /// Per target: samples [seconds since it showed, yaw offset, pitch offset] (degrees, crosshair
    /// minus target). Tracking rounds use one long list.
    pub targets: Vec<Vec<[f32; 3]>>,
}

impl Ghost {
    /// Record one sample for target `k` (keeps to about RATE samples a second).
    pub fn record(&mut self, k: usize, tau: f32, dyaw: f32, dpitch: f32) {
        if k > 400 || !tau.is_finite() || !dyaw.is_finite() || !dpitch.is_finite() {
            return;
        }
        while self.targets.len() <= k {
            self.targets.push(Vec::new());
        }
        let list = &mut self.targets[k];
        if list.last().map(|l| tau - l[0] >= 1.0 / RATE || tau < l[0]).unwrap_or(true) {
            list.push([tau, dyaw, dpitch]);
        }
    }

    /// The hit on target `k`: the exact moment, so the ghost's time on it is the real one.
    pub fn finish(&mut self, k: usize, tau: f32, dyaw: f32, dpitch: f32) {
        if k > 400 || !tau.is_finite() || !dyaw.is_finite() || !dpitch.is_finite() {
            return;
        }
        while self.targets.len() <= k {
            self.targets.push(Vec::new());
        }
        self.targets[k].retain(|s| s[0] < tau);
        self.targets[k].push([tau, dyaw, dpitch]);
    }

    /// The ghost as text for a challenge link (docs/play/core.js reads and writes the same):
    /// per target its sample count, the time to hit in 20 ms steps, then the crosshair's offset
    /// from the target every 60 ms, one byte each (`to_byte`). About 450 characters for 20 targets.
    pub fn pack(&self) -> String {
        let mut d = vec![1u8];
        for list in self.targets.iter().filter(|l| !l.is_empty()).take(MAX_TARGETS) {
            let time = list.last().map(|s| s[0]).unwrap_or(0.0);
            let n = ((time / STEP).ceil() as usize).clamp(1, MAX_SAMPLES);
            d.push(n as u8);
            d.push((time / 0.02).round().clamp(1.0, 255.0) as u8);
            for i in 0..n {
                let (x, y) = path_at(list, i as f32 * STEP);
                for v in [x, y] {
                    d.push(to_byte(v));
                }
            }
        }
        b64(&d)
    }

    /// A ghost from a link's text (None if it isn't one).
    pub fn unpack(text: &str) -> Option<Ghost> {
        if text.is_empty() || text.len() > 9000 {
            return None;
        }
        let d = unb64(text)?;
        if d.first() != Some(&1) {
            return None;
        }
        let mut g = Ghost::default();
        let mut p = 1;
        while p + 1 < d.len() {
            let (n, time) = (d[p] as usize, d[p + 1] as f32 * 0.02);
            p += 2;
            if n < 1 || n > MAX_SAMPLES || p + n * 2 > d.len() || g.targets.len() >= MAX_TARGETS {
                return None;
            }
            let mut list: Vec<[f32; 3]> = (0..n).map(|i| [i as f32 * STEP, from_byte(d[p + i * 2]), from_byte(d[p + i * 2 + 1])]).collect();
            p += n * 2;
            list.push([time.max((n - 1) as f32 * STEP), 0.0, 0.0]); // then onto the target
            g.targets.push(list);
        }
        (!g.is_empty()).then_some(g)
    }

    /// Where the ghost's crosshair is for target `k`, `tau` seconds after it showed (offset from
    /// the target), and whether the ghost was already done with that target (then it sits on it).
    pub fn at(&self, k: usize, tau: f32) -> Option<((f32, f32), bool)> {
        let list = self.targets.get(k)?;
        let first = list.first()?;
        if tau <= first[0] {
            return Some(((first[1], first[2]), false));
        }
        let last = list.last()?;
        if tau >= last[0] {
            return Some(((0.0, 0.0), true));
        }
        let i = list.partition_point(|s| s[0] <= tau);
        let (a, b) = (list[i - 1], list[i]);
        let f = ((tau - a[0]) / (b[0] - a[0]).max(1e-4)).clamp(0.0, 1.0);
        Some(((a[1] + (b[1] - a[1]) * f, a[2] + (b[2] - a[2]) * f), false))
    }

    /// How long best you took on target `k` (seconds), if recorded.
    pub fn time_on(&self, k: usize) -> Option<f32> {
        self.targets.get(k).and_then(|l| l.last()).map(|s| s[0])
    }

    pub fn is_empty(&self) -> bool {
        self.targets.iter().all(|t| t.is_empty())
    }
}

const STEP: f32 = 0.06;
const MAX_SAMPLES: usize = 40;
const MAX_TARGETS: usize = 60;

/// An offset of up to 110 degrees in one byte: steps of a hundredth of a degree on the target, about
/// one degree far out (where the crosshair is only passing).
fn to_byte(v: f32) -> u8 {
    let q = (127.0 * (v.abs() / 110.0).sqrt()).round().min(127.0);
    (if v < 0.0 { -q } else { q }) as i8 as u8
}

fn from_byte(b: u8) -> f32 {
    let q = b as i8 as f32 / 127.0;
    110.0 * q * q.abs()
}

fn path_at(list: &[[f32; 3]], t: f32) -> (f32, f32) {
    let (Some(first), Some(last)) = (list.first(), list.last()) else { return (0.0, 0.0) };
    if t <= first[0] {
        return (first[1], first[2]);
    }
    if t >= last[0] {
        return (last[1], last[2]);
    }
    let i = list.partition_point(|s| s[0] < t).max(1);
    let (a, b) = (list[i - 1], list[i]);
    let f = (t - a[0]) / (b[0] - a[0]).max(1e-4);
    (a[1] + (b[1] - a[1]) * f, a[2] + (b[2] - a[2]) * f)
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// Base64 for addresses (no padding).
fn b64(d: &[u8]) -> String {
    let mut out = String::new();
    for c in d.chunks(3) {
        let v = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..=c.len() {
            out.push(B64[(v >> (18 - 6 * i) & 63) as usize] as char);
        }
    }
    out
}

fn unb64(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let (mut buf, mut bits) = (0u32, 0u32);
    for c in s.bytes() {
        buf = (buf << 6 | B64.iter().position(|&b| b == c)? as u32) & 0xFF_FFFF;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits & 255) as u8);
        }
    }
    Some(out)
}

/// Rounds with the same targets every try (only those get a ghost).
pub fn fixed_targets(id: &str, seeded: bool) -> bool {
    seeded && !id.is_empty()
}

/// The ghost's name for a round: the exercise AND its target sequence, so two challenge codes for
/// the same exercise never share a ghost.
pub fn key(id: &str, seed: u64) -> String {
    format!("{id}-s{seed:x}")
}

/// Ghost files kept (dailies would add five a day forever otherwise); the oldest go first.
const KEEP: usize = 80;

fn prune(folder: &Path) {
    let Ok(rd) = std::fs::read_dir(folder) else { return };
    let mut files: Vec<(std::time::SystemTime, PathBuf)> = rd.flatten().filter(|e| e.path().extension().map(|x| x == "json").unwrap_or(false)).filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path()))).collect();
    if files.len() > KEEP {
        files.sort();
        for (_, p) in &files[..files.len() - KEEP] {
            let _ = std::fs::remove_file(p);
        }
    }
}

fn file(dir: &Path, id: &str) -> PathBuf {
    let safe: String = id.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).take(80).collect();
    dir.join("ghosts").join(format!("{safe}.json"))
}

pub fn load(dir: &Path, id: &str) -> Option<Ghost> {
    let g: Ghost = serde_json::from_str(&std::fs::read_to_string(file(dir, id)).ok()?).ok()?;
    (!g.is_empty()).then_some(g)
}

/// Keep the run as the ghost if it beats the saved one. Returns true if saved.
pub fn save_if_better(dir: &Path, id: &str, run: &Ghost) -> bool {
    if run.is_empty() || load(dir, id).map(|g| g.score >= run.score).unwrap_or(false) {
        return false;
    }
    let f = file(dir, id);
    if let Some(p) = f.parent() {
        let _ = std::fs::create_dir_all(p);
    }
    // Rounded to keep the file small.
    let small = Ghost { score: run.score, targets: run.targets.iter().map(|t| t.iter().map(|s| [(s[0] * 1000.0).round() / 1000.0, (s[1] * 100.0).round() / 100.0, (s[2] * 100.0).round() / 100.0]).collect()).collect() };
    let ok = serde_json::to_string(&small).ok().map(|j| std::fs::write(&f, j).is_ok()).unwrap_or(false);
    if let Some(p) = f.parent() {
        prune(p);
    }
    ok
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replays_between_samples_and_sits_on_the_target_after() {
        let mut g = Ghost::default();
        for i in 0..=10 {
            let t = i as f32 * 0.05;
            g.record(0, t, 10.0 - 20.0 * t, 2.0 - 4.0 * t); // flick in over 0.5 s
        }
        g.record(0, 0.51, 0.0, 0.0); // too soon after the last: skipped
        let ((x, y), done) = g.at(0, 0.125).unwrap();
        assert!((x - 7.5).abs() < 0.01 && (y - 1.5).abs() < 0.01 && !done, "{x} {y}");
        assert_eq!(g.at(0, 0.0).unwrap(), ((10.0, 2.0), false));
        assert_eq!(g.at(0, 0.9).unwrap(), ((0.0, 0.0), true), "best you was already there");
        assert!(g.at(3, 0.1).is_none(), "no data for that target");
        assert!((g.time_on(0).unwrap() - 0.5).abs() < 1e-6);
    }

    #[test]
    fn ghosts_travel_in_a_link() {
        let mut g = Ghost::default();
        for k in 0..20 {
            for i in 0..=8 {
                let t = i as f32 * 0.04;
                g.record(k, t, 24.0 * (1.0 - t / 0.35), -6.0 * (1.0 - t / 0.35));
            }
            g.finish(k, 0.35, 0.2, 0.0);
        }
        assert!((g.time_on(3).unwrap() - 0.35).abs() < 1e-6, "the exact hit, not the last frame before it");
        let text = g.pack();
        assert!(text.len() < 500, "{}", text.len());
        let u = Ghost::unpack(&text).unwrap();
        assert_eq!(u.targets.len(), 20);
        assert!((u.time_on(3).unwrap() - 0.35).abs() < 0.011);
        for t in [0.0, 0.1, 0.2, 0.28] {
            let (a, b) = (g.at(3, t).unwrap().0, u.at(3, t).unwrap().0);
            assert!((a.0 - b.0).abs() < 1.0 && (a.1 - b.1).abs() < 1.0, "{t}: {a:?} {b:?}");
        }
        assert!(u.at(3, 0.4).unwrap().1, "done after its time");
        for v in [0.0f32, 0.05, -1.5, 12.0, -31.0, 57.0, -99.0] {
            assert!((from_byte(to_byte(v)) - v).abs() <= 0.02 + v.abs().sqrt() * 0.09, "{v} -> {}", from_byte(to_byte(v)));
        }
        assert!(Ghost::unpack("").is_none() && Ghost::unpack("!!").is_none() && Ghost::unpack("AAAA").is_none() && Ghost::unpack(&text[..text.len() - 5]).is_none());
    }

    #[test]
    fn only_a_better_run_replaces_the_ghost() {
        let dir = std::env::temp_dir().join(format!("aj-ghost-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut a = Ghost { score: 90.0, ..Default::default() };
        a.record(0, 0.0, 5.0, 0.0);
        a.record(0, 0.2, 0.0, 0.0);
        assert!(save_if_better(&dir, "daily-20000", &a));
        let worse = Ghost { score: 80.0, ..a.clone() };
        assert!(!save_if_better(&dir, "daily-20000", &worse));
        let better = Ghost { score: 120.0, ..a.clone() };
        assert!(save_if_better(&dir, "daily-20000", &better));
        assert_eq!(load(&dir, "daily-20000").unwrap().score, 120.0);
        assert!(!save_if_better(&dir, "x", &Ghost::default()), "empty runs aren't kept");
        // Two codes for one exercise keep two ghosts.
        assert_ne!(key("skill-zone-1", 1), key("skill-zone-1", 2));
        assert!(save_if_better(&dir, &key("skill-zone-1", 1), &a) && load(&dir, &key("skill-zone-1", 2)).is_none());
        // Old ghosts are cleaned up.
        for i in 0..KEEP + 5 {
            save_if_better(&dir, &format!("many-{i}"), &a);
        }
        assert_eq!(std::fs::read_dir(dir.join("ghosts")).unwrap().count(), KEEP);
        assert!(file(&dir, "../../evil").to_string_lossy().contains("______evil"), "ids can't leave the folder");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
