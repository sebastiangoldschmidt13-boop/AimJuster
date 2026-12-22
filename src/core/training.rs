// SPDX-License-Identifier: MIT
//! Training: scenarios for the 3D room, how a round is scored, stars, the training path, skills,
//! the daily challenge, aim rank tiers, the weekly league (point goals, and friends online), and the saved progress.
//! Everything stays on this PC: no accounts, no servers.
//!
//! Difficulty comes from the targets, not from guesses: a flick round's par time follows Fitts's
//! law (time grows with log2(distance / size + 1)), a tracking round's par share of time on the
//! target falls as speed grows relative to the target's size. A round played exactly at par with
//! good accuracy earns two stars; beating par earns three.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Mode {
    /// Flick to each target and click it.
    #[default]
    Flick,
    /// Keep the crosshair on a moving target (no clicking).
    Tracking,
}

/// How the room looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Theme {
    #[default]
    Room,
    /// Block targets, sky and grass: practice for Minecraft PvP.
    Minecraft,
}

/// One playable round in the 3D room.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Scenario {
    pub id: String,
    pub name: String,
    pub mode: Mode,
    /// Flick: targets to hit.
    pub targets: usize,
    /// Target radius, degrees.
    pub radius_deg: f64,
    /// Flick: how far from where you look a target appears, degrees.
    pub min_deg: f64,
    pub max_deg: f64,
    /// 0 = only left/right, 1 = every direction.
    pub vertical: f64,
    /// Tracking: round length, seconds.
    pub duration: f64,
    /// Tracking: target speed, degrees per second.
    pub speed_deg: f64,
    /// Fixed target sequence (daily challenge, rank rounds); None = new each time.
    pub seed: Option<u64>,
    #[serde(default)]
    pub theme: Theme,
    /// Laser: time on target only counts while the trigger (left button) is held.
    #[serde(default)]
    pub hold_fire: bool,
    /// Tracking with health: seconds of beam on a target to break it; then a new one appears
    /// elsewhere (track, flick, track). 0 = one target the whole round.
    #[serde(default)]
    pub hp_seconds: f64,
    /// Quickscope: only shots while scoped (right button held) count.
    #[serde(default)]
    pub scope: bool,
    /// Movement: strafe with A / D; shots only count while nearly still (counter-strafe first).
    #[serde(default)]
    pub movement: bool,
    /// Zone control: shots only count while you stand inside a ring on the floor (move with
    /// WASD); the ring moves on every 3 hits.
    #[serde(default)]
    pub zone: bool,
    /// Flick targets slide side to side at up to this speed (degrees a second; 0 = still).
    #[serde(default)]
    pub target_move: f64,
}

impl Scenario {
    pub fn flick(id: &str, name: &str, targets: usize, radius: f64, min: f64, max: f64, vertical: f64) -> Scenario {
        Scenario { id: id.into(), name: name.into(), mode: Mode::Flick, targets, radius_deg: radius, min_deg: min, max_deg: max, vertical, duration: 0.0, speed_deg: 0.0, seed: None, theme: Theme::Room, hold_fire: false, hp_seconds: 0.0, scope: false, movement: false, zone: false, target_move: 0.0 }
    }
    pub fn tracking(id: &str, name: &str, radius: f64, speed: f64, duration: f64) -> Scenario {
        Scenario { id: id.into(), name: name.into(), mode: Mode::Tracking, targets: 0, radius_deg: radius, min_deg: 0.0, max_deg: 0.0, vertical: 0.6, duration, speed_deg: speed, seed: None, theme: Theme::Room, hold_fire: false, hp_seconds: 0.0, scope: false, movement: false, zone: false, target_move: 0.0 }
    }

    fn laser(mut self) -> Scenario {
        self.hold_fire = true;
        self
    }

    fn hp(mut self, seconds: f64) -> Scenario {
        self.hp_seconds = seconds;
        self.hold_fire = true;
        self
    }

    fn zoned(mut self) -> Scenario {
        self.zone = true;
        self.movement = true;
        self
    }

    fn drifting(mut self, deg_per_s: f64) -> Scenario {
        self.target_move = deg_per_s;
        self
    }

    fn moving(mut self) -> Scenario {
        self.movement = true;
        self
    }

    fn scoped(mut self) -> Scenario {
        self.scope = true;
        self
    }

    /// The gun this round hands you (appearance::GUNS index; 0 = your own choice).
    pub fn gun(&self) -> usize {
        if self.hold_fire {
            6 // laser
        } else if self.scope {
            4 // sniper
        } else {
            0
        }
    }

    fn minecraft(mut self) -> Scenario {
        self.theme = Theme::Minecraft;
        self
    }

    /// Roughly how long a round takes, seconds (for training time).
    pub fn est_seconds(&self, r: &RoundResult) -> f64 {
        match self.mode {
            Mode::Flick => r.time * r.hits.max(self.targets) as f64 + 1.0,
            Mode::Tracking => self.duration,
        }
    }

    /// One line for the player: what this round asks of you.
    pub fn summary(&self) -> String {
        match self.mode {
            Mode::Flick => format!("{} targets · size {:.1}° · {:.0}–{:.0}° away{}", self.targets, self.radius_deg * 2.0, self.min_deg, self.max_deg, if self.vertical < 0.35 { " · mostly sideways" } else if self.vertical > 0.9 { " · every direction" } else { "" }),
            Mode::Tracking => format!("{:.0} s tracking · size {:.1}° · speed {:.0}°/s", self.duration, self.radius_deg * 2.0, self.speed_deg),
        }
    }

    /// Flick: the time a solid player needs per target (seconds), from Fitts's law.
    pub fn par_time(&self) -> f64 {
        let d = (self.min_deg + self.max_deg) / 2.0;
        let w = (self.radius_deg * 2.0).max(0.1);
        0.25 + 0.12 * (d / w + 1.0).log2()
    }

    /// A flick round with nothing special (no scope, movement, zone, moving or health targets):
    /// the browser test can play it too.
    pub fn plain_flick(&self) -> bool {
        self.mode == Mode::Flick && self.theme == Theme::Room && !self.movement && !self.zone && !self.scope && !self.hold_fire && self.target_move == 0.0
    }

    /// Tracking: the share of time a solid player keeps on the target.
    pub fn par_on_target(&self) -> f64 {
        let ratio = (self.speed_deg / self.radius_deg.max(0.1)).max(1.0);
        (0.9 - 0.15 * (ratio / 5.0).log2()).clamp(0.2, 0.9)
    }
}

