//! The rules that only blitz and alchemy blitz have: the clock, and the end of the game. Those for being quick are in
//! `speed.rs`, and the final hurrah in `hurrah.rs`.

use super::speed::Speed;
use crate::sim::{Event, Sim, TICK_HZ};

/// How long a game of blitz lasts, in ticks.
pub const BLITZ_TIME: u32 = 60 * TICK_HZ as u32;
/// How long the board is at rest, after the opening drop or in a saved game, before the game starts, in ticks.
pub(in crate::sim) const GO_AFTER: u32 = (0.5 * TICK_HZ) as u32;
/// How long after the time is up the final hurrah begins, in ticks. Later if the board is not at rest.
const HURRAH_AFTER: u32 = (1.25 * TICK_HZ) as u32;
/// How long the board is shown at rest before the game is over, in ticks.
const OUTRO: u32 = (1.5 * TICK_HZ) as u32;

/// What a game against the clock keeps track of besides the board.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(in crate::sim) struct Blitz {
    /// Until then the clock stands still, and no moves can be made.
    has_started: bool,
    /// Ticks until the start, once the opening drop has come to rest.
    until_go: u32,
    left: u32,
    /// Ticks until the final hurrah may begin, once the time is up.
    until_hurrah: u32,
    /// Ticks since everything has come to rest for good after the time was up.
    rested: u32,
    pub(in crate::sim) speed: Speed,
}

impl Blitz {
    /// `time` is how long it lasts, in ticks.
    pub(in crate::sim) fn new(time: u32) -> Self {
        Self {
            has_started: false,
            until_go: GO_AFTER,
            left: time,
            until_hurrah: HURRAH_AFTER,
            rested: 0,
            speed: Speed::default(),
        }
    }

    /// Go on with a saved game. It has a start of its own, unless the time was up already: then only its
    /// ending is left.
    pub(in crate::sim) fn restore(time: u32, speed: Speed) -> Self {
        let blitz = Self {
            speed,
            ..Self::new(time)
        };
        Self {
            has_started: blitz.is_time_up(),
            ..blitz
        }
    }

    pub(in crate::sim) fn has_started(&self) -> bool {
        self.has_started
    }

    pub(in crate::sim) fn time_left(&self) -> u32 {
        self.left
    }

    pub(in crate::sim) fn add_time(&mut self, ticks: u32) {
        self.left += ticks;
    }

    /// Whether the time is up. Blazing speed that is left at 0 is played out first.
    pub(in crate::sim) fn is_time_up(&self) -> bool {
        self.left == 0 && !self.speed.is_blazing()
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
}

impl Sim {
    /// Whether gems are being matched or destroyed, or lightning holds up the board. Falling gems do
    /// not count.
    pub(in crate::sim) fn is_matching(&self) -> bool {
        self.hold > 0 || !self.waiting.is_empty() || self.gems().any(|(_, gem)| gem.is_doomed())
    }

    /// `blitz` is put back in `self.rules` afterwards, so change that and not the original.
    pub(in crate::sim) fn step_blitz(&mut self, blitz: &mut Blitz, events: &mut Vec<Event>) {
        if !blitz.has_started {
            if !self.is_settled() {
                return;
            }
            if blitz.until_go > 0 {
                blitz.until_go -= 1;
            } else {
                blitz.has_started = true;
                events.push(Event::Started);
            }
        } else if !blitz.is_time_up() {
            // Time and blazing speed stand still during matches, so that nothing is lost by watching.
            // But blazing speed is all explosions, so then the time runs on.
            let is_matching = self.is_matching();
            if !is_matching || blitz.speed.is_blazing() {
                blitz.left = blitz.left.saturating_sub(1);
            }
            if !is_matching {
                blitz.speed.burn();
            }
            // The streak and the charge have rules of their own.
            blitz.speed.advance(self.protection());
            if blitz.is_time_up() {
                blitz.speed = Speed::default();
                events.push(Event::TimeUp);
            }
        } else {
            self.step_ending(blitz, events);
        }
    }

    /// What happens after the time is up: the last moves play out, all special gems go off until
    /// there are none left, and then the game is over. All of it still counts.
    fn step_ending(&mut self, blitz: &mut Blitz, events: &mut Vec<Event>) {
        blitz.until_hurrah = blitz.until_hurrah.saturating_sub(1);
        if self.is_settled() && self.active.is_empty() && blitz.rested < OUTRO {
            if self.gems().all(|(_, gem)| gem.special.is_none()) {
                blitz.rested += 1;
                if blitz.rested == OUTRO {
                    events.push(Event::GameOver);
                }
            } else if blitz.until_hurrah == 0 {
                self.begin_hurrah();
            }
        }
        self.advance_hurrah();
    }
}
