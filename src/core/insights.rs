// SPDX-License-Identifier: MIT
//! What your saved rounds say about you: the time of day you aim best, your Aim DNA a month ago
//! beside today's, your year in aim, and the miss map of one round. Everything is worked out on
//! this PC from training.json, and says nothing until there are enough rounds to mean it.

use crate::core::aimdna::{self, Dna};
use crate::core::training::{civil_from_days, days_from_civil, Progress, Record};

fn mean(v: &[f64]) -> f64 {
    v.iter().sum::<f64>() / v.len().max(1) as f64
}

// ------------------------------------------------------------------ best time of day

/// Parts of the day: name, first hour, hour it ends (night goes past midnight).
pub const PARTS: [(&str, u8, u8); 4] = [("morning", 5, 12), ("afternoon", 12, 18), ("evening", 18, 23), ("night", 23, 5)];
/// A part of the day counts from this many rounds, on this many different days.
pub const PART_ROUNDS: usize = 12;
pub const PART_DAYS: usize = 3;

pub fn part_of(hour: u8) -> usize {
    PARTS.iter().position(|(_, a, b)| if a < b { (*a..*b).contains(&hour) } else { hour >= *a || hour < *b }).unwrap_or(3)
}

#[derive(Debug, Clone, PartialEq)]
pub enum BestTime {
    /// Rounds so far in each part of the day (only rounds whose hour is known).
    NeedMore([usize; 4]),
    /// Enough rounds, no clear difference.
    Same,
    /// The part you aim best in and how many percent better than the rest of your day.
    Best { part: usize, percent: u32 },
}

/// Each round against your own average on that exercise, so playing harder ones in the evening
/// doesn't count against the evening. A winner needs to be at least 3% better and clearly outside
/// the spread of your scores.
pub fn best_time(h: &[Record]) -> BestTime {
    let mut sums: std::collections::HashMap<&str, (f64, usize)> = Default::default();
    for r in h.iter().filter(|r| r.hour.is_some()) {
        let e = sums.entry(r.scenario.as_str()).or_default();
        e.0 += r.score;
        e.1 += 1;
    }
    let mut parts: [Vec<f64>; 4] = Default::default();
    let mut days: [std::collections::HashSet<i64>; 4] = Default::default();
    let mut count = [0usize; 4];
    for r in h {
        let Some(hour) = r.hour else { continue };
        let i = part_of(hour);
        count[i] += 1;
        let (sum, n) = sums[r.scenario.as_str()];
        let avg = sum / n as f64;
        if n >= 3 && avg > 1.0 {
            parts[i].push(r.score / avg);
            // Rounds after midnight belong to the evening before.
            days[i].insert(if hour < 5 { r.day - 1 } else { r.day });
        }
    }
    let ready: Vec<usize> = (0..4).filter(|i| parts[*i].len() >= PART_ROUNDS && days[*i].len() >= PART_DAYS).collect();
    if ready.len() < 2 {
        return BestTime::NeedMore(count);
    }
    let best = ready.iter().copied().max_by(|a, b| mean(&parts[*a]).total_cmp(&mean(&parts[*b]))).unwrap();
    let rest: Vec<f64> = ready.iter().filter(|i| **i != best).flat_map(|i| parts[*i].iter().copied()).collect();
    let var = |v: &[f64]| {
        let m = mean(v);
        v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (v.len() as f64 - 1.0) / v.len() as f64
    };
    let (a, b) = (mean(&parts[best]), mean(&rest));
    let gain = a / b - 1.0;
    let error = (var(&parts[best]) + var(&rest)).sqrt();
    if gain >= 0.03 && a - b > 2.5 * error {
        BestTime::Best { part: best, percent: (gain * 100.0).round() as u32 }
    } else {
        BestTime::Same
    }
}

// ------------------------------------------------------------------ then and now

/// "Now" is your last 14 days, "then" the 30 days that ended a month ago.
pub const NOW_DAYS: i64 = 14;
pub const THEN_FROM: i64 = 60;
pub const THEN_TO: i64 = 30;

#[derive(Debug, Clone, PartialEq)]
pub enum ThenNow {
    /// Days until there's a "then" to compare with (0: play a few more rounds now).
    Wait(i64),
    Both(Box<(Dna, Dna)>),
}