/// The next flick target from where you look (yaw, pitch in degrees), and which way a moving one
/// sways first. The browser test repeats exactly this (docs/play/core.js), in this order.
pub fn flick_target(rng: &mut crate::core::rng::Rng, min: f64, max: f64, vertical: f64, view: (f64, f64)) -> ((f64, f64), f64) {
    let a = rng.range(min, max.max(min + 0.5));
    let phi = rng.range(0.0, std::f64::consts::TAU);
    let (dx, dy) = (phi.cos(), phi.sin() * vertical.clamp(0.05, 1.0));
    let len = (dx * dx + dy * dy).sqrt().max(1e-6);
    let sway = if rng.range(0.0, 1.0) < 0.5 { 1.0 } else { -1.0 };
    ((view.0 + a * dx / len, (view.1 + a * dy / len).clamp(-55.0, 55.0)), sway)
}

/// What a round measured.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RoundResult {
    pub hits: usize,
    pub clicks: usize,
    /// Flick: mean seconds from a target appearing to hitting it.
    pub time: f64,
    /// Flick: mean angle between crosshair and target at the first click, degrees.
    pub first_error: f64,
    /// Flick: share of first clicks that hit.
    pub first_hit: f64,
    /// Tracking: share of the round the crosshair was on the target.
    pub on_target: f64,
    /// Flick: where first clicks landed relative to the target (yaw, pitch), degrees.
    pub offsets: Vec<(f32, f32)>,
}

/// Score of a round: 100 is par (a solid player), higher is better. Never negative.
pub fn score(s: &Scenario, r: &RoundResult) -> f64 {
    match s.mode {
        Mode::Flick => {
            if r.hits == 0 || r.time <= 0.0 {
                return 0.0;
            }
            let speed = (s.par_time() / r.time).clamp(0.0, 3.0);
            let accuracy = r.first_hit.clamp(0.0, 1.0);
            (100.0 * speed.powf(0.8) * (0.4 + 0.6 * accuracy) / (0.4 + 0.6 * 0.85)).clamp(0.0, 250.0)
        }
        Mode::Tracking => (100.0 * r.on_target.clamp(0.0, 1.0) / s.par_on_target()).clamp(0.0, 250.0),
    }
}

/// Stars for a score: 1 for a decent round, 2 around par, 3 for beating par.
pub fn stars(score: f64) -> u8 {
    if score >= 105.0 {
        3
    } else if score >= 85.0 {
        2
    } else if score >= 55.0 {
        1
    } else {
        0
    }
}

// ------------------------------------------------------------------ the training path

pub struct Chapter {
    pub name: &'static str,
    pub about: &'static str,
    pub levels: Vec<Scenario>,
}

pub const LEVELS_PER_CHAPTER: usize = 7;

fn lerp(a: f64, b: f64, k: f64) -> f64 {
    a + (b - a) * k
}

/// Six chapters of seven levels, each harder than the one before.
pub fn chapters() -> Vec<Chapter> {
    let k = |i: usize| i as f64 / (LEVELS_PER_CHAPTER - 1) as f64;
    let mk_flick = |c: usize, name: &str, n: (usize, usize), r: (f64, f64), min: (f64, f64), max: (f64, f64), v: f64| -> Vec<Scenario> {
        (0..LEVELS_PER_CHAPTER)
            .map(|i| {
                let t = k(i);
                Scenario::flick(&format!("path-{}-{}", c + 1, i + 1), &format!("{name} {}", i + 1), lerp(n.0 as f64, n.1 as f64, t).round() as usize, lerp(r.0, r.1, t), lerp(min.0, min.1, t), lerp(max.0, max.1, t), v)
            })
            .collect()
    };
    vec![
        Chapter { name: "First flicks", about: "Big targets close by: smooth, clean first clicks.", levels: mk_flick(0, "First flicks", (10, 16), (2.0, 1.6), (6.0, 8.0), (18.0, 24.0), 0.8) },
        Chapter { name: "Wider turns", about: "Targets further out, mostly sideways: commit to the flick.", levels: mk_flick(1, "Wider turns", (12, 18), (1.6, 1.4), (15.0, 25.0), (40.0, 60.0), 0.3) },
        Chapter { name: "Small targets", about: "Shrinking targets: land the first click, don't fix it after.", levels: mk_flick(2, "Small targets", (12, 18), (1.2, 0.65), (8.0, 10.0), (22.0, 28.0), 0.8) },
        Chapter { name: "Every direction", about: "Up, down and diagonals: aim that holds in every direction.", levels: mk_flick(3, "Every direction", (14, 20), (1.3, 0.9), (10.0, 14.0), (30.0, 40.0), 1.0) },
        Chapter {
            name: "Tracking",
            about: "Stay on a moving target: smooth, steady control.",
            levels: (0..LEVELS_PER_CHAPTER).map(|i| Scenario::tracking(&format!("path-5-{}", i + 1), &format!("Tracking {}", i + 1), lerp(2.0, 1.2, k(i)), lerp(12.0, 40.0, k(i)), lerp(15.0, 25.0, k(i)))).collect(),
        },
        Chapter {
            name: "Mastery",
            about: "Small, far and fast: everything together.",
            levels: (0..LEVELS_PER_CHAPTER)
                .map(|i| {
                    let t = k(i);
                    if i % 3 == 2 {
                        Scenario::tracking(&format!("path-6-{}", i + 1), &format!("Mastery {}", i + 1), lerp(1.2, 0.8, t), lerp(35.0, 55.0, t), 25.0)
                    } else {
                        Scenario::flick(&format!("path-6-{}", i + 1), &format!("Mastery {}", i + 1), 20, lerp(0.9, 0.55, t), lerp(10.0, 18.0, t), lerp(40.0, 70.0, t), 1.0)
                    }
                })
                .collect(),
        },
    ]
}

pub fn path_levels() -> Vec<Scenario> {
    chapters().into_iter().flat_map(|c| c.levels).collect()
}

// ------------------------------------------------------------------ skills, rank, daily

pub struct Skill {
    /// Category shown above the name (FLICKING, CLICKING, ...).
    pub category: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    /// What to focus on, and what to avoid (the round's rules).
    pub do_this: &'static str,
    pub avoid: &'static str,
    pub levels: [Scenario; 3],
}

