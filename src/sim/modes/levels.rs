//! The levels that classic and stratamax have: how much progress each takes, and when it is over.
//!
//! A level is over once the board has come to rest after its progress is made. The simulation then waits
//! for [`Sim::next_level`], which `game` calls while the board is out of sight.
//!
//! The levels are after `old_assets/classic-level-threshold.md`. In the original, progress also grows
//! more slowly the more a move has scored already. How much is not known, so here it does not.

use super::Stage;
use crate::sim::{Event, SavedSim, Sim, TICK_HZ};

/// How long the board is shown at the end of a level, in ticks. A replay of the last move ends sooner, see
/// `LEAD_OUT` in `game/replay.rs`.
const LEVEL_OUTRO: u32 = (0.75 * TICK_HZ) as u32;

/// The progress needed to finish the first level, and how much more each one after it takes.
const FIRST_LEVEL: u32 = 2_500;
const LEVEL_STEP: u32 = 750;

/// The progress needed to finish `level`, the first of which is 1.
fn progress_needed(level: u32) -> u32 {
    FIRST_LEVEL.saturating_add(LEVEL_STEP.saturating_mul(level.saturating_sub(1)))
}

/// The level of a game, and how far it is.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(in crate::sim) struct Levels {
    /// From 1. All points are multiplied by it.
    pub(in crate::sim) level: u32,
    /// The points scored on this level, before they are multiplied.
    pub(in crate::sim) progress: u32,
    /// Ticks since the board came to rest with the level done.
    done: u32,
}

impl Levels {
    pub(in crate::sim) fn new(level: u32, progress: u32) -> Self {
        Self {
            level,
            progress,
            done: 0,
        }
    }

    /// Whether the progress for this level is made. Nothing more can be swapped on it.
    pub(super) fn is_done(&self) -> bool {
        self.progress >= progress_needed(self.level)
    }

    /// Take the base points of a match or an explosion as progress. Returns what they score.
    pub(super) fn points(&mut self, base: u32) -> u32 {
        self.progress += base;
        base * self.level
    }

    /// Show the end of the level for another tick. For when it is done and the board is at rest.
    pub(super) fn wind_up(&mut self, events: &mut Vec<Event>) {
        if self.done < LEVEL_OUTRO {
            if self.done == 0 {
                events.push(Event::LevelDone);
            }
            self.done += 1;
        }
    }

    /// Whether there can be such a level.
    pub(super) fn is_sound(&self) -> bool {
        self.level >= 1
    }
}

impl SavedSim {
    /// Only classic and stratamax have levels.
    pub fn level(&self) -> Option<u32> {
        Some(self.rules().mode().levels()?.level)
    }
}

impl Sim {
    /// Only classic and stratamax have levels. The first is 1.
    pub fn level(&self) -> Option<u32> {
        Some(self.rules.mode().levels()?.level)
    }

    /// How much of the progress for this level is made, from 0 to 1, if there are levels.
    pub fn level_progress(&self) -> Option<f32> {
        let levels = self.rules.mode().levels()?;
        let needed = progress_needed(levels.level);
        Some((levels.progress as f32 / needed as f32).min(1.0))
    }

    /// Whether the level is over, and has been shown for long enough.
    pub fn is_level_over(&self) -> bool {
        let levels = self.rules.mode().levels();
        levels.is_some_and(|levels| levels.done == LEVEL_OUTRO)
    }

    /// Begin the next level, on a board that is shuffled if the rules want that. Does nothing, and returns
    /// false, unless this one is done, everything has come to rest, and the game goes on.
    pub fn next_level(&mut self) -> bool {
        if !self.is_idle() || self.stage() != Stage::Interlude {
            return false;
        }
        let mode = self.rules.mode_mut();
        let Some(levels) = mode.levels_mut().filter(|levels| levels.is_done()) else {
            return false;
        };
        // What is left over does not count for the next level.
        *levels = Levels::new(levels.level + 1, 0);
        mode.begin_level();
        if mode.shuffles_between_levels() {
            self.shuffle();
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels() {
        for (level, needed) in [
            (1, 2_500),
            (2, 3_250),
            (4, 4_750),
            (20, 16_750),
            (100, 76_750),
        ] {
            assert_eq!(progress_needed(level), needed);
        }
    }
}
