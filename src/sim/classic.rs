//! The levels, and the rules that only classic has: that the game is over once there is no move left.
//!
//! The levels are after `old_assets/classic-level-threshold.md`. In the original, progress also grows
//! more slowly the more a move has scored already. How much is not known, so here it does not.

use super::{Event, Sim, TICK_HZ};

/// How long the board is shown after that before the game is over, in ticks.
const OUTRO: u32 = (2.0 * TICK_HZ) as u32;

/// The progress needed to finish the first level, and how much more each one after it takes.
const FIRST_LEVEL: u32 = 2_500;
const LEVEL_STEP: u32 = 750;

/// The progress needed to finish `level`, the first of which is 1.
pub(super) fn progress_needed(level: u32) -> u32 {
    FIRST_LEVEL.saturating_add(LEVEL_STEP.saturating_mul(level.saturating_sub(1)))
}

/// How far a game with levels has come. Twist has them too.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Levels {
    /// From 1. All points are multiplied by it.
    pub(super) level: u32,
    /// The points scored on this level, before they are multiplied.
    pub(super) progress: u32,
}

impl Levels {
    /// Go on to the next level once this one is finished.
    pub(super) fn advance(&mut self) {
        if self.progress >= progress_needed(self.level) {
            // What is left over does not count for the next level.
            self.level += 1;
            self.progress = 0;
        }
    }
}

/// What a game of classic keeps track of besides the board.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Classic {
    pub(super) levels: Levels,
    /// Ticks since the board came to rest without a move.
    stuck: u32,
}

impl Classic {
    pub(super) fn new(levels: Levels) -> Self {
        Self { levels, stuck: 0 }
    }

    pub(super) fn is_stuck(&self) -> bool {
        self.stuck > 0
    }
}

impl Sim {
    /// `classic` is put back in `self.rules` afterwards, so change that and not the original.
    pub(super) fn step_classic(&mut self, classic: &mut Classic, events: &mut Vec<Event>) {
        classic.levels.advance();
        if classic.is_stuck() {
            if classic.stuck < OUTRO {
                classic.stuck += 1;
                if classic.stuck == OUTRO {
                    events.push(Event::GameOver);
                }
            }
        } else if self.is_idle() && self.lacks_moves() {
            classic.stuck = 1;
            events.push(Event::NoMoves);
        }
    }
}