pub fn skills() -> Vec<Skill> {
    let f = Scenario::flick;
    let t = Scenario::tracking;
    vec![
        Skill { category: "FLICKING", name: "Flicking", about: "Quick, clean flicks to medium targets anywhere around you.", do_this: "Move in one fast motion and click as you arrive.", avoid: "Slowing down to check before you click.", levels: [f("skill-flick-1", "Flicking · easy", 15, 1.8, 8.0, 25.0, 0.8), f("skill-flick-2", "Flicking · medium", 20, 1.3, 10.0, 32.0, 0.8), f("skill-flick-3", "Flicking · hard", 25, 0.9, 12.0, 40.0, 0.8)] },
        Skill { category: "CLICKING", name: "Clicking", about: "Small targets close by: precise first clicks.", do_this: "Land the first click; speed comes later.", avoid: "Clicking while the crosshair is still moving.", levels: [f("skill-click-1", "Clicking · easy", 18, 0.9, 4.0, 12.0, 0.9), f("skill-click-2", "Clicking · medium", 22, 0.6, 4.0, 14.0, 0.9), f("skill-click-3", "Clicking · hard", 26, 0.4, 4.0, 16.0, 0.9)] },
        Skill { category: "SWITCHING", name: "Switching", about: "Targets close together, one after another: fast switches.", do_this: "Flow from target to target without stopping.", avoid: "Overshooting the next target because the last move was big.", levels: [f("skill-switch-1", "Switching · easy", 25, 1.5, 5.0, 12.0, 0.7), f("skill-switch-2", "Switching · medium", 30, 1.1, 5.0, 14.0, 0.7), f("skill-switch-3", "Switching · hard", 35, 0.8, 6.0, 16.0, 0.7)] },
        Skill { category: "TRACKING", name: "Tracking", about: "Stay on a moving target that changes direction.", do_this: "Match the target's speed with smooth, small corrections.", avoid: "Jerky catch-up moves after you fall behind.", levels: [t("skill-track-1", "Tracking · easy", 2.0, 15.0, 20.0), t("skill-track-2", "Tracking · medium", 1.5, 28.0, 20.0), t("skill-track-3", "Tracking · hard", 1.0, 45.0, 20.0)] },
        Skill { category: "PRECISION", name: "Precision", about: "Very small targets that punish a sloppy first click.", do_this: "Slow your hand in the last part of the flick.", avoid: "Fixing the aim after you've arrived.", levels: [f("skill-prec-1", "Precision · easy", 15, 1.0, 6.0, 18.0, 0.8), f("skill-prec-2", "Precision · medium", 18, 0.7, 6.0, 20.0, 0.8), f("skill-prec-3", "Precision · hard", 20, 0.45, 6.0, 22.0, 0.8)] },
        Skill { category: "WIDE FLICKS", name: "Wide flicks", about: "Big turns sideways, like checking an angle behind you.", do_this: "Commit to the whole turn in one move.", avoid: "Stopping halfway and finishing with a second flick.", levels: [f("skill-wide-1", "Wide flicks · easy", 12, 1.8, 30.0, 60.0, 0.25), f("skill-wide-2", "Wide flicks · medium", 15, 1.4, 40.0, 80.0, 0.25), f("skill-wide-3", "Wide flicks · hard", 18, 1.0, 50.0, 100.0, 0.25)] },
        Skill { category: "VERTICAL", name: "Vertical", about: "Up and down: where most players over- or undershoot.", do_this: "Watch the overshoot numbers and adjust.", avoid: "Pushing past targets above you.", levels: [f("skill-vert-1", "Vertical · easy", 15, 1.6, 8.0, 22.0, 1.0), f("skill-vert-2", "Vertical · medium", 18, 1.2, 10.0, 28.0, 1.0), f("skill-vert-3", "Vertical · hard", 20, 0.8, 12.0, 34.0, 1.0)] },
        Skill { category: "REFLEX", name: "Reflex", about: "Far, small targets: react and flick in one go.", do_this: "Start moving the moment a target shows.", avoid: "Waiting to find the target before moving.", levels: [f("skill-reflex-1", "Reflex · easy", 15, 1.4, 25.0, 45.0, 0.9), f("skill-reflex-2", "Reflex · medium", 18, 1.0, 30.0, 55.0, 0.9), f("skill-reflex-3", "Reflex · hard", 20, 0.7, 35.0, 65.0, 0.9)] },
        Skill { category: "LASER", name: "Laser tracking", about: "Hold the trigger and keep the beam on a moving target: only beam time on target counts.", do_this: "Hold steady pressure and follow with small corrections.", avoid: "Letting go of the trigger to re-aim.", levels: [t("skill-laser-1", "Laser · easy", 2.2, 16.0, 20.0).laser(), t("skill-laser-2", "Laser · medium", 1.6, 30.0, 20.0).laser(), t("skill-laser-3", "Laser · hard", 1.1, 48.0, 20.0).laser()] },
        Skill { category: "TARGET SWITCH", name: "Health targets", about: "Burn down a target's health with the beam; it breaks and a new one appears elsewhere: track, flick, track.", do_this: "Flick to the next target the moment one breaks.", avoid: "Drifting off the target in the last moment of its health.", levels: [t("skill-hp-1", "Health targets · easy", 2.0, 18.0, 25.0).hp(1.2), t("skill-hp-2", "Health targets · medium", 1.5, 28.0, 25.0).hp(1.0), t("skill-hp-3", "Health targets · hard", 1.1, 40.0, 25.0).hp(0.8)] },
        Skill { category: "QUICKSCOPE", name: "Quickscope", about: "Right-click to scope, then click: only scoped shots count. Fast scopes, clean hits.", do_this: "Flick close, scope, correct a little, shoot.", avoid: "Shooting before the scope is up.", levels: [f("skill-qs-1", "Quickscope · easy", 12, 1.4, 15.0, 40.0, 0.5).scoped(), f("skill-qs-2", "Quickscope · medium", 15, 1.0, 20.0, 55.0, 0.5).scoped(), f("skill-qs-3", "Quickscope · hard", 18, 0.7, 25.0, 70.0, 0.5).scoped()] },
        Skill { category: "MOVEMENT", name: "Strafe & shoot", about: "Strafe with A and D; shots only count while you're nearly still, like in CS and VALORANT: counter-strafe, then shoot.", do_this: "Tap the opposite key to stop dead, then click.", avoid: "Shooting while still sliding.", levels: [f("skill-move-1", "Strafe & shoot · easy", 12, 1.8, 6.0, 25.0, 0.4).moving(), f("skill-move-2", "Strafe & shoot · medium", 16, 1.3, 8.0, 32.0, 0.4).moving(), f("skill-move-3", "Strafe & shoot · hard", 20, 0.9, 10.0, 40.0, 0.4).moving()] },
        Skill { category: "MOVEMENT", name: "Strafe tracking", about: "Keep the beam on a moving target while you strafe yourself.", do_this: "Move against the target to keep it centred.", avoid: "Stopping your own strafe to aim.", levels: [t("skill-mtrack-1", "Strafe tracking · easy", 2.0, 15.0, 20.0).laser().moving(), t("skill-mtrack-2", "Strafe tracking · medium", 1.5, 26.0, 20.0).laser().moving(), t("skill-mtrack-3", "Strafe tracking · hard", 1.1, 40.0, 20.0).laser().moving()] },
        Skill { category: "VALORANT", name: "VALORANT: head level", about: "Small targets at head height, mostly left and right, like holding an angle; the last level makes you counter-strafe before each shot.", do_this: "Keep your crosshair at head height and make the flick short.", avoid: "Shooting while still moving.", levels: [f("game-val-1", "VALORANT · head level", 12, 1.2, 6.0, 30.0, 0.1), f("game-val-2", "VALORANT · tight heads", 16, 0.9, 8.0, 40.0, 0.1), f("game-val-3", "VALORANT · counter-strafe peeks", 16, 1.0, 6.0, 30.0, 0.1).moving()] },
        Skill { category: "CS2", name: "CS2: crosshair placement", about: "Short corrections onto small targets: good crosshair placement means you barely move. The last level adds counter-strafing.", do_this: "Make the smallest move that lands.", avoid: "Overflicking past the head.", levels: [f("game-cs2-1", "CS2 · placement", 15, 1.0, 3.0, 15.0, 0.1), f("game-cs2-2", "CS2 · small corrections", 18, 0.8, 5.0, 25.0, 0.15), f("game-cs2-3", "CS2 · stop and shoot", 18, 0.8, 5.0, 25.0, 0.1).moving()] },
        Skill { category: "OVERWATCH 2", name: "Overwatch 2: tracking", about: "Hold the beam on fast, jumpy targets like a hitscan hero, then burn down health targets one after another.", do_this: "Follow smoothly and keep the trigger held.", avoid: "Snapping ahead of the target.", levels: [t("game-ow-1", "Overwatch 2 · tracking", 2.0, 30.0, 20.0).laser(), t("game-ow-2", "Overwatch 2 · fast tracking", 1.5, 45.0, 20.0).laser(), t("game-ow-3", "Overwatch 2 · health targets", 1.3, 40.0, 25.0).hp(1.0)] },
        Skill { category: "APEX LEGENDS", name: "Apex Legends: close-range tracking", about: "Long tracking with a held trigger, then while you strafe yourself, then health targets that break and move on.", do_this: "Strafe against the target to keep it centred.", avoid: "Stopping your own movement to aim.", levels: [t("game-apex-1", "Apex · tracking", 1.8, 38.0, 20.0).laser(), t("game-apex-2", "Apex · strafe tracking", 1.4, 50.0, 20.0).laser().moving(), t("game-apex-3", "Apex · health targets", 1.2, 50.0, 25.0).hp(1.1)] },
        Skill { category: "FORTNITE", name: "Fortnite: wide and vertical", about: "Wide flicks in every direction (builds put enemies above and below you), plus a tracking round.", do_this: "Use your whole arm for the wide ones.", avoid: "Ignoring targets above or below.", levels: [f("game-fn-1", "Fortnite · wide flicks", 14, 1.4, 20.0, 80.0, 0.7), t("game-fn-2", "Fortnite · tracking", 1.6, 35.0, 20.0).laser(), f("game-fn-3", "Fortnite · above and below", 18, 1.0, 25.0, 90.0, 0.8)] },
        Skill { category: "RAINBOW SIX", name: "Rainbow Six Siege: precision", about: "Tiny targets very close to your crosshair: one clean shot after a peek.", do_this: "Slow, exact micro-adjustments.", avoid: "Rushing the shot before you're on it.", levels: [f("game-r6-1", "Siege · precision", 15, 0.7, 2.0, 10.0, 0.05), f("game-r6-2", "Siege · tighter", 18, 0.55, 3.0, 14.0, 0.05), f("game-r6-3", "Siege · pixel heads", 20, 0.45, 4.0, 18.0, 0.05)] },
        Skill { category: "MOVEMENT", name: "Hold the zone", about: "A ring on the floor: shots only count while you stand inside it. Every 3 hits it moves, so you walk there (WASD), stop and shoot.", do_this: "Walk into the ring, stop dead, then click.", avoid: "Shooting from outside the ring or while still moving.", levels: [f("skill-zone-1", "Hold the zone · easy", 12, 1.8, 6.0, 25.0, 0.4).zoned(), f("skill-zone-2", "Hold the zone · medium", 15, 1.3, 8.0, 32.0, 0.4).zoned(), f("skill-zone-3", "Hold the zone · hard", 18, 1.0, 10.0, 40.0, 0.4).zoned().drifting(8.0)] },
        Skill { category: "MOVING TARGETS", name: "Moving targets", about: "Flick targets that slide side to side: lead them a little and click when your crosshair is on them.", do_this: "Flick to where the target is going, not where it was.", avoid: "Chasing behind it.", levels: [f("skill-drift-1", "Moving targets · easy", 12, 1.8, 6.0, 25.0, 0.3).drifting(8.0), f("skill-drift-2", "Moving targets · medium", 15, 1.4, 8.0, 32.0, 0.3).drifting(14.0), f("skill-drift-3", "Moving targets · hard", 18, 1.1, 10.0, 40.0, 0.3).drifting(22.0)] },
        Skill { category: "MOVING TARGETS", name: "Both moving", about: "The targets slide and you strafe: counter-strafe, find the target, click. The fight as it really is.", do_this: "Stop, then flick to where it's going.", avoid: "Shooting mid-strafe.", levels: [f("skill-both-1", "Both moving · easy", 12, 1.8, 6.0, 25.0, 0.3).moving().drifting(8.0), f("skill-both-2", "Both moving · medium", 15, 1.4, 8.0, 32.0, 0.3).moving().drifting(12.0), f("skill-both-3", "Both moving · hard", 18, 1.1, 10.0, 40.0, 0.3).moving().drifting(18.0)] },
        Skill { category: "MICRO-ADJUST", name: "Micro-adjust", about: "Tiny targets right next to your crosshair: the last few pixels of every fight.", do_this: "Move only your fingertips and wrist, slowly.", avoid: "Overcorrecting past a target that was almost on you.", levels: [f("skill-micro-1", "Micro-adjust · easy", 18, 0.6, 1.5, 6.0, 0.8), f("skill-micro-2", "Micro-adjust · medium", 22, 0.45, 1.5, 7.0, 0.8), f("skill-micro-3", "Micro-adjust · hard", 26, 0.32, 2.0, 8.0, 0.8)] },
        Skill { category: "SWITCH FLOW", name: "Switch flow", about: "Many targets close together, one after another, as fast as you can keep it clean.", do_this: "Keep moving: the next target is already your next flick.", avoid: "Stopping dead on every target.", levels: [f("skill-flow-1", "Switch flow · easy", 30, 1.4, 4.0, 10.0, 0.6), f("skill-flow-2", "Switch flow · medium", 40, 1.1, 4.0, 12.0, 0.6), f("skill-flow-3", "Switch flow · hard", 50, 0.85, 5.0, 14.0, 0.6)] },
        Skill { category: "SMOOTHNESS", name: "Smoothness", about: "Long, slow tracking: hold your crosshair on a target without shaking.", do_this: "Relax your grip and breathe; follow with your arm.", avoid: "Small jerky corrections.", levels: [t("skill-smooth-1", "Smoothness · easy", 1.8, 10.0, 30.0), t("skill-smooth-2", "Smoothness · medium", 1.3, 14.0, 35.0), t("skill-smooth-3", "Smoothness · hard", 0.9, 18.0, 40.0)] },
        Skill { category: "MARVEL RIVALS", name: "Marvel Rivals: tracking", about: "Fast, jumpy targets at mid range like a hitscan duelist, then health targets one after another.", do_this: "Hold the beam on and follow with small, smooth corrections.", avoid: "Snapping ahead of a target that changes direction.", levels: [t("game-mr-1", "Marvel Rivals · tracking", 1.9, 32.0, 20.0).laser(), t("game-mr-2", "Marvel Rivals · fast tracking", 1.4, 48.0, 20.0).laser(), t("game-mr-3", "Marvel Rivals · health targets", 1.3, 42.0, 25.0).hp(1.0)] },
        Skill { category: "CALL OF DUTY", name: "Call of Duty: close-range snaps", about: "Snap onto targets close by and to your sides, then track while you strafe.", do_this: "Pre-aim where enemies come from and snap short.", avoid: "Overflicking at close range.", levels: [f("game-cod-1", "Call of Duty · snaps", 16, 1.6, 10.0, 45.0, 0.3), f("game-cod-2", "Call of Duty · side snaps", 20, 1.3, 25.0, 70.0, 0.2), t("game-cod-3", "Call of Duty · strafe tracking", 1.5, 35.0, 20.0).laser().moving()] },
        Skill { category: "PUBG", name: "PUBG: long range", about: "Small, far targets through a scope, and a tracking round for running enemies.", do_this: "Flick close, scope, then make one small correction.", avoid: "Shooting before the scope settles.", levels: [f("game-pubg-1", "PUBG · far targets", 14, 0.7, 8.0, 30.0, 0.15), f("game-pubg-2", "PUBG · scoped", 14, 0.6, 15.0, 45.0, 0.15).scoped(), t("game-pubg-3", "PUBG · running targets", 1.0, 20.0, 20.0)] },
        Skill { category: "THE FINALS", name: "The Finals: fights on the move", about: "Tracking and flicks while you strafe, and targets that drift: fights that never stand still.", do_this: "Keep strafing and let your aim follow.", avoid: "Standing still to aim.", levels: [t("game-finals-1", "The Finals · strafe tracking", 1.7, 30.0, 20.0).laser().moving(), f("game-finals-2", "The Finals · both moving", 16, 1.3, 8.0, 32.0, 0.4).moving().drifting(14.0), t("game-finals-3", "The Finals · health targets", 1.4, 36.0, 25.0).hp(1.0)] },
        Skill { category: "MINECRAFT", name: "Minecraft PvP", about: "Block targets close by, like a fight at a few blocks' range.", do_this: "Set your game to Minecraft in Calibrate for the exact feel.", avoid: "Spinning past a close target.", levels: [f("skill-mc-1", "Minecraft · close", 18, 3.5, 10.0, 35.0, 0.6).minecraft(), f("skill-mc-2", "Minecraft · strafing", 22, 2.6, 15.0, 50.0, 0.4).minecraft(), t("skill-mc-3", "Minecraft · tracking", 3.0, 30.0, 20.0).minecraft()] },
    ]
}

