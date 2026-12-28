//! Blitz: as many points as possible in a minute. All else is in `timed.rs`.

use super::{
    ModeRules, Stage, SwapOutcome,
    timed::{TIMED_FACTOR, Timed},
};
use crate::sim::{Event, TICK_HZ, board::Board, saving::SavedRules};

/// How long a game lasts, in ticks.
pub(in crate::sim) const BLITZ_TIME: u32 = 60 * TICK_HZ as u32;

/// What a game of blitz keeps track of besides the board.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(in crate::sim) struct Blitz {
    pub(in crate::sim) timed: Timed,
}

impl Blitz {
    pub(in crate::sim) fn new() -> Self {
        Self {
            timed: Timed::new(BLITZ_TIME),
        }
    }
}

impl ModeRules for Blitz {
    fn stage(&self) -> Stage {
        self.timed.stage()
    }

    fn step(&mut self, board: &mut Board, events: &mut Vec<Event>) {
        self.timed.step(board, events);
    }

    fn saved(&self) -> SavedRules {
        SavedRules::Timed {
            time_left: self.timed.time_left(),
            speed: self.timed.speed.saved(),
            alchemy: None,
        }
    }

    fn is_sound(&self) -> bool {
        self.timed.is_sound(BLITZ_TIME)
    }

    fn points(&mut self, base: u32) -> u32 {
        base * TIMED_FACTOR
    }

    fn after_swaps(&mut self, board: &mut Board, swaps: &[SwapOutcome], events: &mut Vec<Event>) {
        self.timed.credit_swaps(1, board, swaps, events);
    }

    fn timed(&self) -> Option<&Timed> {
        Some(&self.timed)
    }

    #[cfg(test)]
    fn timed_mut(&mut self) -> Option<&mut Timed> {
        Some(&mut self.timed)
    }
}
