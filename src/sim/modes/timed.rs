//! What games against the clock have in common: the clock, and the end of the game. The bonus for being quick is
//! in `speed.rs`, and the final hurrah in `hurrah.rs`.
//!
//! This is not a way to play. Those that are, such as `blitz.rs`, hold a [`Timed`] and hand over to it.

use super::{Stage, SwapOutcome, speed::Speed};
use crate::sim::{Event, Sim, TICK_HZ, board::Board};

/// Blitz, and alchemy blitz as well, multiplies all base points by this. The speed bonus has it included already.
pub(in crate::sim) const TIMED_FACTOR: u32 = 5;
/// How long the board is at rest, after the opening drop or in a saved game, before the game starts, in ticks.
pub(in crate::sim) const GO_AFTER: u32 = (0.5 * TICK_HZ) as u32;
/// How long after the time is up the final hurrah begins, in ticks. Later if the board is not at rest.
const HURRAH_AFTER: u32 = (1.25 * TICK_HZ) as u32;
/// How long the board is shown at rest before the game is over, in ticks.
const OUTRO: u32 = (1.5 * TICK_HZ) as u32;

/// What a game against the clock keeps track of besides the board.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(in crate::sim) struct Timed {
    /// Until then the clock stands still, and no moves can be made.
    has_started: bool,
    /// Ticks until the start, once the opening drop has come to rest.
    until_go: u32,
    left: u32,
    /// How much was left at the start, or when time was last added. The clock is full at this.
    full: u32,
    /// Ticks until the final hurrah may begin, once the time is up.
    until_hurrah: u32,
    /// Ticks since everything has come to rest for good after the time was up.
    rested: u32,
    pub(in crate::sim) speed: Speed,
}

impl Timed {
    /// `time` is how long it lasts, in ticks.
    pub(in crate::sim) fn new(time: u32) -> Self {
        Self {
            has_started: false,
            until_go: GO_AFTER,
            left: time,
            full: time,
            until_hurrah: HURRAH_AFTER,
            rested: 0,
            speed: Speed::default(),
        }
    }

    /// Go on with a saved game. It has a start of its own, unless the time was up already: then only its
    /// ending is left. The clock is full at `full`, or at `time` if that is more.
    pub(in crate::sim) fn restore(time: u32, full: u32, speed: Speed) -> Self {
        let timed = Self {
            full: full.max(time),
            speed,
            ..Self::new(time)
        };
        Self {
            has_started: timed.is_time_up(),
            ..timed
        }
    }

    pub(in crate::sim) fn stage(&self) -> Stage {
        if !self.has_started {
            Stage::Starting
        } else if self.is_time_up() {
            Stage::Ending
        } else {
            Stage::Playing
        }
    }

    pub(in crate::sim) fn time_left(&self) -> u32 {
        self.left
    }

    pub(in crate::sim) fn full_time(&self) -> u32 {
        self.full
    }

    /// The clock is full again with what is left now.
    pub(in crate::sim) fn add_time(&mut self, ticks: u32) {
        if ticks > 0 {
            self.left += ticks;
            self.full = self.left;
        }
    }

    /// Whether the time is up. Blazing speed that is left at 0 is played out first.
    pub(in crate::sim) fn is_time_up(&self) -> bool {
        self.left == 0 && !self.speed.is_blazing()
    }

    /// Whether there can be such a game with no more than `most` ticks left.
    pub(in crate::sim) fn is_sound(&self, most: u32) -> bool {
        self.left <= most && self.full <= most && self.speed.is_sound()
    }

    /// Start on the next tick, if the board is at rest.
    #[cfg(test)]
    pub(in crate::sim) fn skip_wait(&mut self) {
        self.until_go = 0;
    }

    #[cfg(test)]
    pub(in crate::sim) fn set_time_left(&mut self, ticks: u32) {
        self.left = ticks;
    }

