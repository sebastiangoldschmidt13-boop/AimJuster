// SPDX-License-Identifier: MIT
//! What keeps you coming back, all saved on this PC with your training:
//!
//! - **Ranked**: nine tiers of five divisions each (Iron 1 … Grandmaster 5). Five placement matches
//!   put you in a division; after that every match moves rank points (RP) up or down by how your
//!   score compares with what your division expects. 100 RP is a division. A new division comes
//!   with a one-match shield against dropping straight back.
//! - **XP and levels** from every round (more for ranked, the daily challenge, the first round of
//!   the day and a running streak), with a level curve that slowly gets longer.
//! - **Day streak**: days in a row you trained (any round). Every 7 days earns a freeze (up to 2)
//!   that saves the streak if you miss a day.
//! - **Daily quests**: three small goals a day, the same for everyone on that date.
//! - **Badges** for milestones.
//!
//! Nothing here can be bought: everything is earned by training.

use crate::core::training::{Mode, Scenario};
use serde::{Deserialize, Serialize};

// ------------------------------------------------------------------ ranked

pub const TIERS: [&str; 9] = ["Iron", "Novice", "Apprentice", "Marksman", "Sharpshooter", "Expert", "Elite", "Master", "Grandmaster"];
pub const DIVISIONS: usize = 5;
pub const STEPS: usize = TIERS.len() * DIVISIONS;
pub const RP_PER_DIVISION: i32 = 100;
pub const PLACEMENTS: usize = 5;
/// Placement can put you at most here (Sharpshooter 5): the rest is climbed.
pub const PLACEMENT_CAP: usize = 4 * DIVISIONS + 4;

/// "Iron 1" … "Grandmaster 5".
pub fn rank_name(step: usize) -> String {
    let s = step.min(STEPS - 1);
    format!("{} {}", TIERS[s / DIVISIONS], s % DIVISIONS + 1)
}

pub fn tier_of(step: usize) -> usize {
    step.min(STEPS - 1) / DIVISIONS
}

/// The score a division expects from a match (Iron 1 about 35, Grandmaster 5 about 150; a solid
/// two-star round is about 90).
pub fn expected(step: usize) -> f64 {
    35.0 + step.min(STEPS - 1) as f64 * (115.0 / (STEPS - 1) as f64)
}

/// The rounds ranked matches are drawn from: mixed skills, fixed rules.
pub fn ranked_pool() -> Vec<Scenario> {
    vec![
        Scenario::flick("ranked-flick", "Ranked · flicking", 20, 1.3, 10.0, 32.0, 0.8),
        Scenario::flick("ranked-precision", "Ranked · precision", 20, 0.7, 6.0, 20.0, 0.8),
        Scenario::flick("ranked-wide", "Ranked · wide flicks", 15, 1.4, 40.0, 80.0, 0.25),
        Scenario::tracking("ranked-tracking", "Ranked · tracking", 1.5, 28.0, 20.0),
        Scenario::flick("ranked-switch", "Ranked · switching", 28, 1.1, 5.0, 14.0, 0.7),
        Scenario::flick("ranked-vertical", "Ranked · vertical", 18, 1.2, 10.0, 28.0, 1.0),
    ]
}

