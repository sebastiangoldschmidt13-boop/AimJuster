// SPDX-License-Identifier: MIT
//! AimJuster Coach: finds the patterns behind your aim errors and turns each one into a fix.
//!
//! It never touches a game. Everything it learns comes from flicks recorded in AimJuster's own
//! trainer. Each finding carries the evidence from your data and one of three fixes:
//! * **Profile**: equipment can fix it (directional profile in the driver / mouse / game);
//! * **Drill**: only practice can fix it, so it builds a personal drill around that weakness;
//! * **Habit**: technique or routine (warm-up, waiting for the target, breaks).
//! After a drill it re-measures the same thing, so you see whether it actually improved.

use crate::core::analysis::{TrialMetrics, TrialRecord};
use crate::core::calibrate::CalibrationResult;
use crate::core::fit::{self, BINS};
use crate::core::profile::V2;
use crate::core::rng::Rng;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FixKind {
    Profile,
    Drill,
    Habit,
}

impl FixKind {
    pub fn label(self) -> &'static str {
        match self {
            FixKind::Profile => "Profile fixes it",
            FixKind::Drill => "Drill fixes it",
            FixKind::Habit => "Habit fixes it",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Focus {
    /// Short and long flicks mixed, to learn to stop at the right distance.
    Distance,
    /// The directions where you miss most.
    Directions,
    /// Same distance over and over, to make the first flick repeatable.
    Consistency,
    /// Small targets: click only when you're on it.
    Precision,
}

impl Focus {
    pub fn label(self) -> &'static str {
        match self {
            Focus::Distance => "Distance control",
            Focus::Directions => "Weak directions",
            Focus::Consistency => "Consistency",
            Focus::Precision => "Click precision",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Finding {
    pub id: String,
    pub title: String,
    /// The numbers from your flicks that show it.
    pub evidence: String,
    /// What to do about it.
    pub advice: String,
    pub fix: FixKind,
    pub focus: Option<Focus>,
    /// 0..1, how much this costs you.
    pub severity: f64,
}

/// A personal drill: where targets appear and how big they are.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DrillPlan {
    pub focus: Focus,
    pub title: String,
    /// Relative weight of each of the 16 directions.
    pub direction_weights: Vec<f64>,
    /// Relative weight of short / medium / long targets.
    pub distance_weights: [f64; 3],
    /// Target size multiplier on top of the user's setting.
    pub target_scale: f64,
    pub targets: usize,
}

/// The coach's three headline numbers.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
pub struct Vitals {
    /// Median distance from the target after the first flick (relative).
    pub first_flick_error: f64,
    /// Spread of the first flick along its direction (relative).
    pub consistency: f64,
    /// Extra corrective movements per flick.
    pub corrections: f64,
    pub hit_rate: f64,
    pub reaction_ms: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CoachReport {
    pub vitals: Vitals,
    pub findings: Vec<Finding>,
    pub drill: Option<DrillPlan>,
    /// Median overshoot ratio for short / medium / long targets (1 = exact).
    pub distance_ratios: [f64; 3],
}

fn median(v: Vec<f64>) -> f64 {
    fit::median(v)
}

/// Distance class (0 short, 1 medium, 2 long) from the target's angular distance, split into
/// thirds of this session's range.
fn distance_classes(trials: &[&TrialRecord]) -> Vec<usize> {
    let mut d: Vec<f64> = trials.iter().map(|t| t.target.len()).collect();
    let mut sorted = d.clone();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
    if sorted.is_empty() {
        return Vec::new();
    }
    let q1 = sorted[sorted.len() / 3];
    let q2 = sorted[(2 * sorted.len()) / 3];
    d.iter_mut().map(|x| if *x < q1 { 0 } else if *x < q2 { 1 } else { 2 }).collect()
}

/// Study a calibration (or any recorded round) and list what holds the aim back.
pub fn diagnose(trials: &[TrialRecord], metrics: &[TrialMetrics], result: &CalibrationResult) -> CoachReport {
    let pairs: Vec<(&TrialRecord, &TrialMetrics)> = trials.iter().zip(metrics).filter(|(_, m)| m.valid).collect();
    let n = pairs.len();
    let mean = |f: &dyn Fn(&TrialMetrics) -> f64| if n == 0 { 0.0 } else { pairs.iter().map(|(_, m)| f(m)).sum::<f64>() / n as f64 };
    let vitals = Vitals {
        first_flick_error: median(pairs.iter().map(|(_, m)| m.primary_error).collect()),
        consistency: result.sigma_along,
        corrections: mean(&|m| m.corrections as f64),
        hit_rate: mean(&|m| if m.hit { 1.0 } else { 0.0 }),
        reaction_ms: mean(&|m| m.reaction) * 1000.0,
    };
    let mut findings = Vec::new();
    let recs: Vec<&TrialRecord> = pairs.iter().map(|(t, _)| *t).collect();
    let classes = distance_classes(&recs);
    let mut by_class: [Vec<f64>; 3] = [Vec::new(), Vec::new(), Vec::new()];
    for ((_, m), c) in pairs.iter().zip(&classes) {
        by_class[*c].push(m.primary_ratio);
    }
    let distance_ratios = [median(by_class[0].clone()), median(by_class[1].clone()), median(by_class[2].clone())];
    let pct = |r: f64| (r - 1.0) * 100.0;

    // 1. Distance control: short flicks long, long flicks short (or the reverse).
    let spread_sd = distance_ratios[0] - distance_ratios[2];
    let curve_helps = result.curve.as_ref().map(|c| c.helps && c.curve.is_some()).unwrap_or(false);
    if n >= 20 && spread_sd.abs() > 0.07 && curve_helps {
        let cf = result.curve.as_ref().unwrap();
        findings.push(Finding {
            id: "distance".into(),
            title: "Distance error, auto-corrected".into(),
            evidence: format!("Short {:+.0}%, medium {:+.0}%, long {:+.0}%. The distance correction cuts this error from {:.1}% to {:.1}% on flicks it never saw.", pct(distance_ratios[0]), pct(distance_ratios[1]), pct(distance_ratios[2]), cf.cv_before * 100.0, cf.cv_after * 100.0),
            advice: "Use this profile and apply it (Raw Accel or AimJuster Driver) — the correction is applied to every mouse report automatically.".into(),
            fix: FixKind::Profile,
            focus: None,
            severity: (spread_sd.abs() / 0.25).min(1.0),
        });
    } else if n >= 20 && spread_sd.abs() > 0.07 {
        let (short_word, long_word) = (if distance_ratios[0] >= 1.0 { "overshoot" } else { "undershoot" }, if distance_ratios[2] >= 1.0 { "overshoot" } else { "undershoot" });
        findings.push(Finding {
            id: "distance".into(),
            title: if spread_sd > 0.0 { "Short flicks go too far, long flicks fall short".into() } else { "Long flicks go too far, short flicks fall short".into() },
            evidence: format!("Short targets: {short_word} {:+.0}%. Medium: {:+.0}%. Long: {long_word} {:+.0}%.", pct(distance_ratios[0]), pct(distance_ratios[1]), pct(distance_ratios[2])),
            advice: "Your hand plans every flick at a similar size. A sensitivity can't fix that (it would trade one end for the other), so practise mixed distances and aim to stop dead on the target, not near it.".into(),
            fix: FixKind::Drill,
            focus: Some(Focus::Distance),
            severity: (spread_sd.abs() / 0.25).min(1.0),
        });
    }

    // 2. Direction pattern: whether the profile can fix it, or the data is too noisy.
    // A direction only counts as a pattern when its neighbours agree: average each bin with the
    // two next to it (weighted by flick count), so one noisy direction can't top the list.
    let bins = &result.bins;
    let nb = bins.len();
    let worst = (0..nb)
        .filter_map(|i| {
            let idx = [(i + nb - 1) % nb, i, (i + 1) % nb];
            let cnt: usize = idx.iter().map(|&j| bins[j].count).sum();
            if cnt < 9 {
                return None;
            }
            let r = idx.iter().map(|&j| bins[j].ratio * bins[j].count as f64).sum::<f64>() / cnt as f64;
            Some((bins[i].angle, r, cnt))
        })
        .max_by(|a, b| (a.1 - 1.0).abs().partial_cmp(&(b.1 - 1.0).abs()).unwrap())
        .map(|(a, r, cnt)| (a, r, cnt));
    let worst = worst.map(|(a, r, cnt)| {
        let reliability = (cnt as f64 / 15.0).min(1.0);
        (a, r, reliability)
    });
    let profile_helps = result.methods.iter().any(|m| m.method == crate::core::methods::Method::Robust && m.helps) && result.driver.mask.count() > 0;
    if let Some((angle, ratio, reliability)) = worst {
        if (ratio - 1.0).abs() > 0.10 {
            let dir = direction_name(angle);
            if profile_helps {
                findings.push(Finding {
                    id: "direction".into(),
                    title: format!("Steady {} when flicking {dir}", if ratio > 1.0 { "overshoot" } else { "undershoot" }),
                    evidence: format!("Around {dir}: first flick lands at {:+.0}% of the distance. Your profile corrects it ({}).", pct(ratio), result.driver.profile.summary()),
                    advice: "Apply your profile on the Apply page; that removes the steady part. Then run a blind check to confirm.".into(),
                    fix: FixKind::Profile,
                    focus: None,
                    severity: ((ratio - 1.0).abs() / 0.25).min(1.0) * reliability,
                });
            } else {
                findings.push(Finding {
                    id: "direction".into(),
                    title: format!("Your {dir} flicks {}", if ratio > 1.0 { "go too far" } else { "fall short" }),
                    evidence: format!("Around {dir}: first flick lands at {:+.0}% of the distance, but it varies too much between flicks for a profile to fix reliably.", pct(ratio)),
                    advice: "Practise the directions you miss most until they're repeatable; recalibrate afterwards and the profile can take over what stays.".into(),
                    fix: FixKind::Drill,
                    focus: Some(Focus::Directions),
                    severity: ((ratio - 1.0).abs() / 0.30).min(1.0) * reliability,
                });
            }
        }
    }

    // 3. Consistency.
    if vitals.consistency > 0.12 {
        findings.push(Finding {
            id: "consistency".into(),
            title: "Your first flick varies a lot".into(),
            evidence: format!("Spread {:.1}% along the flick (steady aim is under 9%).", vitals.consistency * 100.0),
            advice: "Warm up 2–3 minutes first, keep the same grip and arm position, and drill one distance until the flick feels automatic.".into(),
            fix: FixKind::Drill,
            focus: Some(Focus::Consistency),
            severity: ((vitals.consistency - 0.09) / 0.12).clamp(0.0, 1.0),
        });
    }

    // 4. Corrections.
    if vitals.corrections > 1.0 {
        findings.push(Finding {
            id: "corrections".into(),
            title: "You need extra movements to land".into(),
            evidence: format!("{:.2} corrective movements per flick on average.", vitals.corrections),
            advice: "Each correction costs about 100–150 ms. They come from the patterns above: fix those and these drop by themselves.".into(),
            fix: FixKind::Drill,
            // When the distance correction already fixes distance, drill directions instead.
            focus: Some(if curve_helps { Focus::Directions } else { Focus::Distance }),
            severity: ((vitals.corrections - 0.6) / 1.2).clamp(0.0, 1.0),
        });
    }

    // 5. Sideways (curved) flicks.
    let side = median(pairs.iter().map(|(_, m)| m.angle_error).collect());
    if side.abs() > 2.5 {
        findings.push(Finding {
            id: "curve".into(),
            title: format!("Your flicks curve {}", if side > 0.0 { "clockwise" } else { "counter-clockwise" }),
            evidence: format!("Median sideways error {side:+.1}° across all directions."),
            advice: if result.driver.mask.rotation { "Your profile includes a rotation that cancels it.".into() } else { "Check that your mouse sits straight under your hand; a slightly turned grip curves every flick.".into() },
            fix: if result.driver.mask.rotation { FixKind::Profile } else { FixKind::Habit },
            focus: None,
            severity: ((side.abs() - 2.0) / 6.0).clamp(0.0, 1.0),
        });
    }

    // 6. Clicking before being on target.
    if vitals.hit_rate < 0.88 && n >= 20 {
        findings.push(Finding {
            id: "click".into(),
            title: "You click before you're on the target".into(),
            evidence: format!("{:.0}% of clicks hit.", vitals.hit_rate * 100.0),
            advice: "Speed comes from the first flick, not from clicking early. Drill small targets and only click when the crosshair is inside.".into(),
            fix: FixKind::Drill,
            focus: Some(Focus::Precision),
            severity: ((0.95 - vitals.hit_rate) / 0.3).clamp(0.0, 1.0),
        });
    }

    // 7. Getting worse during the round (fatigue / losing focus).
    if n >= 30 {
        let third = n / 3;
        let first: Vec<f64> = pairs[..third].iter().map(|(_, m)| m.primary_error).collect();
        let last: Vec<f64> = pairs[n - third..].iter().map(|(_, m)| m.primary_error).collect();
        let (a, b) = (median(first), median(last));
        if a > 0.0 && b > a * 1.25 {
            findings.push(Finding {
                id: "fatigue".into(),
                title: "Your accuracy drops as the round goes on".into(),
                evidence: format!("First-flick error {:.1}% in the first third, {:.1}% in the last.", a * 100.0, b * 100.0),
                advice: "Take short breaks between rounds, relax your grip, and keep practice sessions under 10 minutes.".into(),
                fix: FixKind::Habit,
                focus: None,
                severity: ((b / a - 1.0) / 0.6).clamp(0.0, 1.0),
            });
        }
    }

    // 8. Reaction / anticipation.
    let anticip = result.rejects.iter().filter(|r| r.0.contains("before the target")).map(|r| r.1).sum::<usize>();
    if anticip >= 3 {
        findings.push(Finding {
            id: "anticipation".into(),
            title: "You start moving before the target appears".into(),
            evidence: format!("{anticip} flicks started before the target was visible."),
            advice: "Wait to see the target. Guessing builds a habit that hurts in games where the enemy isn't where you expect.".into(),
            fix: FixKind::Habit,
            focus: None,
            severity: (anticip as f64 / 10.0).min(1.0),
        });
    }

    findings.sort_by(|a, b| b.severity.partial_cmp(&a.severity).unwrap());
    let drill = findings.iter().find_map(|f| f.focus).map(|focus| plan_drill(focus, result, &distance_ratios));
    CoachReport { vitals, findings, drill, distance_ratios }
}

fn direction_name(angle: f64) -> &'static str {
    const NAMES: [&str; 16] = [
        "right",
        "right, slightly down",
        "down-right",
        "down, slightly right",
        "down",
        "down, slightly left",
        "down-left",
        "left, slightly down",
        "left",
        "left, slightly up",
        "up-left",
        "up, slightly left",
        "up",
        "up, slightly right",
        "up-right",
        "right, slightly up",
    ];
    NAMES[((angle.rem_euclid(360.0) + 11.25) / 22.5) as usize % 16]
}

/// Build the drill for a focus, weighted toward this player's weak spots.
pub fn plan_drill(focus: Focus, result: &CalibrationResult, distance_ratios: &[f64; 3]) -> DrillPlan {
    let mut dir = vec![1.0; BINS];
    if focus == Focus::Directions {
        for b in &result.bins {
            let i = fit::bin_of(V2::from_angle_deg(b.angle));
            dir[i] = 1.0 + 6.0 * (b.ratio - 1.0).abs();
        }
    }
    let distance_weights = match focus {
        Focus::Distance => {
            // Lean on the class that misses most, but always mix short and long.
            let e = [(distance_ratios[0] - 1.0).abs(), (distance_ratios[1] - 1.0).abs(), (distance_ratios[2] - 1.0).abs()];
            [1.0 + 4.0 * e[0], 0.6 + 2.0 * e[1], 1.0 + 4.0 * e[2]]
        }
        Focus::Consistency => [0.0, 1.0, 0.0],
        _ => [1.0, 1.0, 1.0],
    };
    DrillPlan {
        focus,
        title: focus.label().into(),
        direction_weights: dir,
        distance_weights,
        target_scale: if focus == Focus::Precision { 0.6 } else { 1.0 },
        targets: 40,
    }
}

/// Draw the next drill target: (angle in degrees, distance fraction like the calibration plan).
pub fn next_drill_target(plan: &DrillPlan, rng: &mut Rng) -> (f64, f64) {
    let pick = |w: &[f64], rng: &mut Rng| -> usize {
        let total: f64 = w.iter().sum();
        let mut x = rng.range(0.0, total.max(1e-9));
        for (i, v) in w.iter().enumerate() {
            if x < *v {
                return i;
            }
            x -= v;
        }
        w.len() - 1
    };
    let b = pick(&plan.direction_weights, rng);
    let c = pick(&plan.distance_weights, rng);
    let angle = (b as f64 * 360.0 / BINS as f64 + rng.range(-8.0, 8.0)).rem_euclid(360.0);
    let frac = crate::core::calibrate::DISTANCES[c] * rng.range(0.94, 1.06);
    (angle, frac)
}

/// Before/after for one drill: the same measure the drill targets, on the calibration vs the drill.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DrillReport {
    pub focus: Focus,
    pub lines: Vec<(String, String, String)>,
    pub verdict: String,
    pub improved: Option<bool>,
}

pub fn compare_drill(plan: &DrillPlan, before: &CoachReport, drill_trials: &[TrialRecord], drill_metrics: &[TrialMetrics]) -> DrillReport {
    let valid: Vec<(&TrialRecord, &TrialMetrics)> = drill_trials.iter().zip(drill_metrics).filter(|(_, m)| m.valid).collect();
    let mut lines = Vec::new();
    if valid.len() < 10 {
        return DrillReport { focus: plan.focus, lines, verdict: "Not enough clean flicks in this drill to compare.".into(), improved: None };
    }
    let err_after = median(valid.iter().map(|(_, m)| m.primary_error).collect());
    let corr_after = valid.iter().map(|(_, m)| m.corrections as f64).sum::<f64>() / valid.len() as f64;
    let hit_after = valid.iter().filter(|(_, m)| m.hit).count() as f64 / valid.len() as f64;
    lines.push(("First-flick error".into(), format!("{:.1}%", before.vitals.first_flick_error * 100.0), format!("{:.1}%", err_after * 100.0)));
    lines.push(("Corrections per flick".into(), format!("{:.2}", before.vitals.corrections), format!("{corr_after:.2}")));
    lines.push(("Hit rate".into(), format!("{:.0}%", before.vitals.hit_rate * 100.0), format!("{:.0}%", hit_after * 100.0)));
    let mut score_before = before.vitals.first_flick_error;
    let mut score_after = err_after;
    if plan.focus == Focus::Distance {
        let recs: Vec<&TrialRecord> = valid.iter().map(|(t, _)| *t).collect();
        let classes = distance_classes(&recs);
        let mut by: [Vec<f64>; 3] = [Vec::new(), Vec::new(), Vec::new()];
        for ((_, m), c) in valid.iter().zip(&classes) {
            by[*c].push(m.primary_ratio);
        }
        let after = [median(by[0].clone()), median(by[2].clone())];
        lines.push(("Short-flick overshoot".into(), format!("{:+.0}%", (before.distance_ratios[0] - 1.0) * 100.0), format!("{:+.0}%", (after[0] - 1.0) * 100.0)));
        lines.push(("Long-flick overshoot".into(), format!("{:+.0}%", (before.distance_ratios[2] - 1.0) * 100.0), format!("{:+.0}%", (after[1] - 1.0) * 100.0)));
        score_before = (before.distance_ratios[0] - before.distance_ratios[2]).abs();
        score_after = (after[0] - after[1]).abs();
    }
    if plan.focus == Focus::Precision {
        score_before = 1.0 - before.vitals.hit_rate;
        score_after = 1.0 - hit_after;
    }
    let improved = if score_after < score_before * 0.9 {
        Some(true)
    } else if score_after > score_before * 1.1 {
        Some(false)
    } else {
        None
    };
    let verdict = match improved {
        Some(true) => "Better than in your calibration. Keep the drill in your warm-up for a week, then recalibrate.".into(),
        Some(false) => "Not better yet — normal in the first sessions. Repeat the drill on a few different days.".into(),
        None => "About the same as your calibration. Skills like this take a few days; repeat it tomorrow.".into(),
    };
    DrillReport { focus: plan.focus, lines, verdict, improved }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::analysis::{analyze, AnalysisConfig};
    use crate::core::bench;
    use crate::core::calibrate::Mode;
    use crate::core::fit::FitConfig;
    use crate::core::profile::Profile;
    use crate::core::sim::{self, SimPlayer};

    fn session(p: &SimPlayer) -> (Vec<TrialRecord>, Vec<TrialMetrics>, CalibrationResult) {
        let mut rng = Rng::new(p.seed ^ 0xCA11);
        let plan = crate::core::calibrate::plan(Mode::Standard, p.seed);
        let trials: Vec<TrialRecord> = plan
            .iter()
            .enumerate()
            .map(|(i, t)| sim::run_trial(p, &mut rng, i as u32, V2::from_angle_deg(t.angle_deg).scale(t.distance_frac * 1150.0), 40.0, &Profile::IDENTITY, 0.58 * 1150.0))
            .collect();
        let metrics: Vec<TrialMetrics> = trials.iter().map(|t| analyze(t, &AnalysisConfig::default())).collect();
        let (res, _) = crate::core::calibrate::calibrate(&trials, &AnalysisConfig::default(), &FitConfig { bootstrap: 60, ..FitConfig::default() });
        let _ = bench::BenchConfig::default();
        (trials, metrics, res)
    }

    #[test]
    fn finds_a_distance_problem_and_plans_a_distance_drill() {
        let mut p = SimPlayer::new(Profile::IDENTITY, 21);
        p.range_effect = -0.30; // short long, long short
        p.noise_along = 0.07;
        let (t, m, r) = session(&p);
        let rep = diagnose(&t, &m, &r);
        assert!(rep.findings.iter().any(|f| f.id == "distance"), "{:?}", rep.findings);
        assert!(rep.distance_ratios[0] > 1.0 && rep.distance_ratios[2] < 1.0, "{:?}", rep.distance_ratios);
        // This player's range effect is steady, so the distance correction fixes it automatically
        // and the drill works on something else.
        let f = rep.findings.iter().find(|f| f.id == "distance").unwrap();
        assert_eq!(f.fix, FixKind::Profile, "{f:?}");
        assert!(r.curve.as_ref().map(|c| c.helps).unwrap_or(false));
        assert_ne!(rep.drill.as_ref().map(|d| d.focus), Some(Focus::Distance));
    }

    #[test]
    fn distance_problem_without_a_helpful_curve_gets_a_distance_drill() {
        let mut p = SimPlayer::new(Profile::IDENTITY, 21);
        p.range_effect = -0.30;
        p.noise_along = 0.07;
        let (t, m, mut r) = session(&p);
        if let Some(c) = r.curve.as_mut() {
            c.helps = false;
        }
        let rep = diagnose(&t, &m, &r);
        let f = rep.findings.iter().find(|f| f.id == "distance").unwrap();
        assert_ne!(f.fix, FixKind::Profile);
        assert_eq!(rep.drill.as_ref().map(|d| d.focus), Some(Focus::Distance));
    }

    #[test]
    fn finds_inconsistency() {
        let mut p = SimPlayer::new(Profile::IDENTITY, 22);
        p.noise_along = 0.20;
        let (t, m, r) = session(&p);
        let rep = diagnose(&t, &m, &r);
        assert!(rep.findings.iter().any(|f| f.id == "consistency"), "{:?}", rep.findings);
    }

    #[test]
    fn steady_directional_bias_is_left_to_the_profile() {
        let mut p = SimPlayer::new(Profile { up: 0.82, ..Profile::IDENTITY }, 23);
        p.noise_along = 0.06;
        let (t, m, r) = session(&p);
        let rep = diagnose(&t, &m, &r);
        let f = rep.findings.iter().find(|f| f.id == "direction").expect("direction finding");
        assert_eq!(f.fix, FixKind::Profile, "{f:?}");
    }

    #[test]
    fn a_clean_player_gets_few_findings() {
        let mut p = SimPlayer::new(Profile::IDENTITY, 24);
        p.noise_along = 0.06;
        p.noise_perp = 0.03;
        p.misfire_rate = 0.0;
        let (t, m, r) = session(&p);
        let rep = diagnose(&t, &m, &r);
        assert!(rep.findings.iter().all(|f| f.severity < 0.5), "{:?}", rep.findings);
    }

    #[test]
    fn direction_names_are_exact() {
        assert_eq!(direction_name(0.0), "right");
        assert_eq!(direction_name(337.5), "right, slightly up");
        assert_eq!(direction_name(315.0), "up-right");
        assert_eq!(direction_name(270.0), "up");
        assert_eq!(direction_name(359.0), "right");
    }

    #[test]
    fn drill_targets_follow_the_weights() {
        let plan = DrillPlan { focus: Focus::Consistency, title: String::new(), direction_weights: vec![1.0; BINS], distance_weights: [0.0, 1.0, 0.0], target_scale: 1.0, targets: 40 };
        let mut rng = Rng::new(3);
        for _ in 0..200 {
            let (_, frac) = next_drill_target(&plan, &mut rng);
            assert!((frac / crate::core::calibrate::DISTANCES[1] - 1.0).abs() < 0.07, "{frac}");
        }
    }
}