    /// Let a tick pass.
    pub(in crate::sim) fn step(&mut self, board: &mut Board, events: &mut Vec<Event>) {
        if !self.has_started {
            if !board.is_settled() {
                return;
            }
            if self.until_go > 0 {
                self.until_go -= 1;
            } else {
                self.has_started = true;
                events.push(Event::Started);
            }
        } else if !self.is_time_up() {
            // Time and blazing speed stand still during matches, so that nothing is lost by watching.
            // But blazing speed is all explosions, so then the time runs on.
            let is_matching = board.is_matching();
            if !is_matching || self.speed.is_blazing() {
                self.left = self.left.saturating_sub(1);
            }
            if !is_matching {
                self.speed.burn();
            }
            // The streak and the charge have rules of their own.
            self.speed.advance(board.protection());
            if self.is_time_up() {
                self.speed = Speed::default();
                events.push(Event::TimeUp);
            }
        } else {
            self.step_ending(board, events);
        }
    }

    /// What happens after the time is up: the last moves play out, all special gems go off until
    /// there are none left, and then the game is over. All of it still counts.
    fn step_ending(&mut self, board: &mut Board, events: &mut Vec<Event>) {
        self.until_hurrah = self.until_hurrah.saturating_sub(1);
        if board.is_settled() && board.active.is_empty() && self.rested < OUTRO {
            if board.gems().all(|(_, gem)| gem.special.is_none()) {
                self.rested += 1;
                if self.rested == OUTRO {
                    events.push(Event::GameOver);
                }
            } else if self.until_hurrah == 0 {
                board.begin_hurrah();
            }
        }
        board.advance_hurrah();
    }

    /// Give the moves that have made a match by their swap a speed bonus, times `factor`.
    pub(in crate::sim) fn credit_swaps(
        &mut self,
        factor: u32,
        board: &mut Board,
        swaps: &[SwapOutcome],
        events: &mut Vec<Event>,
    ) {
        for swap in swaps {
            let SwapOutcome::Matched { matched, .. } = swap else {
                continue;
            };
            if self.stage() != Stage::Playing {
                return;
            }
            let Some(credit) = self.speed.credit(swap.move_id()) else {
                continue;
            };
            // Not a part of the points of the move, or every quick one would earn a compliment and a replay.
            let points = credit.bonus * factor;
            board.score += points;
            // None for the second match of a swap.
            if points > 0 {
                events.push(Event::SpeedBonus {
                    at: matched.origin,
                    points,
                    streak: credit.streak,
                });
            }
            if credit.ignites {
                events.push(Event::BlazingSpeed);
            }
        }
    }
}

impl Sim {
    /// In ticks, if there is a limit. Blazing speed may go on for a while at 0.
    pub fn time_left(&self) -> Option<u32> {
        self.rules.time_left()
    }

    /// How much is left of the time there was at the start, or when some was last added, from 0 to 1.
    pub fn time_part(&self) -> Option<f32> {
        let timed = self.rules.mode().timed()?;
        let part = timed.time_left() as f32 / timed.full_time().max(1) as f32;
        Some(part.min(1.0))
    }
}

