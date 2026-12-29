//! What is left of a game once everything on the board has come to rest, to go on from later.

use super::{
    COLORS, Poker, Rng, SIZE, Sim, SpecialKind, Stage, Stats, Variant,
    board::Board,
    modes::{alchemy::SavedAlchemy, combo::Combo, speed::Speed, variant::Rules},
    positions,
};
use serde::{Deserialize, Serialize};

/// Far longer than any cascade takes, in ticks.
const PATIENCE: u32 = 100_000;

/// The colour of each gem, and what is special about it.
type Gems = [[(usize, Option<SpecialKind>); SIZE]; SIZE];

/// A game at rest.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct SavedSim {
    gems: Gems,
    rng: Rng,
    pub score: u32,
    rules: SavedRules,
    /// Games from before these were counted start at 0.
    #[serde(default)]
    stats: Stats,
}

/// What only one way to play has, as it is stored. This is the format of the files that players have, so it need not
/// look like [`Rules`]: blitz and alchemy blitz share an entry. Each way to play fills in its own, see
/// `ModeRules::saved`, and [`Rules::restore`] reads them.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub(super) enum SavedRules {
    Classic {
        level: u32,
        /// Towards the next level.
        progress: u32,
    },
    Stratamax {
        level: u32,
        progress: u32,
        /// Not above zero if only the ending is left.
        bank: i32,
        /// The most there was in the bank on this level.
        #[serde(default)]
        peak: i32,
    },
    Poker(Poker),
    Timed {
        /// In ticks.
        time_left: u32,
        speed: Speed,
        alchemy: Option<SavedAlchemy>,
        /// Only in blitz, and not in games from before it had a multiplier.
        #[serde(default)]
        combo: Option<Combo>,
    },
}

/// A game of classic as it was saved when no other way to play was.
#[derive(Deserialize)]
pub struct OldSavedSim {
    gems: Gems,
    rng: Rng,
    score: u32,
    level: u32,
    progress: u32,
}

impl From<OldSavedSim> for SavedSim {
    fn from(old: OldSavedSim) -> Self {
        Self {
            gems: old.gems,
            rng: old.rng,
            score: old.score,
            rules: SavedRules::Classic {
                level: old.level,
                progress: old.progress,
            },
            stats: Stats::default(),
        }
    }
}

impl SavedSim {
    /// The rules to go on with.
    pub(super) fn rules(&self) -> Rules {
        Rules::restore(&self.rules)
    }

    pub fn variant(&self) -> Variant {
        self.rules().variant()
    }

    /// In ticks, if there is a limit.
    pub fn time_left(&self) -> Option<u32> {
        self.rules().time_left()
    }

    /// Whether there can be such a game. One read from a file may hold anything.
    pub fn is_sound(&self) -> bool {
        self.gems.iter().flatten().all(|&(color, _)| color < COLORS)
            && self.rules().mode().is_sound()
    }
}

impl Sim {
    /// Whether it can be saved as it is.
    fn is_resting(&self) -> bool {
        self.is_idle() && self.stage() != Stage::Interlude
    }

    /// The game as it will be once everything has come to rest, if the player does nothing more. What
    /// is under way is played out on a copy, so its points are not lost, and a clock
    /// that runs meanwhile goes down. None if it does not come to rest.
    pub fn save(&self) -> Option<SavedSim> {
        let mut sim = self.clone();
        for _ in 0..PATIENCE {
            if sim.is_resting() {
                break;
            }
            // A level that is done is not kept, but the next one is.
            if !sim.next_level() {
                sim.step();
            }
        }
        if !sim.is_resting() {
            return None;
        }
        let mut gems = [[(0, None); SIZE]; SIZE];
        for (p, gem) in sim.gems() {
            gems[p.row][p.col] = (gem.color, gem.special);
        }
        let Sim { board, rules } = sim;
        Some(SavedSim {
            gems,
            rng: board.rng,
            score: board.score,
            rules: rules.mode().saved(),
            stats: board.stats,
        })
    }

    /// Go on with a saved game. Its gems are in their places already.
    pub fn restore(saved: &SavedSim) -> Self {
        let mut sim = Self::new(0, saved.variant());
        for p in positions() {
            if let Some(gem) = sim.gem_mut(p) {
                (gem.color, gem.special) = saved.gems[p.row][p.col];
                gem.y = p.row as f32;
            }
        }
        sim.rng = saved.rng.clone();
        sim.score = saved.score;
        sim.rules = saved.rules();
        sim.stats = saved.stats;
        sim
    }
}

impl Board {
    /// Whether nothing at all is going on, so that nothing will change until the next swap.
    pub(super) fn is_idle(&self) -> bool {
        self.is_settled() && self.active.is_empty() && self.hold == 0
    }
}