pub fn then_now(p: &Progress, today: i64) -> ThenNow {
    let part = |from: i64, to: i64| aimdna::compute_from(&p.history.iter().filter(|r| (from..=to).contains(&r.day)).cloned().collect::<Vec<_>>());
    let then = part(today - THEN_FROM, today - THEN_TO);
    let now = part(today - NOW_DAYS + 1, today);
    match (then, now) {
        (Some(a), Some(b)) => ThenNow::Both(Box::new((a, b))),
        (None, _) => {
            // The day your fifth recent round becomes a month old.
            let day = p.history.iter().filter(|r| r.day > today - THEN_TO).nth(aimdna::MIN_ROUNDS - 1).map(|r| r.day).unwrap_or(today);
            ThenNow::Wait((day + THEN_TO - today).max(1))
        }
        (Some(_), None) => ThenNow::Wait(0),
    }
}

// ------------------------------------------------------------------ your year

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Year {
    pub year: i64,
    pub rounds: usize,
    pub hours: f64,
    pub days: usize,
    /// Most days in a row with at least one round.
    pub streak: usize,
    /// The exercise played most, and how often.
    pub favourite: (String, usize),
    /// Biggest improvement: exercise, average of the first three rounds, of the last three.
    pub improved: Option<(String, f64, f64)>,
    /// The best score and where.
    pub best: (String, f64),
}

/// Your rounds in one calendar year (None: fewer than MIN_ROUNDS).
pub fn year(p: &Progress, y: i64) -> Option<Year> {
    let (from, to) = (days_from_civil(y, 1, 1), days_from_civil(y + 1, 1, 1));
    let h: Vec<&Record> = p.history.iter().filter(|r| (from..to).contains(&r.day)).collect();
    if h.len() < aimdna::MIN_ROUNDS {
        return None;
    }
    let mut days: Vec<i64> = h.iter().map(|r| r.day).collect();
    days.sort();
    days.dedup();
    let (mut streak, mut run) = (1, 1);
    for w in days.windows(2) {
        run = if w[1] == w[0] + 1 { run + 1 } else { 1 };
        streak = streak.max(run);
    }
    let mut by: std::collections::BTreeMap<&str, Vec<&Record>> = Default::default();
    for r in &h {
        by.entry(&r.scenario).or_default().push(r);
    }
    let fav = by.values().max_by_key(|v| v.len()).unwrap();
    let three = |v: &[&Record]| mean(&v.iter().map(|r| r.score).collect::<Vec<_>>());
    let improved = by
        .values()
        .filter(|v| v.len() >= 6)
        .map(|v| (v[0].name.clone(), three(&v[..3]), three(&v[v.len() - 3..])))
        .filter(|(_, a, b)| *a > 1.0 && *b > *a * 1.02)
        .max_by(|x, y| (x.2 / x.1).total_cmp(&(y.2 / y.1)));
    let best = h.iter().max_by(|a, b| a.score.total_cmp(&b.score)).unwrap();
    Some(Year {
        year: y,
        rounds: h.len(),
        hours: h.iter().map(|r| r.seconds).fold(0.0, |a, b| a + b) / 3600.0,
        days: days.len(),
        streak,
        favourite: (fav[0].name.clone(), fav.len()),
        improved,
        best: (best.name.clone(), best.score),
    })
}

/// The year to show: this one, or last year's during January.
pub fn year_to_show(today: i64) -> i64 {
    let (y, m, _) = civil_from_days(today);
    if m == 1 { y as i64 - 1 } else { y as i64 }
}

// ------------------------------------------------------------------ miss map

/// First clicks of a round by where they went (offsets along and across the flick, degrees).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Misses {
    pub hit: usize,
    pub past: usize,
    pub short: usize,
    pub side: usize,
}

