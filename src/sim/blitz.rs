//! The rules that only blitz has: the clock, and the end of the game.

use super::{Event, Sim, TICK_HZ};

/// How long a game lasts, in ticks.
pub const BLITZ_TIME: u32 = 60 * TICK_HZ as u32;
/// How long the board is shown at rest before the game is over, in ticks.
const OUTRO: u32 = (1.5 * TICK_HZ) as u32;

/// What a game of blitz keeps track of besides the board.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Blitz {
    /// The clock waits for the opening drop, or for the first move if that is sooner.
    has_started: bool,
    left: u32,
    /// Ticks since everything has come to rest after the time was up.
    rested: u32,
}

impl Blitz {
    pub(super) fn new() -> Self {
        Self {
            has_started: false,
            left: BLITZ_TIME,
            rested: 0,
        }
    }

    pub(super) fn time_left(&self) -> u32 {
        self.left
    }
}

impl Sim {
    /// `blitz` is put back in `self.rules` afterwards, so change that and not the original.
    pub(super) fn step_blitz(&mut self, blitz: &mut Blitz, events: &mut Vec<Event>) {
        if !blitz.has_started {
            blitz.has_started = self.next_move > 0 || self.is_settled();
        } else if blitz.left > 0 {
            blitz.left -= 1;
            if blitz.left == 0 {
                events.push(Event::TimeUp);
            }
        } else if self.is_settled() && self.active.is_empty() && blitz.rested < OUTRO {
            // Until then, what the last moves have set off still counts.
            blitz.rested += 1;
            if blitz.rested == OUTRO {
                events.push(Event::GameOver);
            }
        }
    }
}
