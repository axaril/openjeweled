//! The speed bonus of blitz and alchemy blitz, the ignition meter that it unlocks, and blazing speed.
//!
//! After `old_assets/BLITZ_SPEC.md`, `old_assets/blazing_speed.md` and `old_assets/protection_rules.md`. The last two count in hundredths of a
//! second, and in points that blitz multiplies by five.

use crate::sim::{
    Event, GemState, MoveId, Pos, Sim, TICK_HZ, positions, specials::explosions::ticks,
};
use serde::{Deserialize, Serialize};

/// The first bonus takes this many matches, within so many seconds.
const FIRST_MATCHES: usize = 3;
const FIRST_WITHIN: f32 = 3.0;
/// Points on top of a match for the first bonus, and how many more for each match after that.
const FIRST_BONUS: u32 = 200;
const BONUS_STEP: u32 = 100;
/// The streak at which the bonus is at its highest, 1000, and the meter is unlocked.
pub const TOP_STREAK: u32 = 9;

/// How long a streak lasts without a match, in seconds, and how much longer for each match in it.
const PATIENCE: f32 = 1.5;
const PATIENCE_STEP: f32 = 0.1375;

/// A match brings the charge this much of the way to a goal past full, but no more than the most.
const CHARGE_GOAL: f32 = 1.5;
const CHARGE_RATE: f32 = 0.12;
const CHARGE_MOST: f32 = 0.16;
/// The charge starts to leak after so many seconds without a match, and sooner the fuller it is.
const LEAK_AFTER: f32 = 1.8;
const LEAK_SOONER: f32 = 0.8;
/// How much of it is left after each tick: 0.993 for each hundredth of a second.
const LEAK: f32 = 0.994_163;
/// Less than this is nothing.
const LEAST_CHARGE: f32 = 0.005;

/// How long blazing speed lasts, in ticks.
const BLAZE_TIME: u32 = 8 * TICK_HZ as u32;
/// How much quicker swaps and clears are with a full charge, and how much of that goes for gravity.
const QUICKER: f32 = 0.65;

/// How the state of the board protects the streak and the charge from running out.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::sim) enum Protection {
    /// The board is at rest, but for swaps.
    None,
    /// Gems fall, match or are about to explode. The time since the last match stops growing, but a
    /// charge that leaks already goes on leaking.
    Pause,
    /// Lightning strikes. The time since the last match starts over once that has ended.
    Refresh,
}

/// How quickly the player has been matching.
#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
pub(in crate::sim) struct Speed {
    /// In ticks. Stands still while there is any [`Protection`].
    clock: u32,
    /// When the latest matches were made, newest first, by that clock.
    matched: [Option<u32>; FIRST_MATCHES - 1],
    /// The latest move that has been counted. It may make two matches, at different times.
    counted: Option<MoveId>,
    /// How many matches in a row have earned a bonus.
    streak: u32,
    /// How full the ignition meter is, from 0 to 1.
    charge: f32,
    /// How much the latest move has added to it. A second match by the same swap adds as much again.
    added: f32,
    /// Ticks of blazing speed that are left.
    blaze: u32,
}

/// What a match has earned.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Credit {
    bonus: u32,
    streak: u32,
    ignites: bool,
}

/// Points on top of a match.
fn bonus(streak: u32) -> u32 {
    match streak {
        0 => 0,
        n => FIRST_BONUS + BONUS_STEP * (n.min(TOP_STREAK) - 1),
    }
}

impl Speed {
    pub(in crate::sim) fn is_blazing(&self) -> bool {
        self.blaze > 0
    }

    /// As it is to be saved, with the board at rest. The moves of a restored game are counted anew, so
    /// none of them has been counted yet.
    pub(in crate::sim) fn saved(self) -> Self {
        Self {
            counted: None,
            added: 0.0,
            ..self
        }
    }

    /// Whether there can be such a state. One read from a file may hold anything.
    pub(in crate::sim) fn is_sound(&self) -> bool {
        // Far more than a game takes, but far from overflowing.
        self.clock <= u32::MAX / 2
            && self.streak <= u32::MAX / 2
            && self.matched.iter().flatten().all(|&at| at <= self.clock)
            && (0.0..=1.0).contains(&self.charge)
            && self.blaze <= BLAZE_TIME
            && self.saved() == *self
    }