/// The four fixed rounds behind your aim rank (same targets every time).
pub fn rank_rounds() -> Vec<Scenario> {
    let mut v = vec![
        Scenario::flick("rank-flick", "Rank · flicking", 20, 1.3, 10.0, 32.0, 0.8),
        Scenario::flick("rank-precision", "Rank · precision", 20, 0.7, 6.0, 20.0, 0.8),
        Scenario::flick("rank-wide", "Rank · wide flicks", 15, 1.4, 40.0, 80.0, 0.25),
        Scenario::tracking("rank-tracking", "Rank · tracking", 1.5, 28.0, 20.0),
    ];
    for (i, s) in v.iter_mut().enumerate() {
        s.seed = Some(0xA1_0000 + i as u64);
    }
    v
}

pub const TIERS: [(&str, f64); 8] = [("Novice", 0.0), ("Apprentice", 45.0), ("Marksman", 60.0), ("Sharpshooter", 75.0), ("Expert", 90.0), ("Elite", 105.0), ("Master", 120.0), ("Grandmaster", 135.0)];

/// (tier index, progress 0..1 to the next tier) for a rank score.
pub fn tier(rank_score: f64) -> (usize, f64) {
    let mut idx = 0;
    for (i, (_, min)) in TIERS.iter().enumerate() {
        if rank_score >= *min {
            idx = i;
        }
    }
    let next = TIERS.get(idx + 1).map(|t| t.1);
    let prog = match next {
        Some(n) => ((rank_score - TIERS[idx].1) / (n - TIERS[idx].1)).clamp(0.0, 1.0),
        None => 1.0,
    };
    (idx, prog)
}

