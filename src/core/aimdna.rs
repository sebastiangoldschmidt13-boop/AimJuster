// SPDX-License-Identifier: MIT
//! Aim DNA: your aim style read from your training history, for a shareable card. Six traits
//! (0-100) and an archetype from the strongest one (or "All-rounder" when they're close).
//! Needs a few rounds to say anything; it only reads what you've played on this PC.

use crate::core::training::{Mode, Progress, Record};

pub const MIN_ROUNDS: usize = 5;

pub const TRAITS: [&str; 6] = ["Flicking", "Tracking", "Precision", "Speed", "Consistency", "Control"];

#[derive(Debug, Clone, PartialEq)]
pub struct Dna {
    /// TRAITS in order, 0-100.
    pub traits: [f32; 6],
    pub archetype: &'static str,
    pub tagline: &'static str,
    pub rounds: usize,
    pub hours: f64,
    pub best: f64,
}

fn mean(v: &[f64]) -> Option<f64> {
    (!v.is_empty()).then(|| v.iter().sum::<f64>() / v.len() as f64)
}

fn pct(x: f64) -> f32 {
    x.clamp(0.0, 100.0) as f32
}

/// The archetype for a set of traits.
pub fn archetype(t: &[f32; 6]) -> (&'static str, &'static str) {
    let (max_i, max) = t.iter().enumerate().fold((0, f32::MIN), |a, (i, v)| if *v > a.1 { (i, *v) } else { a });
    let min = t.iter().cloned().fold(f32::MAX, f32::min);
    if max - min < 12.0 {
        return ("The All-rounder", "No weak spot: flicks, tracking and control all at one level.");
    }
    match max_i {
        0 => ("The Flicker", "Fast, decisive first flicks: you commit and you land."),
        1 => ("The Tracker", "You stick to targets like glue, smooth through every turn."),
        2 => ("The Sniper", "Small targets, first click, no second chances needed."),
        3 => ("The Speedster", "Target to target before most players react."),
        4 => ("The Machine", "Same score every round: steady, repeatable, reliable."),
        _ => ("The Surgeon", "Barely any overshoot or undershoot: clean, controlled stops."),
    }
}

/// Aim DNA from your history (None until you've played MIN_ROUNDS rounds).
pub fn compute(p: &Progress) -> Option<Dna> {
    compute_from(&p.history)
}

/// Aim DNA from some of your rounds (one month's, say).
pub fn compute_from(h: &[Record]) -> Option<Dna> {
    if h.len() < MIN_ROUNDS {
        return None;
    }
    let flick: Vec<_> = h.iter().filter(|r| r.mode == Mode::Flick).collect();
    let track: Vec<_> = h.iter().filter(|r| r.mode == Mode::Tracking).collect();
    // 100 points = par; 150 and up counts as a full trait.
    let flicking = mean(&flick.iter().map(|r| r.score).collect::<Vec<_>>()).map(|s| s / 1.5).unwrap_or(0.0);
    let tracking = mean(&track.iter().map(|r| r.score).collect::<Vec<_>>()).map(|s| s / 1.5).unwrap_or(0.0);
    let precision = mean(&flick.iter().map(|r| r.first_hit * 100.0).collect::<Vec<_>>()).unwrap_or(0.0);
    // Time to hit per target: 0.25 s and faster is full, 1.0 s and slower is none.
    let speed = mean(&flick.iter().filter(|r| r.time > 0.0).map(|r| (1.0 - (r.time - 0.25) / 0.75) * 100.0).collect::<Vec<_>>()).unwrap_or(0.0);
    // The last 30 rounds: less spread = more consistent.
    let recent: Vec<f64> = h.iter().rev().take(30).map(|r| r.score).collect();
    let m = mean(&recent).unwrap_or(0.0).max(1.0);
    let sd = (recent.iter().map(|s| (s - m).powi(2)).sum::<f64>() / recent.len() as f64).sqrt();
    let consistency = 100.0 - sd / m * 250.0;
    let control = mean(&flick.iter().map(|r| 100.0 - (r.overshoot + r.undershoot) * 100.0).collect::<Vec<_>>()).unwrap_or(0.0);
    let traits = [pct(flicking), pct(tracking), pct(precision), pct(speed), pct(consistency), pct(control)];
    let (archetype, tagline) = archetype(&traits);
    Some(Dna { traits, archetype, tagline, rounds: h.len(), hours: h.iter().map(|r| r.seconds).fold(0.0, |a, b| a + b) / 3600.0, best: h.iter().map(|r| r.score).fold(0.0, f64::max) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::training::Record;

    fn rec(mode: Mode, score: f64, first_hit: f64, time: f64, over: f64) -> Record {
        Record { mode, score, first_hit, time, overshoot: over, seconds: 30.0, ..Default::default() }
    }

    #[test]
    fn needs_a_few_rounds() {
        let mut p = Progress::default();
        p.history = vec![rec(Mode::Flick, 100.0, 0.9, 0.4, 0.1); 4];
        assert!(compute(&p).is_none());
        p.history.push(rec(Mode::Flick, 100.0, 0.9, 0.4, 0.1));
        assert!(compute(&p).is_some());
    }

    #[test]
    fn archetypes_follow_the_strongest_trait() {
        // A great tracker who flicks so-so.
        let mut p = Progress::default();
        for _ in 0..6 {
            p.history.push(rec(Mode::Tracking, 150.0, 0.0, 0.0, 0.0));
            p.history.push(rec(Mode::Flick, 60.0, 0.5, 0.9, 0.4));
        }
        let d = compute(&p).unwrap();
        assert_eq!(d.archetype, "The Tracker", "{:?}", d.traits);
        assert!(d.traits.iter().all(|t| (0.0..=100.0).contains(t)));
        assert!((d.hours - 12.0 * 30.0 / 3600.0).abs() < 1e-9);
        // Everything at one level: All-rounder.
        assert_eq!(archetype(&[70.0, 72.0, 68.0, 75.0, 71.0, 69.0]).0, "The All-rounder");
        assert_eq!(archetype(&[95.0, 40.0, 50.0, 50.0, 50.0, 50.0]).0, "The Flicker");
        assert_eq!(archetype(&[40.0, 40.0, 95.0, 50.0, 50.0, 50.0]).0, "The Sniper");
    }
}