    /// The player's move has made a match.
    fn credit(&mut self, id: MoveId) -> Option<Credit> {
        if self.counted == Some(id) {
            let added = self.added;
            return self.add_charge(added).then_some(Credit {
                bonus: 0,
                streak: self.streak,
                ignites: true,
            });
        }
        self.counted = Some(id);
        self.added = 0.0;
        let mut ignites = false;
        if self.streak > 0 {
            // Not by the match that unlocks the meter, but from the next one on.
            if self.streak >= TOP_STREAK && self.blaze == 0 {
                let step = CHARGE_RATE * (CHARGE_GOAL - self.charge);
                self.added = step.min(CHARGE_MOST);
                ignites = self.add_charge(self.added);
            }
            self.streak += 1;
        } else if let Some(first) = self.matched[FIRST_MATCHES - 2]
            && self.clock - first <= ticks(FIRST_WITHIN)
        {
            self.streak = 1;
        }
        self.matched.rotate_right(1);
        self.matched[0] = Some(self.clock);
        (self.streak > 0).then(|| Credit {
            bonus: bonus(self.streak),
            streak: self.streak,
            ignites,
        })
    }

    /// Fill the meter further, unless it burns already. Returns whether that starts blazing speed.
    fn add_charge(&mut self, amount: f32) -> bool {
        if self.blaze > 0 {
            return false;
        }
        self.charge = (self.charge + amount).min(1.0);
        let ignites = self.charge >= 1.0;
        if ignites {
            self.blaze = BLAZE_TIME;
        }
        ignites
    }

    /// Let a tick of blazing speed pass, if there is any left.
    pub(in crate::sim) fn burn(&mut self) {
        if self.blaze > 0 {
            self.blaze -= 1;
            if self.blaze == 0 {
                self.charge = 0.0;
            }
        }
    }

    /// Let a tick pass for the streak and the charge.
    pub(in crate::sim) fn advance(&mut self, protection: Protection) {
        match protection {
            Protection::None => self.clock += 1,
            Protection::Pause => {}
            Protection::Refresh => {
                if self.streak > 0 {
                    self.matched[0] = Some(self.clock);
                }
            }
        }
        let Some(last) = self.matched[0].filter(|_| self.streak > 0) else {
            return;
        };
        let idle = self.clock - last;
        let steps = (self.streak + 1).min(TOP_STREAK + 1) as f32;
        if idle > ticks(PATIENCE + PATIENCE_STEP * steps) {
            // Blazing speed goes on, but only as far as the explosions go.
            *self = Self {
                clock: self.clock,
                counted: self.counted,
                blaze: self.blaze,
                ..Self::default()
            };
        } else if self.blaze == 0 && idle > ticks(LEAK_AFTER - LEAK_SOONER * self.charge) {
            self.charge *= LEAK;
            if self.charge <= LEAST_CHARGE {
                self.charge = 0.0;
            }
        }
    }
}

impl Sim {
    fn speed(&self) -> Option<&Speed> {
        self.rules.blitz().map(|blitz| &blitz.speed)
    }

    /// The bonus that the latest match has earned, or 0.
    pub fn speed_bonus(&self) -> u32 {
        let factor = self.multiplier().unwrap_or(1);
        self.speed().map_or(0, |speed| bonus(speed.streak) * factor)
    }

    pub fn is_blazing(&self) -> bool {
        self.speed().is_some_and(Speed::is_blazing)
    }

    /// How full the ignition meter is, from 0 to 1, if it is unlocked. During blazing speed, how much of
    /// that is left.
    pub fn ignition(&self) -> Option<f32> {
        let speed = self.speed()?;
        if speed.blaze > 0 {
            Some(speed.blaze as f32 / BLAZE_TIME as f32)
        } else {
            (speed.streak >= TOP_STREAK).then_some(speed.charge)
        }
    }

    /// What protects the streak at this moment.
    pub(in crate::sim) fn protection(&self) -> Protection {
        // Swaps do not, or one could keep a streak alive with those that match nothing.
        let is_ready = |p: Pos| {
            self.gem(p).is_some_and(|gem| {
                gem.at_rest(p.row) || matches!(gem.state, GemState::Swapping { .. })
            })
        };
        if self.is_detonating() {
            Protection::Refresh
        } else if self.hold > 0 || !self.waiting.is_empty() || !positions().all(is_ready) {
            Protection::Pause
        } else {
            Protection::None
        }
    }

    /// How many times as fast as usual gems swap, swell when matched, and are pulled into a new special
    /// gem. After `old_assets/speed-bonus-clearing.md`, but with ticks of our own.
    pub(in crate::sim) fn animation_rate(&self) -> f32 {
        1.0 + QUICKER * self.speed().map_or(0.0, |speed| speed.charge)
    }