/// How many daily challenges there are each day.
pub const DAILY_COUNT: usize = 5;

/// Today's five challenges: five different rounds picked from a pool by the date, the same for
/// everyone all day (same targets every try), and a different five tomorrow. The first keeps the
/// old id `daily-<day>` so earlier history still counts; the others are `daily-<day>-2` … `-5`.
pub fn daily_set(day: i64) -> Vec<Scenario> {
    let pool: Vec<(&str, Scenario)> = vec![
        ("Quick flicks", Scenario::flick("", "", 25, 1.1, 10.0, 35.0, 0.8)),
        ("Small targets", Scenario::flick("", "", 20, 0.75, 8.0, 24.0, 1.0)),
        ("Wide flicks", Scenario::flick("", "", 18, 1.3, 35.0, 75.0, 0.3)),
        ("Smooth tracking", Scenario::tracking("", "", 1.4, 30.0, 25.0)),
        ("Speed burst", Scenario::flick("", "", 30, 1.5, 8.0, 20.0, 1.0)),
        ("Tight tracking", Scenario::tracking("", "", 1.1, 22.0, 25.0)),
        ("Mid-range flicks", Scenario::flick("", "", 22, 0.9, 15.0, 50.0, 0.6)),
        ("Moving targets", Scenario::flick("", "", 16, 1.4, 8.0, 32.0, 0.4).drifting(10.0)),
        ("Strafe and shoot", Scenario::flick("", "", 15, 1.6, 8.0, 30.0, 0.4).moving()),
        ("Laser tracking", Scenario::tracking("", "", 1.6, 28.0, 20.0).laser()),
        ("Health targets", Scenario::tracking("", "", 1.5, 26.0, 25.0).hp(1.0)),
        ("Quickscope", Scenario::flick("", "", 14, 1.2, 15.0, 45.0, 0.5).scoped()),
        ("Hold the zone", Scenario::flick("", "", 12, 1.6, 6.0, 25.0, 0.4).zoned()),
        ("Precision", Scenario::flick("", "", 15, 0.6, 6.0, 18.0, 1.0)),
    ];
    // Pick five different ones with a small hash of the date (splitmix64).
    let mut x = (day as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xDA11;
    let mut next = || {
        x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = x;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    };
    let mut idx: Vec<usize> = (0..pool.len()).collect();
    for i in (1..idx.len()).rev() {
        let j = (next() % (i as u64 + 1)) as usize;
        idx.swap(i, j);
    }
    idx.into_iter()
        .take(DAILY_COUNT)
        .enumerate()
        .map(|(k, i)| {
            let (label, base) = &pool[i];
            let mut s = base.clone();
            s.id = if k == 0 { format!("daily-{day}") } else { format!("daily-{day}-{}", k + 1) };
            s.name = format!("Daily {} · {label}", k + 1);
            s.seed = Some(0xDA11_0000 ^ day as u64 ^ ((k as u64) << 24));
            s
        })
        .collect()
}

/// Today's first challenge.
pub fn daily(day: i64) -> Scenario {
    daily_set(day).remove(0)
}

/// Which of today's challenges have been played (by index).
pub fn dailies_done(history: &[Record], day: i64) -> [bool; DAILY_COUNT] {
    let mut done = [false; DAILY_COUNT];
    for (k, s) in daily_set(day).iter().enumerate() {
        done[k] = history.iter().any(|h| h.scenario == s.id);
    }
    done
}

// ------------------------------------------------------------------ dates (UTC, no dependency)

/// Days since 1970-01-01 for a civil date.
pub fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m as i64 + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

pub fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { yoe + era * 400 + 1 } else { yoe + era * 400 }, m, d)
}

