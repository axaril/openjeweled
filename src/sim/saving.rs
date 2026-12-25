//! What is left of a game once everything on the board has come to rest, to go on from later.

use super::{
    COLORS, Rng, SIZE, Sim, SpecialKind, Variant,
    modes::{
        classic::{Classic, progress_needed},
        variant::Rules,
    },
    positions,
};
use serde::{Deserialize, Serialize};

/// Far longer than any cascade takes, in ticks.
const PATIENCE: u32 = 100_000;

/// A game of classic at rest.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct SavedSim {
    /// The colour of each gem, and what is special about it.
    gems: [[(usize, Option<SpecialKind>); SIZE]; SIZE],
    rng: Rng,
    pub score: u32,
    pub level: u32,
    /// Towards the next level.
    progress: u32,
}

impl SavedSim {
    /// Whether there can be such a game. One read from a file may hold anything.
    pub fn is_sound(&self) -> bool {
        self.gems.iter().flatten().all(|&(color, _)| color < COLORS)
            && self.level >= 1
            && self.progress < progress_needed(self.level)
    }
}

impl Sim {
    /// Whether nothing at all is going on, so that nothing will change until the next swap.
    pub(super) fn is_idle(&self) -> bool {
        self.is_settled() && self.active.is_empty() && self.hold == 0
    }

    /// The game as it will be once everything has come to rest, if the player does nothing more. What
    /// is under way is played out on a copy, so its points are not lost. None unless it is classic.
    pub fn save(&self) -> Option<SavedSim> {
        if self.variant() != Variant::Classic {
            return None;
        }
        let mut sim = self.clone();
        for _ in 0..PATIENCE {
            if sim.is_idle() {
                break;
            }
            sim.step();
        }
        // A level that is done is not kept, but the next one is.
        sim.next_level();
        let Rules::Classic(classic) = sim.rules else {
            return None;
        };
        if !sim.is_idle() {
            return None;
        }
        let mut gems = [[(0, None); SIZE]; SIZE];
        for (p, gem) in sim.gems() {
            gems[p.row][p.col] = (gem.color, gem.special);
        }
        Some(SavedSim {
            gems,
            rng: sim.rng,
            score: sim.score,
            level: classic.level,
            progress: classic.progress,
        })
    }

    /// Go on with a saved game. Its gems drop in from above, like those of a new one.
    pub fn restore(saved: &SavedSim) -> Self {
        let mut sim = Self::new(0, Variant::Classic);
        for p in positions() {
            if let Some(gem) = sim.gem_mut(p) {
                (gem.color, gem.special) = saved.gems[p.row][p.col];
            }
        }
        sim.rng = saved.rng.clone();
        sim.score = saved.score;
        sim.rules = Rules::Classic(Classic::new(saved.level, saved.progress));
        sim
    }
}