    /// How many times as strong as usual gravity is.
    pub(in crate::sim) fn gravity_rate(&self) -> f32 {
        1.0 + QUICKER * (self.animation_rate() - 1.0)
    }

    /// The move that has made this match by a swap, if it is not from a cascade.
    pub(in crate::sim) fn swap_behind(&self, cells: &[Pos]) -> Option<MoveId> {
        let at = *cells.iter().find(|p| self.swapped.contains(p))?;
        Some(self.gem(at)?.cause?.move_id)
    }

    /// Give a move that has made a match, with the swapped gem at `at`, its speed bonus.
    pub(in crate::sim) fn credit_speed(&mut self, id: MoveId, at: Pos, events: &mut Vec<Event>) {
        if !self.accepts_moves() {
            return;
        }
        let factor = self.multiplier().unwrap_or(1);
        let Some(blitz) = self.rules.blitz_mut() else {
            return;
        };
        let Some(credit) = blitz.speed.credit(id) else {
            return;
        };
        // Not a part of the points of the move, or every quick one would earn a compliment and a replay.
        let points = credit.bonus * factor;
        self.score += points;
        // None for the second match of a swap.
        if points > 0 {
            events.push(Event::SpeedBonus {
                at,
                points,
                streak: credit.streak,
            });
        }
        if credit.ignites {
            events.push(Event::BlazingSpeed);
        }
    }

    /// For tests: a streak that has just unlocked the meter.
    #[cfg(test)]
    pub(in crate::sim) fn unlock_meter(&mut self) {
        if let Some(blitz) = self.rules.blitz_mut() {
            blitz.speed = Speed {
                matched: [Some(0); FIRST_MATCHES - 1],
                streak: TOP_STREAK,
                ..Speed::default()
            };
        }
    }