/// Today as a day number (local date from the app's clock string "YYYY-MM-DD ...").
pub fn day_of(stamp: &str) -> i64 {
    let p: Vec<i64> = stamp.get(0..10).unwrap_or("1970-01-01").split('-').filter_map(|x| x.parse().ok()).collect();
    if p.len() == 3 {
        days_from_civil(p[0], p[1] as u32, p[2] as u32)
    } else {
        0
    }
}

pub fn date_of(day: i64) -> String {
    let (y, m, d) = civil_from_days(day);
    format!("{y:04}-{m:02}-{d:02}")
}

/// Weeks start on Monday (1970-01-01 was a Thursday).
pub fn week_of(day: i64) -> i64 {
    (day + 3).div_euclid(7)
}

// ------------------------------------------------------------------ league (weekly point goals)

pub const LEAGUES: [&str; 6] = ["Rookie league", "Contender league", "Challenger league", "Veteran league", "Champion league", "Legend league"];

/// A league's weekly goals: (points to stay, points to move up). The same paces the old bot
/// rivals trained at: moving up asks for a little more than an average rival's week, staying
/// for less than half of it; higher leagues ask for more.
pub fn league_goals(level: usize) -> (f64, f64) {
    let base = 900.0 + 700.0 * level as f64;
    ((base * 0.4).round(), (base * 1.2).round())
}

/// League points for a round: its score, with a bonus for stars.
pub fn league_points(score: f64) -> f64 {
    (score + 25.0 * stars(score) as f64).round()
}