/// The round for ranked match number `n`: the pool in turn, with fresh targets every match.
pub fn ranked_match(n: u32) -> Scenario {
    let pool = ranked_pool();
    let mut s = pool[(n as usize * 5 + 1) % pool.len()].clone();
    s.seed = Some(0x5A_0000_0000 ^ (n as u64).wrapping_mul(0x9E37_79B9));
    s
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Match {
    pub day: i64,
    pub name: String,
    pub score: f64,
    /// RP won (+) or lost (-); 0 for placement matches.
    pub delta: i32,
    pub step_after: usize,
    pub placement: bool,
    /// A placement match before the last one (no rank yet).
    pub placing: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ranked {
    /// 0 = Iron 1 … STEPS-1 = Grandmaster 5.
    pub step: usize,
    /// RP inside the division (0..100; at the very top it keeps counting).
    pub rp: i32,
    pub placements: Vec<f64>,
    pub matches: u32,
    pub wins: u32,
    pub win_streak: u32,
    pub best_step: usize,
    /// Just promoted: the next loss can't drop you a division.
    pub shield: bool,
    pub history: Vec<Match>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RankChange {
    pub before: usize,
    pub after: usize,
    pub rp_before: i32,
    pub rp_after: i32,
    pub delta: i32,
    /// This match finished the placements.
    pub placed_now: bool,
    /// Still placing: matches done so far.
    pub placing: Option<usize>,
    pub promoted: bool,
    pub demoted: bool,
    pub shield_used: bool,
    pub won: bool,
}

impl Ranked {
    pub fn placed(&self) -> bool {
        self.placements.len() >= PLACEMENTS
    }

    /// Record a ranked match.
    pub fn apply(&mut self, score: f64, name: &str, day: i64) -> RankChange {
        let (before, rp_before) = (self.step, self.rp);
        self.matches += 1;
        let mut ch = RankChange { before, after: before, rp_before, rp_after: rp_before, delta: 0, placed_now: false, placing: None, promoted: false, demoted: false, shield_used: false, won: false };
        if !self.placed() {
            self.placements.push(score);
            if self.placed() {
                let avg = self.placements.iter().sum::<f64>() / self.placements.len() as f64;
                let step = (0..=PLACEMENT_CAP).rev().find(|s| expected(*s) <= avg).unwrap_or(0);
                self.step = step;
                self.rp = 50;
                ch.placed_now = true;
                ch.won = true;
            } else {
                ch.placing = Some(self.placements.len());
            }
        } else {
            let diff = score - expected(self.step);
            if diff >= 0.0 {
                self.wins += 1;
                self.win_streak += 1;
                let bonus = 2 * (self.win_streak.saturating_sub(1)).min(4) as i32;
                ch.delta = ((diff * 1.2).round() as i32 + 8 + bonus).clamp(8, 40);
                ch.won = true;
            } else {
                self.win_streak = 0;
                ch.delta = ((diff * 1.0).round() as i32 - 4).clamp(-30, -5);
            }
            self.rp += ch.delta;
            while self.rp >= RP_PER_DIVISION && self.step < STEPS - 1 {
                self.rp -= RP_PER_DIVISION;
                self.step += 1;
                ch.promoted = true;
            }
            if ch.promoted {
                self.shield = true;
            } else if self.rp < 0 {
                if self.shield {
                    self.rp = 0;
                    self.shield = false;
                    ch.shield_used = true;
                } else if self.step > 0 {
                    self.step -= 1;
                    self.rp += RP_PER_DIVISION;
                    ch.demoted = true;
                } else {
                    self.rp = 0;
                }
            } else if !ch.won {
                self.shield = false;
            }
        }
        self.best_step = self.best_step.max(if self.placed() { self.step } else { 0 });
        ch.after = self.step;
        ch.rp_after = self.rp;
        self.history.push(Match { day, name: name.to_string(), score, delta: ch.delta, step_after: self.step, placement: ch.placing.is_some() || ch.placed_now, placing: ch.placing.is_some() });
        if self.history.len() > 200 {
            self.history.drain(0..self.history.len() - 200);
        }
        ch
    }
}

// ------------------------------------------------------------------ xp and levels

/// XP to go from `level` to the next (100 at level 1, then 40 more each level).
pub fn xp_for(level: u32) -> u64 {
    100 + 40 * (level.max(1) as u64 - 1)
}

/// (level, xp into this level, xp this level needs) for a total.
pub fn level_of(total: u64) -> (u32, u64, u64) {
    let mut level = 1u32;
    let mut left = total;
    loop {
        let need = xp_for(level);
        if left < need {
            return (level, left, need);
        }
        left -= need;
        level += 1;
    }
}

// ------------------------------------------------------------------ streak

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Streak {
    pub days: u32,
    pub last_day: i64,
    pub best: u32,
    pub freezes: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreakEvent {
    /// Already trained today.
    Same,
    Started,
    Grew,
    /// Missed day(s) saved by freezes.
    Saved(u8),
    /// Missed days: it starts over.
    Reset,
}

pub const MAX_FREEZES: u8 = 2;

impl Streak {
    /// Days in a row as of `today` (0 if it's already broken and no freeze can save it).
    pub fn current(&self, today: i64) -> u32 {
        let missed = today - self.last_day - 1;
        if self.days == 0 || missed > self.freezes as i64 {
            0
        } else {
            self.days
        }
    }

    pub fn trained(&mut self, day: i64) -> StreakEvent {
        // Today again, or a date before the last training day (a clock set back): no change.
        if self.days > 0 && day <= self.last_day {
            return StreakEvent::Same;
        }
        let missed = day - self.last_day - 1;
        let ev = if self.days == 0 {
            self.days = 1;
            StreakEvent::Started
        } else if missed <= 0 {
            self.days += 1;
            StreakEvent::Grew
        } else if missed <= self.freezes as i64 {
            self.freezes -= missed as u8;
            self.days += 1;
            StreakEvent::Saved(missed as u8)
        } else {
            self.days = 1;
            StreakEvent::Reset
        };
        self.last_day = day;
        if self.days % 7 == 0 && self.freezes < MAX_FREEZES && ev != StreakEvent::Same {
            self.freezes += 1;
        }
        self.best = self.best.max(self.days);
        ev
    }
}

// ------------------------------------------------------------------ daily quests

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum QuestKind {
    #[default]
    Rounds,
    StarsInRound,
    Ranked,
    Minutes,
    Daily,
    Tracking,
    NewBest,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Quest {
    pub kind: QuestKind,
    pub title: String,
    pub goal: u32,
    pub progress: u32,
    pub xp: u32,
    pub done: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Quests {
    pub day: i64,
    pub list: Vec<Quest>,
}

fn mix(mut x: u64) -> u64 {
    x ^= x >> 33;
    x = x.wrapping_mul(0xff51_afd7_ed55_8ccd);
    x ^= x >> 33;
    x = x.wrapping_mul(0xc4ce_b9fe_1a85_ec53);
    x ^ (x >> 33)
}

/// Today's three quests (the same for everyone on that date): one easy, one skill, one stretch.
pub fn quests_for(day: i64) -> Vec<Quest> {
    let q = |kind, title: &str, goal, xp| Quest { kind, title: title.to_string(), goal, progress: 0, xp, done: false };
    let easy = [q(QuestKind::Rounds, "Play 3 rounds", 3, 60), q(QuestKind::Minutes, "Train for 5 minutes", 5, 60), q(QuestKind::Daily, "Play the daily challenge", 1, 70)];
    let skill = [q(QuestKind::StarsInRound, "Get 2 stars in a round", 2, 90), q(QuestKind::Tracking, "Play a tracking or laser round", 1, 70), q(QuestKind::NewBest, "Beat one of your best scores", 1, 100)];
    let stretch = [q(QuestKind::Ranked, "Play 2 ranked matches", 2, 120), q(QuestKind::StarsInRound, "Get 3 stars in a round", 3, 140), q(QuestKind::Rounds, "Play 8 rounds", 8, 130), q(QuestKind::Minutes, "Train for 15 minutes", 15, 130)];
    let h = mix(day as u64 ^ 0x0A11_C0DE);
    vec![easy[(h % 3) as usize].clone(), skill[((h >> 8) % 3) as usize].clone(), stretch[((h >> 16) % 4) as usize].clone()]
}

// ------------------------------------------------------------------ badges

/// (id, name, how you earn it)
pub const BADGES: [(&str, &str, &str); 16] = [
    ("first-round", "First steps", "Finish your first round"),
    ("rounds-25", "Regular", "Play 25 rounds"),
    ("rounds-100", "Dedicated", "Play 100 rounds"),
    ("rounds-500", "Machine", "Play 500 rounds"),
    ("three-stars", "Flawless", "Get 3 stars in a round"),
    ("streak-3", "On fire", "Train 3 days in a row"),
    ("streak-7", "Unstoppable", "Train 7 days in a row"),
    ("streak-30", "Iron will", "Train 30 days in a row"),
    ("placed", "Ranked", "Finish your placement matches"),
    ("marksman", "Marksman", "Reach Marksman in ranked"),
    ("expert", "Expert", "Reach Expert in ranked"),
    ("grandmaster", "Grandmaster", "Reach Grandmaster in ranked"),
    ("level-10", "Level 10", "Reach level 10"),
    ("level-25", "Level 25", "Reach level 25"),
    ("quests-10", "Quest hunter", "Finish 10 daily quests"),
    ("win-streak-5", "Hot hand", "Win 5 ranked matches in a row"),
];

pub fn badge_name(id: &str) -> &'static str {
    BADGES.iter().find(|b| b.0 == id).map(|b| b.1).unwrap_or("Badge")
}

// ------------------------------------------------------------------ everything together

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Growth {
    pub ranked: Ranked,
    pub xp: u64,
    pub streak: Streak,
    pub quests: Quests,
    pub quests_done: u32,
    pub badges: Vec<String>,
    pub rounds: u32,
    /// Seconds of training counted toward today's "minutes" quests.
    pub today_seconds: f64,
    /// Today's daily challenges that already gave their bonus (each gives it once a day).
    pub dailies_claimed: Vec<String>,
}

/// What a finished round earned (for the results screen).
#[derive(Debug, Clone, PartialEq)]
pub struct Reward {
    pub xp_parts: Vec<(String, u32)>,
    pub xp: u32,
    pub level_before: u32,
    pub level_after: u32,
    pub rank: Option<RankChange>,
    pub streak: StreakEvent,
    pub streak_days: u32,
    pub quests: Vec<(String, u32)>,
    pub badges: Vec<String>,
}

/// One finished round, as progression sees it.
pub struct RoundInfo<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub mode: Mode,
    pub laser: bool,
    pub score: f64,
    pub stars: u8,
    pub new_best: bool,
    pub seconds: f64,
    pub day: i64,
}

impl Growth {
    pub fn level(&self) -> (u32, u64, u64) {
        level_of(self.xp)
    }

    /// Today's quests (made fresh on a new day).
    pub fn quests_today(&mut self, day: i64) -> &mut Vec<Quest> {
        if self.quests.day != day || self.quests.list.is_empty() {
            self.quests = Quests { day, list: quests_for(day) };
            self.today_seconds = 0.0;
        }
        &mut self.quests.list
    }

    pub fn on_round(&mut self, r: &RoundInfo) -> Reward {
        let level_before = self.level().0;
        let ranked = r.id.starts_with("ranked-");
        let daily = r.id.starts_with("daily-");
        let first_today = r.day > self.streak.last_day || self.streak.days == 0;
        let streak = self.streak.trained(r.day);
        let streak_days = self.streak.days;
        self.rounds += 1;

        let mut parts: Vec<(String, u32)> = vec![("Round".into(), 20 + (r.score.max(0.0) / 2.0).round() as u32)];
        if r.stars > 0 {
            parts.push((format!("{} star{}", r.stars, if r.stars == 1 { "" } else { "s" }), 10 * r.stars as u32));
        }
        if r.new_best {
            parts.push(("New best".into(), 25));
        }
        if ranked {
            parts.push(("Ranked".into(), 40));
        }
        if daily {
            // Each of the day's challenges gives its bonus once; replays only give the round's XP.
            let today = format!("daily-{}", r.day);
            self.dailies_claimed.retain(|id| id == &today || id.starts_with(&format!("{today}-")));
            if !self.dailies_claimed.iter().any(|id| id == r.id) {
                self.dailies_claimed.push(r.id.to_string());
                parts.push(("Daily challenge".into(), 50));
                if self.dailies_claimed.len() == crate::core::training::DAILY_COUNT {
                    parts.push(("All 5 dailies".into(), 100));
                }
            }
        }
        if first_today {
            parts.push(("First round today".into(), 50));
        }
        if streak_days >= 2 {
            parts.push((format!("{streak_days} day streak"), (5 * streak_days).min(50)));
        }

        let rank = ranked.then(|| self.ranked.apply(r.score, r.name, r.day));

        // Quests.
        self.quests_today(r.day);
        self.today_seconds += r.seconds.max(0.0);
        let minutes = (self.today_seconds / 60.0).floor() as u32;
        let mut quest_done = Vec::new();
        for q in self.quests.list.iter_mut().filter(|q| !q.done) {
            match q.kind {
                QuestKind::Rounds => q.progress += 1,
                QuestKind::StarsInRound => q.progress = q.progress.max(r.stars as u32),
                QuestKind::Ranked => q.progress += ranked as u32,
                QuestKind::Minutes => q.progress = minutes,
                QuestKind::Daily => q.progress += daily as u32,
                QuestKind::Tracking => q.progress += (r.mode == Mode::Tracking || r.laser) as u32,
                QuestKind::NewBest => q.progress += r.new_best as u32,
            }
            if q.progress >= q.goal {
                q.progress = q.goal;
                q.done = true;
                quest_done.push((q.title.clone(), q.xp));
            }
        }
        self.quests_done += quest_done.len() as u32;
        for (t, xp) in &quest_done {
            parts.push((format!("Quest: {t}"), *xp));
        }

        let xp: u32 = parts.iter().map(|p| p.1).sum();
        self.xp += xp as u64;
        let level_after = self.level().0;
        let badges = self.new_badges(r.stars, level_after);
        Reward { xp_parts: parts, xp, level_before, level_after, rank, streak, streak_days, quests: quest_done, badges }
    }

    fn new_badges(&mut self, stars: u8, level: u32) -> Vec<String> {
        let rk = &self.ranked;
        let earned = |id: &str| -> bool {
            match id {
                "first-round" => self.rounds >= 1,
                "rounds-25" => self.rounds >= 25,
                "rounds-100" => self.rounds >= 100,
                "rounds-500" => self.rounds >= 500,
                "three-stars" => stars >= 3,
                "streak-3" => self.streak.days >= 3,
                "streak-7" => self.streak.days >= 7,
                "streak-30" => self.streak.days >= 30,
                "placed" => rk.placed(),
                "marksman" => rk.placed() && tier_of(rk.best_step) >= 3,
                "expert" => rk.placed() && tier_of(rk.best_step) >= 5,
                "grandmaster" => rk.placed() && tier_of(rk.best_step) >= 8,
                "level-10" => level >= 10,
                "level-25" => level >= 25,
                "quests-10" => self.quests_done >= 10,
                "win-streak-5" => rk.win_streak >= 5,
                _ => false,
            }
        };
        let new: Vec<String> = BADGES.iter().map(|b| b.0).filter(|id| !self.badges.iter().any(|h| h == id) && earned(id)).map(String::from).collect();
        self.badges.extend(new.iter().cloned());
        new
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(id: &str, score: f64, stars: u8, day: i64) -> RoundInfo<'_> {
        RoundInfo { id, name: "t", mode: Mode::Flick, laser: false, score, stars, new_best: false, seconds: 60.0, day }
    }

    #[test]
    fn names_and_expectations_climb() {
        assert_eq!(rank_name(0), "Iron 1");
        assert_eq!(rank_name(4), "Iron 5");
        assert_eq!(rank_name(5), "Novice 1");
        assert_eq!(rank_name(STEPS - 1), "Grandmaster 5");
        assert_eq!(rank_name(999), "Grandmaster 5");
        for s in 1..STEPS {
            assert!(expected(s) > expected(s - 1));
        }
        assert!((expected(0) - 35.0).abs() < 1e-9 && (expected(STEPS - 1) - 150.0).abs() < 1e-9);
    }

    #[test]
    fn placements_then_rp_moves_with_shield() {
        let mut r = Ranked::default();
        for i in 0..PLACEMENTS {
            let c = r.apply(95.0, "m", 1);
            if i + 1 < PLACEMENTS {
                assert_eq!(c.placing, Some(i + 1));
            } else {
                assert!(c.placed_now);
            }
        }
        assert!(r.placed());
        assert!(expected(r.step) <= 95.0 && (r.step == PLACEMENT_CAP || expected(r.step + 1) > 95.0));
        assert_eq!(r.rp, 50);
        // A great match gains RP; three in a row promote and arm the shield.
        let start = r.step;
        let mut promoted = false;
        for _ in 0..4 {
            let c = r.apply(expected(r.step) + 30.0, "m", 2);
            assert!(c.won && c.delta >= 8);
            promoted |= c.promoted;
        }
        assert!(promoted && r.step > start && r.shield);
        // A bad match right after a promotion is caught by the shield.
        r.rp = 3;
        let c = r.apply(expected(r.step) - 60.0, "m", 3);
        assert!(c.shield_used && !c.demoted && r.rp == 0);
        // The next one drops a division.
        let before = r.step;
        let c = r.apply(expected(r.step) - 60.0, "m", 3);
        assert!(c.demoted && r.step == before - 1);
        // Losses always cost something, never more than 30.
        assert!(c.delta <= -5 && c.delta >= -30);
    }

    #[test]
    fn placement_never_starts_above_the_cap_and_iron_stays_iron() {
        let mut r = Ranked::default();
        for _ in 0..PLACEMENTS {
            r.apply(500.0, "m", 1);
        }
        assert_eq!(r.step, PLACEMENT_CAP);
        let mut low = Ranked::default();
        for _ in 0..PLACEMENTS {
            low.apply(0.0, "m", 1);
        }
        assert_eq!(low.step, 0);
        for _ in 0..5 {
            low.apply(0.0, "m", 2);
        }
        assert_eq!((low.step, low.rp), (0, 0), "can't fall below Iron 1");
    }

    #[test]
    fn levels_get_longer() {
        assert_eq!(level_of(0), (1, 0, 100));
        assert_eq!(level_of(100), (2, 0, 140));
        assert_eq!(level_of(239), (2, 139, 140));
        assert_eq!(level_of(240), (3, 0, 180));
    }

    #[test]
    fn streak_grows_freezes_save_and_breaks() {
        let mut s = Streak::default();
        assert_eq!(s.trained(10), StreakEvent::Started);
        assert_eq!(s.trained(10), StreakEvent::Same);
        for d in 11..=16 {
            assert_eq!(s.trained(d), StreakEvent::Grew);
        }
        assert_eq!((s.days, s.freezes), (7, 1), "a week earns a freeze");
        assert_eq!(s.current(18), 7, "one missed day is covered");
        assert_eq!(s.trained(18), StreakEvent::Saved(1));
        assert_eq!((s.days, s.freezes), (8, 0));
        assert_eq!(s.current(21), 0);
        assert_eq!(s.trained(21), StreakEvent::Reset);
        assert_eq!((s.days, s.best), (1, 8));
        // A round dated before the last training day (clock set back) changes nothing.
        assert_eq!(s.trained(15), StreakEvent::Same);
        assert_eq!((s.days, s.last_day), (1, 21));
    }

    #[test]
    fn quests_are_fixed_per_day_and_complete() {
        assert_eq!(quests_for(100), quests_for(100));
        assert_eq!(quests_for(100).len(), 3);
        let mut g = Growth::default();
        let q = g.quests_today(100).clone();
        for _ in 0..10 {
            g.on_round(&RoundInfo { id: "ranked-flick", name: "r", mode: Mode::Tracking, laser: false, score: 120.0, stars: 3, new_best: true, seconds: 120.0, day: 100 });
        }
        g.on_round(&info("daily-100", 90.0, 2, 100));
        assert!(g.quests.list.iter().all(|x| x.done), "{q:?} -> {:?}", g.quests.list);
        assert_eq!(g.quests_done, 3);
        // A new day brings new quests.
        g.on_round(&info("x", 50.0, 1, 101));
        assert_eq!(g.quests.day, 101);
    }

    #[test]
    fn rounds_give_xp_levels_and_badges() {
        let mut g = Growth::default();
        let r = g.on_round(&info("path-1-1", 90.0, 2, 200));
        assert!(r.xp >= 20 + 45 + 20 + 50, "{:?}", r.xp_parts);
        assert_eq!(r.streak, StreakEvent::Started);
        assert!(r.badges.contains(&"first-round".to_string()));
        let r2 = g.on_round(&info("path-1-1", 90.0, 3, 200));
        assert!(!r2.xp_parts.iter().any(|p| p.0 == "First round today"));
        assert!(r2.badges.contains(&"three-stars".to_string()));
        // Badges are only given once.
        let r3 = g.on_round(&info("path-1-1", 90.0, 3, 200));
        assert!(r3.badges.is_empty());
        // Ranked rounds report the rank change.
        let r4 = g.on_round(&info("ranked-flick", 90.0, 2, 200));
        assert!(r4.rank.is_some() && r4.xp_parts.iter().any(|p| p.0 == "Ranked"));
        assert!(g.level().0 >= 2);
    }

    #[test]
    fn ranked_matches_rotate_with_fresh_seeds() {
        let a = ranked_match(1);
        let b = ranked_match(2);
        assert!(a.id.starts_with("ranked-") && b.id.starts_with("ranked-"));
        assert_ne!(a.seed, b.seed);
        let ids: std::collections::HashSet<String> = (0..12).map(|n| ranked_match(n).id).collect();
        assert_eq!(ids.len(), ranked_pool().len(), "every pool round comes up");
    }
}
