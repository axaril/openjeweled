//! What a game has seen so far, for the result once it is over. The level and the multiplier of
//! alchemy blitz are not here, as they never fall: the last is the best.

use super::{MoveId, Sim, SpecialKind, board::Board};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug, Serialize, Deserialize)]
pub struct Stats {
    /// Special gems that went off.
    flames: u32,
    lightnings: u32,
    hypercubes: u32,
    supernovas: u32,
    /// The most points of a single move of the player, cascades included. Like those of
    /// [`Event::MoveFinished`](super::Event::MoveFinished), they leave out the speed bonus.
    pub best_move: u32,
}

impl Stats {
    /// How many special gems of this kind went off.
    pub fn detonated(&self, kind: SpecialKind) -> u32 {
        match kind {
            SpecialKind::Flame => self.flames,
            SpecialKind::Lightning => self.lightnings,
            SpecialKind::Hypercube => self.hypercubes,
            SpecialKind::Supernova => self.supernovas,
        }
    }

    pub(super) fn add_detonations(&mut self, kind: SpecialKind, count: u32) {
        let total = match kind {
            SpecialKind::Flame => &mut self.flames,
            SpecialKind::Lightning => &mut self.lightnings,
            SpecialKind::Hypercube => &mut self.hypercubes,
            SpecialKind::Supernova => &mut self.supernovas,
        };
        *total = total.saturating_add(count);
    }

    /// Note that a move has so many points by now.
    pub(super) fn rate_move(&mut self, id: MoveId, points: u32) {
        // The final hurrah is not a move of the player.
        if id != Sim::HURRAH_ID {
            self.best_move = self.best_move.max(points);
        }
    }
}

impl Board {
    pub fn stats(&self) -> &Stats {
        &self.stats
    }
}