    /// For tests: blazing speed that has just begun.
    #[cfg(test)]
    pub(in crate::sim) fn set_ablaze(&mut self) {
        if let Some(blitz) = self.rules.blitz_mut() {
            blitz.speed = Speed {
                matched: [Some(0); FIRST_MATCHES - 1],
                streak: 2 * TOP_STREAK,
                charge: 1.0,
                blaze: BLAZE_TIME,
                ..Speed::default()
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Let so many seconds pass.
    fn pass(speed: &mut Speed, seconds: f32, protection: Protection) {
        for _ in 0..ticks(seconds) {
            speed.burn();
            speed.advance(protection);
        }
    }

    #[test]
    fn a_pause_keeps_the_time_that_is_left() {
        let mut speed = quick(11);
        pass(&mut speed, 2.8, Protection::None);
        pass(&mut speed, 60.0, Protection::Pause);
        assert_eq!(speed.streak, TOP_STREAK);
        pass(&mut speed, 0.05, Protection::None);
        assert_eq!(speed.streak, TOP_STREAK);
        pass(&mut speed, 0.1, Protection::None);
        assert_eq!(speed.streak, 0);
    }

    #[test]
    fn a_refresh_gives_all_the_time_again() {
        let mut speed = quick(11);
        pass(&mut speed, 2.8, Protection::None);
        pass(&mut speed, 1.0, Protection::Refresh);
        pass(&mut speed, 2.8, Protection::None);
        assert_eq!(speed.streak, TOP_STREAK);
        pass(&mut speed, 0.1, Protection::None);
        assert_eq!(speed.streak, 0);
    }

    #[test]
    fn a_leak_goes_on_during_a_pause_but_not_during_lightning() {
        let mut speed = quick(17);
        let full = speed.charge;
        let grace = LEAK_AFTER - LEAK_SOONER * full;
        // It has not begun yet.
        pass(&mut speed, grace - 0.05, Protection::None);
        pass(&mut speed, 1.0, Protection::Pause);
        assert_eq!(speed.charge, full);
        // Now it has. It stops by itself once there is so little that the time allows for it.
        pass(&mut speed, 0.1, Protection::None);
        let before = speed.charge;
        assert!(before < full);
        pass(&mut speed, 0.02, Protection::Pause);
        let paused = speed.charge;
        assert!(paused < before);
        pass(&mut speed, 1.0, Protection::Refresh);
        assert_eq!(
            speed.charge, paused,
            "nothing leaks, and nothing comes back"
        );
        pass(&mut speed, grace - 0.05, Protection::None);
        assert_eq!(speed.charge, paused);
    }

    /// Make a match after so many seconds.
    fn after(speed: &mut Speed, seconds: f32) -> Option<Credit> {
        pass(speed, seconds, Protection::None);
        speed.credit(speed.counted.map_or(0, |id| id + 1))
    }

    /// So many matches, one every half second.
    fn quick(matches: usize) -> Speed {
        let mut speed = Speed::default();
        for _ in 0..matches {
            after(&mut speed, 0.5);
        }
        speed
    }

    #[test]
    fn the_bonus_starts_with_the_third_match_and_grows_to_1000() {
        let mut speed = Speed::default();
        let bonuses: Vec<u32> = (0..13)
            .map(|_| after(&mut speed, 0.5).map_or(0, |credit| credit.bonus))
            .collect();
        assert_eq!(
            bonuses,
            [
                0, 0, 200, 300, 400, 500, 600, 700, 800, 900, 1000, 1000, 1000
            ]
        );
    }

    #[test]
    fn three_matches_must_be_made_within_three_seconds() {
        for (gap, is_quick) in [(1.5, true), (1.6, false)] {
            let mut speed = Speed::default();
            let credits = [0; 3].map(|_| after(&mut speed, gap));
            assert_eq!(credits[2].is_some(), is_quick, "{gap}");
        }
    }

    #[test]
    fn a_move_counts_once() {
        let mut speed = quick(3);
        assert_eq!(speed.credit(speed.counted.unwrap()), None);
    }

    #[test]
    fn a_second_match_by_the_same_swap_charges_as_much_again() {
        // The eleventh unlocks the meter, but does not charge it, however many matches it makes.
        let mut speed = quick(11);
        let again = |speed: &mut Speed| speed.credit(speed.counted.unwrap());
        assert_eq!(again(&mut speed), None);
        assert_eq!(speed.charge, 0.0);
        while !speed.is_blazing() {
            let before = speed.charge;
            let streak = speed.streak;
            after(&mut speed, 0.5);
            let once = speed.charge;
            // By the first match already.
            let was_blazing = speed.is_blazing();
            let credit = again(&mut speed);
            assert_eq!(speed.streak, streak + 1);
            assert!((speed.charge - (2.0 * once - before).min(1.0)).abs() < 1e-6);
            let ignites = credit.is_some_and(|credit| credit.ignites && credit.bonus == 0);
            assert_eq!(ignites, speed.is_blazing() && !was_blazing);
        }
        // Instead of nine.
        assert_eq!(speed.streak, TOP_STREAK + 5);
    }

    #[test]
    fn the_meter_fills_as_in_the_original() {
        // The bonus is at 1000 with the eleventh.
        let mut speed = quick(11);
        assert_eq!(speed.charge, 0.0);
        for (i, expected) in [16.0, 32.0, 46.2, 58.6, 69.6, 79.2, 87.7, 95.2, 100.0]
            .into_iter()
            .enumerate()
        {
            let credit = after(&mut speed, 0.5).unwrap();
            let percent = speed.charge * 100.0;
            assert!((percent - expected).abs() < 0.1, "{percent} not {expected}");
            assert_eq!(credit.ignites, i == 8);
        }
        assert_eq!(speed.blaze, BLAZE_TIME);
    }

    #[test]
    fn being_slow_drains_the_meter_and_then_ends_the_streak() {
        let mut speed = quick(15);
        let full = speed.charge;
        let mut wait = |seconds| {
            pass(&mut speed, seconds, Protection::None);
            (speed.charge, speed.streak)
        };
        assert_eq!(wait(LEAK_AFTER - LEAK_SOONER * full), (full, 13));
        let (charge, streak) = wait(0.2);
        assert!(charge < full && charge > 0.0 && streak == 13);
        // The streak lasts for 2.875 s.
        assert_eq!(wait(2.9), (0.0, 0));
    }

    #[test]
    fn blazing_speed_lasts_eight_seconds_however_quick_one_is() {
        let mut speed = quick(20);
        for _ in 0..15 {
            after(&mut speed, 0.5);
            assert!(speed.blaze > 0 && speed.charge == 1.0);
        }
        speed.burn();
        after(&mut speed, 0.5);
        assert!(speed.blaze == 0 && speed.streak > TOP_STREAK);
        assert!(speed.charge < 0.2, "starts anew");
    }

    #[test]
    fn blazing_speed_outlasts_the_streak() {
        let mut speed = quick(20);
        pass(&mut speed, 4.0, Protection::None);
        assert!(speed.blaze > 0 && speed.streak == 0 && speed.charge == 0.0);
    }
}
