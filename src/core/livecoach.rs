// SPDX-License-Identifier: MIT
//! The live coach: one short tip during a training round, read from your last few shots.
//! Flick rounds look at where each first click landed along and across the flick (in target
//! radii), how many first clicks hit, and shots taken while still moving; tracking rounds look at
//! the share of the last seconds on target. A tip only changes when the pattern does, so it never
//! nags. The app shows the tip's text (translated) for a few seconds.

/// One first click on a target: where it landed along the flick (+ = past the target) and
/// across it, both in target radii, and whether it hit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shot {
    pub along: f32,
    pub across: f32,
    pub hit: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tip {
    /// Shots while still sliding in a movement round.
    StopFirst,
    /// First clicks land past the target.
    Overshoot,
    /// First clicks land short of the target.
    Undershoot,
    /// First clicks drift to the side of the flick line.
    Sideways,
    /// Clicking before the crosshair is on the target, with no clear direction.
    SettleFirst,
    /// Nearly every first click hits.
    GoFaster,
    /// Tracking: too little time on the target.
    MatchSpeed,
    /// Tracking: nearly all the time on the target.
    LockedOn,
}

impl Tip {
    /// The English text (the app translates it).
    pub fn text(self) -> &'static str {
        match self {
            Tip::StopFirst => "Stop moving, then shoot: shots while sliding don't count.",
            Tip::Overshoot => "You flick past the target: slow down near the end.",
            Tip::Undershoot => "You stop short: carry the flick all the way.",
            Tip::Sideways => "Your flicks drift to the side: keep the line straight.",
            Tip::SettleFirst => "Clicking too early: let the crosshair land, then click.",
            Tip::GoFaster => "Clean first clicks: now go a bit faster.",
            Tip::MatchSpeed => "Match the target's speed: smooth, small corrections.",
            Tip::LockedOn => "Locked on: keep that smooth follow.",
        }
    }

    /// A tip about something to fix (as opposed to praise).
    pub fn is_fix(self) -> bool {
        !matches!(self, Tip::GoFaster | Tip::LockedOn)
    }
}

/// How many recent first clicks a flick tip looks at.
pub const WINDOW: usize = 6;

/// The tip for a flick round from the last first clicks (oldest first) and how many shots in the
/// same stretch were taken while moving. None until there are enough shots or no clear pattern.
pub fn flick_tip(shots: &[Shot], moving_shots: u32) -> Option<Tip> {
    if moving_shots >= 2 {
        return Some(Tip::StopFirst);
    }
    if shots.len() < 5 {
        return None;
    }
    let last = &shots[shots.len().saturating_sub(WINDOW)..];
    let n = last.len();
    let over = last.iter().filter(|s| s.along > 0.6).count();
    let under = last.iter().filter(|s| s.along < -0.6).count();
    let side = last.iter().filter(|s| s.across.abs() > 1.0).count();
    let hits = last.iter().filter(|s| s.hit).count();
    let half = n.div_ceil(2);
    if over >= half && over > under * 2 {
        return Some(Tip::Overshoot);
    }
    if under >= half && under > over * 2 {
        return Some(Tip::Undershoot);
    }
    if side >= half {
        return Some(Tip::Sideways);
    }
    if hits * 5 <= n * 2 {
        return Some(Tip::SettleFirst);
    }
    if hits * 6 >= n * 5 {
        return Some(Tip::GoFaster);
    }
    None
}

/// The tip for a tracking round from the share (0-1) of the last few seconds on the target.
pub fn tracking_tip(on_target_recent: f64, seconds_in: f64) -> Option<Tip> {
    if seconds_in < 4.0 {
        return None;
    }
    if on_target_recent < 0.45 {
        Some(Tip::MatchSpeed)
    } else if on_target_recent > 0.8 {
        Some(Tip::LockedOn)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shots(along: f32, across: f32, hit: bool, n: usize) -> Vec<Shot> {
        vec![Shot { along, across, hit }; n]
    }

    #[test]
    fn reads_the_pattern_of_the_last_shots() {
        assert_eq!(flick_tip(&shots(0.0, 0.0, true, 3), 0), None, "too few shots");
        assert_eq!(flick_tip(&shots(1.2, 0.1, false, 6), 0), Some(Tip::Overshoot));
        assert_eq!(flick_tip(&shots(-1.4, 0.0, false, 6), 0), Some(Tip::Undershoot));
        assert_eq!(flick_tip(&shots(0.1, 1.6, false, 6), 0), Some(Tip::Sideways));
        assert_eq!(flick_tip(&shots(0.2, 0.3, false, 6), 0), Some(Tip::SettleFirst), "misses with no direction");
        assert_eq!(flick_tip(&shots(0.1, 0.1, true, 6), 0), Some(Tip::GoFaster));
        assert_eq!(flick_tip(&shots(0.0, 0.0, true, 6), 3), Some(Tip::StopFirst), "moving shots come first");
        // Mixed: half hit, no direction: nothing to say.
        let mut mixed = shots(0.1, 0.1, true, 3);
        mixed.extend(shots(0.3, -0.3, false, 3));
        assert_eq!(flick_tip(&mixed, 0), None);
        // Only the last 6 count: old overshoots don't matter after clean shots.
        let mut late = shots(1.5, 0.0, false, 10);
        late.extend(shots(0.0, 0.0, true, 6));
        assert_eq!(flick_tip(&late, 0), Some(Tip::GoFaster));
    }

    #[test]
    fn tracking_tips_wait_and_read_the_share() {
        assert_eq!(tracking_tip(0.2, 2.0), None, "not in the first seconds");
        assert_eq!(tracking_tip(0.3, 6.0), Some(Tip::MatchSpeed));
        assert_eq!(tracking_tip(0.9, 6.0), Some(Tip::LockedOn));
        assert_eq!(tracking_tip(0.6, 6.0), None);
        assert!(Tip::Overshoot.is_fix() && !Tip::GoFaster.is_fix());
    }
}
