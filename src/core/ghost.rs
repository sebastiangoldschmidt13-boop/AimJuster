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