pub fn misses(offsets: &[(f32, f32)], radius: f64) -> Misses {
    let mut m = Misses::default();
    for (along, across) in offsets {
        let r = radius as f32;
        if along.hypot(*across) <= r {
            m.hit += 1;
        } else if along.abs() < across.abs() {
            m.side += 1;
        } else if *along > 0.0 {
            m.past += 1;
        } else {
            m.short += 1;
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::training::Mode;

    fn rec(id: &str, day: i64, hour: Option<u8>, score: f64) -> Record {
        Record { scenario: id.into(), name: id.into(), day, hour, score, mode: Mode::Flick, first_hit: 0.8, time: 0.5, seconds: 36.0, ..Default::default() }
    }

    #[test]
    fn best_time_needs_enough_rounds_and_a_clear_difference() {
        // Old rounds without an hour say nothing.
        assert_eq!(best_time(&vec![rec("a", 1, None, 100.0); 90]), BestTime::NeedMore([0; 4]));
        let play = |evening: f64| {
            let mut h = vec![];
            for d in 0..5 {
                for k in 0..4 {
                    let wobble = (k as f64 - 1.5) * 4.0;
                    h.push(rec("easy", d, Some(9), 120.0 + wobble));
                    // The evening plays the harder exercise too: that must not count against it.
                    h.push(rec("easy", d, Some(20), 120.0 * evening + wobble));
                    h.push(rec("hard", d, Some(9), 60.0 + wobble));
                    h.push(rec("hard", d, Some(20), 60.0 * evening + wobble));
                    h.push(rec("hard", d, Some(20), 60.0 * evening - wobble));
                }
            }
            h
        };
        match best_time(&play(1.12)) {
            BestTime::Best { part, percent } => assert!(PARTS[part].0 == "evening" && (10..=14).contains(&percent), "{part} {percent}"),
            x => panic!("{x:?}"),
        }
        assert_eq!(best_time(&play(1.0)), BestTime::Same);
        assert!(matches!(best_time(&play(1.12)[..20]), BestTime::NeedMore(_)), "too few days");
        assert_eq!((part_of(4), part_of(5), part_of(12), part_of(18), part_of(23)), (3, 0, 1, 2, 3));
    }

    #[test]
    fn then_and_now_waits_for_a_month() {
        let mut p = Progress::default();
        p.history = (0..6).map(|_| rec("a", 100, None, 60.0)).collect();
        assert_eq!(then_now(&p, 100), ThenNow::Wait(30));
        assert_eq!(then_now(&p, 120), ThenNow::Wait(10));
        assert_eq!(then_now(&p, 130), ThenNow::Wait(0), "a month later: play a few rounds now");
        p.history.extend((0..6).map(|_| rec("a", 131, None, 120.0)));
        match then_now(&p, 131) {
            ThenNow::Both(b) => assert!(b.1.traits[0] > b.0.traits[0] + 30.0 && b.0.rounds == 6),
            x => panic!("{x:?}"),
        }
    }

    #[test]
    fn a_year_counts_its_own_days_only() {
        let jan = days_from_civil(2026, 1, 1);
        let mut p = Progress::default();
        assert!(year(&p, 2026).is_none());
        p.history.push(rec("old", jan - 1, None, 999.0));
        for (i, d) in [0, 1, 2, 9, 10, 40].iter().enumerate() {
            p.history.push(rec("a", jan + d, None, 80.0 + 10.0 * i as f64));
        }
        p.history.push(rec("b", days_from_civil(2027, 1, 1), None, 500.0));
        let y = year(&p, 2026).unwrap();
        assert_eq!((y.rounds, y.days, y.streak), (6, 6, 3));
        assert_eq!(y.favourite, ("a".into(), 6));
        assert_eq!(y.best.1, 130.0);
        assert_eq!(y.improved, Some(("a".into(), 90.0, 120.0)));
        assert_eq!(year_to_show(jan + 5), 2025);
        assert_eq!(year_to_show(jan + 340), 2026);
    }

    #[test]
    fn misses_by_direction() {
        let m = misses(&[(0.1, 0.1), (2.0, 0.3), (-2.0, 0.1), (0.2, 1.5), (0.0, -1.4)], 1.0);
        assert_eq!(m, Misses { hit: 1, past: 1, short: 1, side: 2 });
    }

    #[test]
    fn rounds_saved_by_older_versions_still_load() {
        let p: Progress = serde_json::from_str(r#"{"history":[{"day":20800,"scenario":"skill-flick-2","name":"x","mode":"Flick","score":91.5,"stars":2,"seconds":20.0}],"streak":2}"#).unwrap();
        assert_eq!((p.history[0].hour, p.history[0].score, p.streak), (None, 91.5, 2));
    }
}