impl Board {
    /// Whether gems are being matched or destroyed, or lightning holds up the board. Falling gems do
    /// not count.
    pub(in crate::sim) fn is_matching(&self) -> bool {
        self.hold > 0 || !self.waiting.is_empty() || self.gems().any(|(_, gem)| gem.is_doomed())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::{
        modes::blitz::BLITZ_TIME,
        tests::{blitz_board, swap, timed},
        *,
    };

    /// Play a game of blitz, making a move whenever there is one, and return all that happened.
    fn play_blitz(sim: &mut Sim) -> Vec<Event> {
        let mut events = Vec::new();
        while !events.contains(&Event::GameOver) {
            assert!(sim.tick < 200_000, "never over");
            if let Some(swap) = sim.suggest_move() {
                assert!(sim.swap(swap));
            }
            events.extend(sim.step());
        }
        events
    }

    #[test]
    fn blitz_lasts_a_minute_once_the_gems_have_dropped() {
        let mut sim = Sim::new(3, Variant::Blitz);
        let mut settled = None;
        let start = loop {
            assert_eq!(sim.time_left(), Some(BLITZ_TIME));
            // Not even with gems that have landed already.
            assert!(sim.stage() == Stage::Starting && !sim.accepts_moves());
            assert!(sim.available_moves().is_empty());
            assert!(!sim.swap(swap((7, 0), (7, 1))));
            let has_started = sim.step().contains(&Event::Started);
            if settled.is_none() && sim.is_settled() {
                settled = Some(sim.tick);
            }
            if has_started {
                break sim.tick;
            }
        };
        assert_eq!(start - settled.unwrap(), u64::from(GO_AFTER));
        assert!(sim.stage() != Stage::Starting && sim.accepts_moves());
        while !sim.step().contains(&Event::TimeUp) {}
        assert_eq!(sim.tick - start, 60 * 120);
        assert!(!sim.accepts_moves() && sim.available_moves().is_empty());
    }

    #[test]
    fn blitz_counts_what_the_last_moves_set_off() {
        let mut scored_late = false;
        for seed in 0..20 {
            let mut sim = Sim::new(seed, Variant::Blitz);
            let events = play_blitz(&mut sim);
            let time_up = events.iter().position(|e| *e == Event::TimeUp).unwrap();
            let points = |events: &[Event]| -> u32 {
                let finished = events.iter().filter_map(|e| match e {
                    Event::MoveFinished { points, .. } | Event::SpeedBonus { points, .. } => {
                        Some(*points)
                    }
                    _ => None,
                });
                finished.sum()
            };
            assert_eq!(points(&events), sim.score, "every move is finished");
            assert!(events.contains(&Event::BlazingSpeed), "was quick enough");
            assert!(!events[time_up..].contains(&Event::Shuffled));
            scored_late |= points(&events[time_up..]) > 0;
            // It is over only once.
            assert!((0..1_000).all(|_| sim.step().is_empty()));
        }
        assert!(scored_late);
    }

    #[test]
    fn blitz_stands_still_during_matches_except_for_the_time_during_blazing_speed() {
        let specials = [
            None,
            Some(SpecialKind::Lightning),
            Some(SpecialKind::Hypercube),
        ];
        for (special, is_ablaze) in specials
            .into_iter()
            .flat_map(|special| [(special, false), (special, true)])
        {
            let mut sim = blitz_board(is_ablaze);
            sim.gem_mut(Pos::new(6, 2)).unwrap().special = special;
            assert!(sim.swap(swap((7, 2), (6, 2))));
            let mut frozen = 0;
            while !(sim.is_settled() && sim.active.is_empty()) {
                let (time, meter) = (sim.time_left(), sim.ignition());
                sim.step();
                let is_busy = sim.hold > 0
                    || !sim.waiting.is_empty()
                    || sim.gems().any(|(_, gem)| gem.is_doomed());
                let what = format!("{special:?}, ablaze: {is_ablaze}, busy: {is_busy}");
                if sim.is_blazing() {
                    assert_ne!(sim.time_left(), time, "{what}");
                    assert_eq!(sim.ignition() == meter, is_busy, "{what}");
                } else if !is_ablaze {
                    assert_eq!(sim.time_left() == time, is_busy, "{what}");
                }
                frozen += u32::from(is_busy);
            }
            // With lightning, for all of it.
            assert!(frozen > if special.is_some() { 120 } else { 1 });
        }
    }

    #[test]
    fn blazing_speed_is_played_out_when_the_time_is_up() {
        for is_ablaze in [false, true] {
            let mut sim = blitz_board(is_ablaze);
            timed(&mut sim).set_time_left(120);
            let start = sim.tick;
            while !sim.step().contains(&Event::TimeUp) {
                assert!(sim.accepts_moves());
                if sim.tick - start == 240 {
                    assert_eq!(sim.time_left(), Some(0));
                    assert!(sim.swap(swap((7, 2), (6, 2))), "still playing");
                }
            }
            // A second, or eight of blazing speed, which stands still during the matches.
            let lasted = sim.tick - start;
            if is_ablaze {
                assert!(lasted > 8 * 120, "{lasted}");
            } else {
                assert_eq!(lasted, 120);
            }
            assert!(!sim.accepts_moves() && !sim.is_blazing());
        }
    }
}
