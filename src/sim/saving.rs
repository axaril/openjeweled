//! What is left of a game once everything on the board has come to rest, to go on from later.

use super::{
    COLORS, Rng, SIZE, Sim, SpecialKind, Variant,
    classic::{Levels, progress_needed},
    positions,
};
use serde::{Deserialize, Serialize};

/// Far longer than any cascade takes, in ticks.
const PATIENCE: u32 = 100_000;

/// A game of classic or twist at rest.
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
    /// is under way is played out on a copy, so its points are not lost. None unless it is
    /// one with levels.
    pub fn save(&self) -> Option<SavedSim> {
        self.level()?;
        let mut sim = self.clone();
        for _ in 0..PATIENCE {
            if sim.is_idle() {
                break;
            }
            sim.step();
        }
        let levels = sim.rules.levels()?;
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
            level: levels.level,
            progress: levels.progress,
        })
    }

    /// Go on with a saved game of this kind. Its gems drop in from above, like those of a new one.
    pub fn restore(saved: &SavedSim, variant: Variant) -> Self {
        let mut sim = Self::new(0, variant);
        for p in positions() {
            if let Some(gem) = sim.gem_mut(p) {
                (gem.color, gem.special) = saved.gems[p.row][p.col];
            }
        }
        sim.rng = saved.rng.clone();
        sim.score = saved.score;
        if let Some(levels) = sim.rules.levels_mut() {
            *levels = Levels {
                level: saved.level,
                progress: saved.progress,
            };
        }
        sim
    }
}
