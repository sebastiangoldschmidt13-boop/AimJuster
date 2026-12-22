// SPDX-License-Identifier: MIT
//! Today's session: a short warm-up before you play (picked from your weakest Aim DNA traits and
//! your game) and the break signal (your scores dropping well below how you started).

use crate::core::aimdna;
use crate::core::training::{Progress, Record, Scenario};

/// Rounds in a warm-up: easy flicks, your two weakest traits, your game, a fast finish.
pub fn warmup(p: &Progress, game_id: &str) -> Vec<Scenario> {
    // One exercise per trait, in TRAITS order.
    const FOR_TRAIT: [&str; 6] = ["skill-flick-2", "skill-track-1", "skill-prec-1", "skill-switch-2", "skill-flick-2", "skill-micro-1"];
    let mut ids: Vec<&str> = vec!["skill-flick-1"];
    match aimdna::compute(p) {
        Some(d) => {
            let mut order: Vec<usize> = (0..6).collect();
            order.sort_by(|a, b| d.traits[*a].total_cmp(&d.traits[*b]));
            for i in order {
                if ids.len() < 3 && !ids.contains(&FOR_TRAIT[i]) {
                    ids.push(FOR_TRAIT[i]);
                }
            }
        }
        None => ids.extend(["skill-track-1", "skill-prec-1"]),
    }
    let game = match game_id {
        "valorant" => "game-val-1",
        "cs2" | "source" => "game-cs2-1",
        "ow2" => "game-ow-1",
        "apex" => "game-apex-1",
        "fortnite" => "game-fn-1",
        "r6" => "game-r6-1",
        "pubg" => "game-pubg-1",
        _ => "skill-flick-2",
    };
    ids.push(if ids.contains(&game) { "skill-click-1" } else { game });
    ids.push("skill-switch-1");
    ids.into_iter().filter_map(Progress::find).collect()
}

/// Your last rounds this session against how the session started: Some(percent lower) when it's
/// time for a break. Each score is compared with your own average on that exercise, so switching
/// to a harder one doesn't count as getting tired. Needs 15 rounds.
pub fn tired(history: &[Record], session_rounds: usize) -> Option<u32> {
    let n = session_rounds.min(history.len());
    if n < 15 {
        return None;
    }
    let level = |r: &Record| -> Option<f64> {
        let v: Vec<f64> = history.iter().filter(|h| h.scenario == r.scenario).map(|h| h.score).collect();
        let m = v.iter().sum::<f64>() / v.len() as f64;
        (v.len() >= 3 && m > 1.0).then_some(r.score / m)
    };
    let session: Vec<f64> = history[history.len() - n..].iter().filter_map(level).collect();
    if session.len() < 12 {
        return None;
    }
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
    let last = mean(&session[session.len() - 5..]);
    let first = mean(&session[..session.len() - 5]);
    let drop = (1.0 - last / first) * 100.0;
    (drop >= 12.0).then_some(drop.round() as u32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::training::Mode;

    fn rec(id: &str, mode: Mode, score: f64) -> Record {
        Record { scenario: id.into(), mode, score, first_hit: 0.9, time: 0.35, ..Default::default() }
    }

    #[test]
    fn the_warmup_trains_what_you_are_weak_at() {
        let mut p = Progress::default();
        let ids = |v: Vec<Scenario>| v.into_iter().map(|s| s.id).collect::<Vec<_>>();
        assert_eq!(ids(warmup(&p, "valorant")), ["skill-flick-1", "skill-track-1", "skill-prec-1", "game-val-1", "skill-switch-1"], "a new player");
        for _ in 0..6 {
            p.history.push(rec("skill-track-1", Mode::Tracking, 30.0)); // weak tracking
            p.history.push(rec("skill-flick-1", Mode::Flick, 150.0));
        }
        let w = ids(warmup(&p, "any"));
        assert_eq!(w.len(), 5);
        assert!(w.contains(&"skill-track-1".to_string()), "{w:?}");
        let mut u = w.clone();
        u.sort();
        u.dedup();
        assert_eq!(u.len(), 5, "five different rounds: {w:?}");
        for g in ["cs2", "source", "ow2", "apex", "fortnite", "r6", "pubg", "minecraft"] {
            assert_eq!(warmup(&p, g).len(), 5, "{g}");
        }
    }

    #[test]
    fn the_break_signal_needs_a_real_drop() {
        let steady: Vec<Record> = (0..20).map(|i| rec("a", Mode::Flick, 100.0 + (i % 3) as f64)).collect();
        assert_eq!(tired(&steady, 20), None);
        let mut worse = steady.clone();
        for r in worse.iter_mut().rev().take(5) {
            r.score = 75.0;
        }
        assert!(tired(&worse, 20).unwrap() >= 20);
        assert_eq!(tired(&worse, 8), None, "too few rounds this session");
        // A harder exercise at your usual level isn't tiredness.
        let mut mixed: Vec<Record> = (0..10).map(|_| rec("hard", Mode::Flick, 60.0)).collect();
        mixed.extend((0..12).map(|_| rec("easy", Mode::Flick, 130.0)));
        mixed.extend((0..5).map(|_| rec("hard", Mode::Flick, 60.0)));
        assert_eq!(tired(&mixed, 17), None);
    }
}
