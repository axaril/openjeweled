//! The game rules: a deterministic, fixed-timestep simulation with no engine types.
//!
//! The board is *live*. There is no global "resolving" phase: every gem is
//! independently idle, falling, swapping or clearing, and a swap only needs its own
//! two gems to be at rest.
//!
//! Everything that affects the outcome (including the RNG) lives in [`Sim`], so a clone
//! of it plus the swaps (and debug setups) that followed reproduces the same game. Replays rely on this.

mod board;
mod compliments;
mod event;
mod modes;
mod rng;
mod saving;
mod scoring;
mod setup;
mod specials;
mod stats;
#[cfg(test)]
mod tests;

pub use board::{
    gem::{Ending, Gem, GemState, SWELL},
    grid::*,
};
pub use compliments::COMPLIMENT_TIERS;
pub use event::*;
pub use modes::{
    Stage,
    alchemy::Metal,
    poker::{Card, HAND, Poker, Rank},
    speed::TOP_STREAK,
    stratamax::Bank,
    variant::Variant,
};
pub use saving::{OldSavedSim, SavedSim};
pub use setup::Setup;
pub use specials::{
    explosions::{STRIKE_CHARGE, STRIKE_STEP, strike_end, strike_reach},
    leaps::{CUBE_CHARGE, GEM_CHARGE},
};
pub use stats::Stats;

use board::{Board, generation::Batch};
use modes::variant::Rules;
pub use rng::Rng;
use std::ops::{Deref, DerefMut};

/// Rows and columns of the board.
pub const SIZE: usize = 8;
/// How many colours of gem there are. A colour is an index below this: red, orange,
/// yellow, green, blue, violet, white. Saved games hold these numbers.
pub const COLORS: usize = 7;
/// Stands in for a colour where a hypercube destroys them all, and as that of its own pieces.
pub const EVERY_COLOR: usize = COLORS;
pub const TICK_HZ: f64 = 120.0;

/// How long so many ticks take.
pub const fn seconds(ticks: u32) -> f32 {
    ticks as f32 / TICK_HZ as f32
}

/// A game: the board, the rules of this way to play, and with them everything that decides what happens next.
///
/// It can be used as the [`Board`] that it has. The two are apart so that the rules can change the board.
#[derive(Clone, PartialEq, Debug)]
pub struct Sim {
    board: Board,
    rules: Rules,
}

impl Deref for Sim {
    type Target = Board;

    fn deref(&self) -> &Board {
        &self.board
    }
}

impl DerefMut for Sim {
    fn deref_mut(&mut self) -> &mut Board {
        &mut self.board
    }
}

impl Sim {
    pub fn new(seed: u64, variant: Variant) -> Self {
        Self {
            board: Board::new(seed),
            rules: Rules::new(variant),
        }
    }

    /// Advance by one tick. The order of the phases is part of the rules.
    pub fn step(&mut self) -> Vec<Event> {
        let mut events = Vec::new();
        self.tick += 1;
        // The rules only change these later in the tick, once gems have moved.
        let (rate, gravity) = (self.animation_rate(), self.gravity_rate());
        let refill = Batch::Refill {
            leaves_a_move: self.rules.mode().always_leaves_a_move(),
        };
        self.advance_clears(rate);
        self.advance_swaps(rate, &mut events);
        if self.hold > 0 {
            // Only gems that are falling already go on, to the cells they own.
            self.hold -= 1;
            self.is_striking &= self.hold > 0;
        } else {
            self.apply_gravity();
            self.spawn_gems(refill);
        }
        self.move_falling_gems(gravity, &mut events);
        self.find_matches(&mut events);
        self.finish_moves(&mut events);
        self.rate_moves(&mut events);
        self.step_mode(&mut events);
        events
    }
}
