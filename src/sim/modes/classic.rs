//! The rules that only classic has: its levels, and that the game is over once there is no move left.
//!
//! A level is over once the board has come to rest after its progress is made. The simulation then waits
//! for [`Sim::next_level`], which `game` calls while the board is out of sight, as it shuffles the gems.
//!
//! The levels are after `old_assets/classic-level-threshold.md`. In the original, progress also grows
//! more slowly the more a move has scored already. How much is not known, so here it does not.

use super::variant::Rules;
use crate::sim::{Event, Sim, TICK_HZ};

/// How long the board is shown after that before the game is over, in ticks.
const OUTRO: u32 = (2.0 * TICK_HZ) as u32;
/// The same for the end of a level. A replay of the last move ends sooner, see `LEAD_OUT` in
/// `game/replay.rs`.
const LEVEL_OUTRO: u32 = (0.75 * TICK_HZ) as u32;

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
    /// Ticks since the board came to rest with the level done.
    done: u32,
}

impl Classic {
    pub(in crate::sim) fn new(level: u32, progress: u32) -> Self {
        Self {
            level,
            progress,
            stuck: 0,
            done: 0,
        }
    }

    pub(in crate::sim) fn is_stuck(&self) -> bool {
        self.stuck > 0
    }

    /// Whether the progress for this level is made. Nothing more can be swapped on it.
    pub(in crate::sim) fn is_done(&self) -> bool {
        self.progress >= progress_needed(self.level)
    }
}

impl Sim {
    /// `classic` is put back in `self.rules` afterwards, so change that and not the original.
    pub(in crate::sim) fn step_classic(&mut self, classic: &mut Classic, events: &mut Vec<Event>) {
        if classic.is_done() {
            // It does not matter whether there is a move left, as the shuffle brings some.
            if self.is_idle() && classic.done < LEVEL_OUTRO {
                if classic.done == 0 {
                    events.push(Event::LevelDone);
                }
                classic.done += 1;
            }
        } else if classic.is_stuck() {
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

    /// Whether the progress for this level is made, though things may still be going on.
    pub fn is_level_done(&self) -> bool {
        matches!(&self.rules, Rules::Classic(classic) if classic.is_done())
    }

    /// How much of the progress for this level is made, from 0 to 1. Only classic has levels.
    pub fn level_progress(&self) -> Option<f32> {
        match &self.rules {
            Rules::Classic(classic) => {
                let needed = progress_needed(classic.level);
                Some((classic.progress as f32 / needed as f32).min(1.0))
            }
            Rules::Poker(_) | Rules::Timed { .. } => None,
        }
    }

    /// Whether the level is over, and has been shown for long enough.
    pub fn is_level_over(&self) -> bool {
        matches!(&self.rules, Rules::Classic(classic) if classic.done == LEVEL_OUTRO)
    }

    /// Shuffle the board and begin the next level. Does nothing, and returns false, unless this one is done
    /// and everything has come to rest.
    pub fn next_level(&mut self) -> bool {
        let Rules::Classic(classic) = self.rules else {
            return false;
        };
        if !classic.is_done() || !self.is_idle() {
            return false;
        }
        // What is left over does not count for the next level.
        self.rules = Rules::Classic(Classic::new(classic.level + 1, 0));
        self.shuffle();
        true
    }
}