// ------------------------------------------------------------------ saved progress

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Record {
    pub day: i64,
    pub scenario: String,
    pub name: String,
    pub mode: Mode,
    pub score: f64,
    pub stars: u8,
    pub time: f64,
    pub first_hit: f64,
    pub first_error: f64,
    pub on_target: f64,
    /// Share of first clicks past the target / short of it (more than half a target).
    pub overshoot: f64,
    pub undershoot: f64,
    /// About how long the round took, seconds.
    pub seconds: f64,
    /// The hour it was played, 0-23 (None: a round from before 1.3.1, which kept only the day).
    pub hour: Option<u8>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct League {
    /// 0 = Rookie league.
    pub level: usize,
    /// The week these points belong to.
    pub week: i64,
    pub points: f64,
    /// Last finished week: "Promoted", "Stayed", "Relegated" and your place.
    pub last_result: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Progress {
    /// Best stars and score per scenario id.
    pub stars: BTreeMap<String, u8>,
    pub best: BTreeMap<String, f64>,
    /// Every round (newest last).
    pub history: Vec<Record>,
    /// Where first clicks landed (yaw, pitch) in recent flick rounds, newest last (capped).
    pub offsets: Vec<(f32, f32)>,
    /// Daily challenge: days played in a row and the last day played.
    pub streak: u32,
    pub last_daily: i64,
    pub league: League,
    /// Block-game practice: best time (seconds) per mode id.
    pub bridge_best: BTreeMap<String, f64>,
    /// Ranked divisions, XP and levels, the day streak, daily quests and badges.
    pub growth: crate::core::progression::Growth,
}

impl Progress {
    pub fn load(dir: &Path) -> Progress {
        crate::core::store::read_json_pub(&dir.join("training.json")).unwrap_or_default()
    }

    pub fn save(&self, dir: &Path) -> Result<(), String> {
        crate::core::store::write_json(&dir.join("training.json"), self)
    }

    /// Roll the league over to `week` (promotion / relegation by your place last week).
    pub fn settle_league(&mut self, week: i64) {
        if self.league.week == week {
            return;
        }
        if self.league.week != 0 && self.league.points > 0.0 {
            let (stay, up) = league_goals(self.league.level);
            let pts = self.league.points;
            let (verb, delta): (&str, i64) = if pts >= up { ("Promoted", 1) } else if pts < stay && self.league.level > 0 { ("Relegated", -1) } else { ("Stayed", 0) };
            let new = (self.league.level as i64 + delta).clamp(0, LEAGUES.len() as i64 - 1) as usize;
            self.league.last_result = format!("{verb}: {pts:.0} points in {} (goal {up:.0})", LEAGUES[self.league.level]);
            self.league.level = new;
        } else if self.league.week != 0 {
            self.league.last_result = "Last week: no rounds played".into();
        }
        self.league.week = week;
        self.league.points = 0.0;
    }

    /// Record a finished round; returns (score, stars, new best?).
    pub fn record(&mut self, s: &Scenario, r: &RoundResult, day: i64) -> (f64, u8, bool) {
        let sc = score(s, r);
        let st = stars(sc);
        let improved = self.best.get(&s.id).map(|b| sc > *b).unwrap_or(true);
        if improved {
            self.best.insert(s.id.clone(), sc);
        }
        let prev = self.stars.get(&s.id).copied().unwrap_or(0);
        if st > prev {
            self.stars.insert(s.id.clone(), st);
        }
        let n = r.offsets.len().max(1) as f64;
        let half = (s.radius_deg * 0.5) as f32;
        let overshoot = r.offsets.iter().filter(|o| o.0 > half).count() as f64 / n;
        let undershoot = r.offsets.iter().filter(|o| o.0 < -half).count() as f64 / n;
        self.history.push(Record { day, scenario: s.id.clone(), name: s.name.clone(), mode: s.mode, score: sc, stars: st, time: r.time, first_hit: r.first_hit, first_error: r.first_error, on_target: r.on_target, overshoot, undershoot, seconds: s.est_seconds(r), hour: None });
        if self.history.len() > 5000 {
            self.history.drain(0..self.history.len() - 5000);
        }
        self.offsets.extend(r.offsets.iter().copied());
        if self.offsets.len() > 600 {
            self.offsets.drain(0..self.offsets.len() - 600);
        }
        if s.id.starts_with("daily-") && self.last_daily != day {
            self.streak = if self.last_daily == day - 1 { self.streak + 1 } else { 1 };
            self.last_daily = day;
        }
        self.settle_league(week_of(day));
        self.league.points += league_points(sc);
        (sc, st, improved)
    }

    /// Total time spent in rounds, seconds.
    pub fn training_seconds(&self) -> f64 {
        self.history.iter().map(|h| h.seconds).fold(0.0, |a, b| a + b)
    }

    /// Every scenario that has an id, for lookups (path, skills, rank rounds).
    pub fn find(id: &str) -> Option<Scenario> {
        path_levels().into_iter().chain(skills().into_iter().flat_map(|s| s.levels)).chain(rank_rounds()).chain(crate::core::progression::ranked_pool()).find(|s| s.id == id)
    }

    pub fn total_stars(&self) -> u32 {
        path_levels().iter().map(|l| self.stars.get(&l.id).copied().unwrap_or(0) as u32).sum()
    }

    /// A path level is open when it's the first one or the one before has a star.
    pub fn unlocked(&self, index: usize) -> bool {
        let levels = path_levels();
        index == 0 || levels.get(index - 1).map(|p| self.stars.get(&p.id).copied().unwrap_or(0) > 0).unwrap_or(false)
    }

    /// Your rank score: the mean of your best rank rounds (None until all four are played).
    pub fn rank_score(&self) -> Option<f64> {
        let v: Vec<f64> = rank_rounds().iter().filter_map(|r| self.best.get(&r.id).copied()).collect();
        (v.len() == 4).then(|| v.iter().sum::<f64>() / 4.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flick_result(s: &Scenario, time_factor: f64, first_hit: f64) -> RoundResult {
        RoundResult { hits: s.targets, clicks: s.targets, time: s.par_time() * time_factor, first_hit, ..Default::default() }
    }

    #[test]
    fn stars_follow_skill_not_luck() {
        for s in path_levels().iter().filter(|s| s.mode == Mode::Flick) {
            // A solid player at par with 85% first clicks: two stars.
            assert_eq!(stars(score(s, &flick_result(s, 1.0, 0.85))), 2, "{}", s.id);
            // Faster and cleaner than par: three.
            assert_eq!(stars(score(s, &flick_result(s, 0.85, 0.95))), 3, "{}", s.id);
            // Slow and sloppy: at most one.
            assert!(stars(score(s, &flick_result(s, 1.5, 0.6))) <= 1, "{}", s.id);
            // Very slow and missing: none.
            assert_eq!(stars(score(s, &flick_result(s, 2.2, 0.35))), 0, "{}", s.id);
        }
        for s in path_levels().iter().filter(|s| s.mode == Mode::Tracking) {
            let at = |share: f64| RoundResult { on_target: share, ..Default::default() };
            assert_eq!(stars(score(s, &at(s.par_on_target()))), 2, "{}", s.id);
            assert_eq!(stars(score(s, &at(s.par_on_target() * 1.1))), 3, "{}", s.id);
            assert_eq!(stars(score(s, &at(s.par_on_target() * 0.4))), 0, "{}", s.id);
        }
    }

    #[test]
    fn difficulty_rises_within_each_chapter() {
        for c in chapters() {
            assert_eq!(c.levels.len(), LEVELS_PER_CHAPTER);
            let pars: Vec<f64> = c.levels.iter().filter(|l| l.mode == Mode::Flick).map(|l| l.par_time()).collect();
            for w in pars.windows(2) {
                assert!(w[1] >= w[0] - 1e-9, "{}: par time should not drop", c.name);
            }
        }
        // Small far targets take longer than big close ones.
        let easy = Scenario::flick("a", "a", 10, 2.0, 6.0, 18.0, 0.8);
        let hard = Scenario::flick("b", "b", 10, 0.5, 30.0, 60.0, 0.8);
        assert!(hard.par_time() > easy.par_time() * 1.5);
        // Faster tracking targets are harder to stay on.
        let slow = Scenario::tracking("c", "c", 1.5, 10.0, 20.0);
        let fast = Scenario::tracking("d", "d", 1.5, 50.0, 20.0);
        assert!(fast.par_on_target() < slow.par_on_target());
        let ids: std::collections::HashSet<String> = path_levels().into_iter().map(|l| l.id).collect();
        assert_eq!(ids.len(), 6 * LEVELS_PER_CHAPTER, "level ids are unique");
    }

    #[test]
    fn progress_unlocks_and_keeps_bests() {
        let mut p = Progress::default();
        let levels = path_levels();
        assert!(p.unlocked(0) && !p.unlocked(1));
        let l0 = &levels[0];
        let (sc, st, best) = p.record(l0, &flick_result(l0, 1.0, 0.85), 20_000);
        assert!(best && st == 2 && sc > 80.0);
        assert!(p.unlocked(1));
        // A worse round keeps the stars and the best score.
        p.record(l0, &flick_result(l0, 2.0, 0.3), 20_000);
        assert_eq!(p.stars[&l0.id], 2);
        assert!((p.best[&l0.id] - sc).abs() < 1e-9);
        assert_eq!(p.total_stars(), 2);
        assert_eq!(p.history.len(), 2);
    }

    #[test]
    fn rank_tiers_and_daily_streak() {
        assert_eq!(tier(0.0).0, 0);
        assert_eq!(TIERS[tier(100.0).0].0, "Expert");
        assert_eq!(tier(500.0), (TIERS.len() - 1, 1.0));
        let mut p = Progress::default();
        for (i, day) in [100, 101, 102].iter().enumerate() {
            let s = daily(*day);
            p.record(&s, &RoundResult { hits: 1, clicks: 1, time: s.par_time(), first_hit: 0.9, on_target: 0.7, ..Default::default() }, *day);
            assert_eq!(p.streak, i as u32 + 1);
        }
        let s = daily(110);
        p.record(&s, &RoundResult { on_target: 0.5, hits: 1, clicks: 1, time: 1.0, ..Default::default() }, 110);
        assert_eq!(p.streak, 1, "a missed day restarts the streak");
        assert_eq!(daily(5).seed, daily(5).seed, "same day, same round");
        assert_ne!(daily(5).seed, daily(6).seed);
    }

    #[test]
    fn five_different_dailies_a_day() {
        for day in 19_000..19_030 {
            let set = daily_set(day);
            assert_eq!(set.len(), DAILY_COUNT);
            let names: std::collections::HashSet<_> = set.iter().map(|s| s.name.split(" · ").nth(1).unwrap().to_string()).collect();
            assert_eq!(names.len(), DAILY_COUNT, "five different rounds on {day}");
            let ids: std::collections::HashSet<_> = set.iter().map(|s| s.id.clone()).collect();
            assert_eq!(ids.len(), DAILY_COUNT);
            assert_eq!(set[0].id, format!("daily-{day}"), "the first keeps the old id");
            assert_eq!(daily_set(day).iter().map(|s| s.seed).collect::<Vec<_>>(), set.iter().map(|s| s.seed).collect::<Vec<_>>(), "same all day");
        }
        let a: Vec<String> = daily_set(20_000).iter().map(|s| s.name.clone()).collect();
        let b: Vec<String> = daily_set(20_001).iter().map(|s| s.name.clone()).collect();
        assert_ne!(a, b, "a different set tomorrow");
    }

    #[test]
    fn dates_and_weeks() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        let d = days_from_civil(2026, 11, 30);
        assert_eq!(civil_from_days(d), (2026, 11, 30));
        assert_eq!(date_of(day_of("2026-11-30 12:00:00")), "2026-11-30");
        // 2026-11-30 is a Monday: a new week starts there.
        assert_eq!(week_of(d), week_of(d + 6));
        assert_ne!(week_of(d), week_of(d - 1));
    }

    #[test]
    fn league_settles_by_goal() {
        let (stay, up) = league_goals(0);
        assert!(stay > 0.0 && up > stay && league_goals(3).1 > up, "higher leagues ask for more");
        let mut p = Progress::default();
        p.league = League { level: 0, week: 10, points: up, last_result: String::new() };
        p.settle_league(11);
        assert_eq!(p.league.level, 1);
        assert!(p.league.last_result.starts_with("Promoted"), "{}", p.league.last_result);
        p.league.points = 1.0;
        p.settle_league(12);
        assert_eq!(p.league.level, 0, "below the stay goal goes down a league");
        p.league.points = 1.0;
        p.settle_league(13);
        assert_eq!(p.league.level, 0, "never below the first league");
        assert!(p.league.last_result.starts_with("Stayed"));
    }

    #[test]
    fn every_exercise_id_is_unique_and_findable() {
        let all: Vec<Scenario> = path_levels().into_iter().chain(skills().into_iter().flat_map(|s| s.levels)).chain(rank_rounds()).chain(crate::core::progression::ranked_pool()).collect();
        let ids: std::collections::HashSet<&str> = all.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids.len(), all.len(), "no two exercises share an id");
        for s in &all {
            assert!(Progress::find(&s.id).is_some(), "{} can be found", s.id);
        }
        assert!(skills().len() >= 30, "skills: {}", skills().len());
    }

    #[test]
    fn progress_file_round_trip() {
        let dir = std::env::temp_dir().join(format!("aj-training-{}", std::process::id()));
        let mut p = Progress::default();
        let l = &path_levels()[0];
        p.record(l, &flick_result(l, 1.0, 0.9), 20_400);
        p.save(&dir).unwrap();
        assert_eq!(Progress::load(&dir), p);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
