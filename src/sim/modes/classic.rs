//! The rules that only classic has: its levels, and that the game is over once there is no move left.
//!
//! The levels are after `old_assets/classic-level-threshold.md`. In the original, progress also grows
//! more slowly the more a move has scored already. How much is not known, so here it does not.

use crate::sim::{Event, Sim, TICK_HZ};

/// How long the board is shown after that before the game is over, in ticks.
const OUTRO: u32 = (2.0 * TICK_HZ) as u32;

/// The progress needed to finish the first level, and how much more each one after it takes.
const FIRST_LEVEL: u32 = 2_500;
const LEVEL_STEP: u32 = 750;

/// The progress needed to finish `level`, the first of which is 1.
pub(in crate::sim) fn progress_needed(level: u32) -> u32 {
    FIRST_LEVEL.saturating_add(LEVEL_STEP.saturating_mul(level.saturating_sub(1)))
}

/// What a game of classic keeps track of besides the board.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(in crate::sim) struct Classic {
    /// From 1. All points are multiplied by it.
    pub(in crate::sim) level: u32,
    /// The points scored on this level, before they are multiplied.
    pub(in crate::sim) progress: u32,
    /// Ticks since the board came to rest without a move.
    stuck: u32,
}

impl Classic {
    pub(in crate::sim) fn new(level: u32, progress: u32) -> Self {
        Self {
            level,
            progress,
            stuck: 0,
        }
    }

    pub(in crate::sim) fn is_stuck(&self) -> bool {
        self.stuck > 0
    }
}

impl Sim {
    /// `classic` is put back in `self.rules` afterwards, so change that and not the original.
    pub(in crate::sim) fn step_classic(&mut self, classic: &mut Classic, events: &mut Vec<Event>) {
        if classic.progress >= progress_needed(classic.level) {
            // What is left over does not count for the next level.
            classic.level += 1;
            classic.progress = 0;
        }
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
