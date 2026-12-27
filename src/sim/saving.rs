//! What is left of a game once everything on the board has come to rest, to go on from later.

use super::{
    COLORS, Metal, Poker, Rng, SIZE, Sim, SpecialKind, Stats, Variant,
    modes::{
        alchemy::{Alchemy, MOST_TIME},
        blitz::{BLITZ_TIME, Blitz},
        classic::{Classic, progress_needed},
        speed::Speed,
        variant::Rules,
    },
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

/// What only one way to play has.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
enum SavedRules {
    Classic {
        level: u32,
        /// Towards the next level.
        progress: u32,
    },
    Poker(Poker),
    Timed {
        /// In ticks.
        time_left: u32,
        speed: Speed,
        alchemy: Option<SavedAlchemy>,
    },
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
struct SavedAlchemy {
    tiles: [[Metal; SIZE]; SIZE],
    /// How many have been turned to gold.
    boards: u32,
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
    pub fn variant(&self) -> Variant {
        match self.rules {
            SavedRules::Classic { .. } => Variant::Classic,
            SavedRules::Poker(_) => Variant::Poker,
            SavedRules::Timed { alchemy: None, .. } => Variant::Blitz,
            SavedRules::Timed {
                alchemy: Some(_), ..
            } => Variant::Alchemy,
        }
    }

    /// Only classic has levels.
    pub fn level(&self) -> Option<u32> {
        match self.rules {
            SavedRules::Classic { level, .. } => Some(level),
            SavedRules::Poker(_) | SavedRules::Timed { .. } => None,
        }
    }

    /// How many hands of poker have been played.
    pub fn hands(&self) -> Option<u32> {
        match &self.rules {
            SavedRules::Poker(poker) => Some(poker.hands()),
            _ => None,
        }
    }

    /// In ticks, if there is a limit.
    pub fn time_left(&self) -> Option<u32> {
        match self.rules {
            SavedRules::Classic { .. } | SavedRules::Poker(_) => None,
            SavedRules::Timed { time_left, .. } => Some(time_left),
        }
    }

    /// Whether there can be such a game. One read from a file may hold anything.
    pub fn is_sound(&self) -> bool {
        self.gems.iter().flatten().all(|&(color, _)| color < COLORS)
            && match &self.rules {
                SavedRules::Classic { level, progress } => {
                    *level >= 1 && *progress < progress_needed(*level)
                }
                SavedRules::Poker(poker) => poker.is_sound(),
                SavedRules::Timed {
                    time_left,
                    speed,
                    alchemy,
                } => {
                    let most = match alchemy {
                        None => BLITZ_TIME,
                        Some(_) => MOST_TIME,
                    };
                    *time_left <= most
                        && speed.is_sound()
                        && alchemy.as_ref().is_none_or(SavedAlchemy::is_sound)
                }
            }
    }
}

impl SavedAlchemy {
    /// A board that is all gold would have been replaced by the next.
    fn is_sound(&self) -> bool {
        self.boards < u32::MAX && self.tiles.iter().flatten().any(|tile| *tile != Metal::Gold)
    }
}

impl SavedRules {
    fn of(rules: &Rules) -> Self {
        match rules {
            Rules::Classic(classic) => Self::Classic {
                level: classic.level,
                progress: classic.progress,
            },
            Rules::Poker(poker) => Self::Poker(poker.saved()),
            Rules::Timed { blitz, alchemy } => Self::Timed {
                time_left: blitz.time_left(),
                speed: blitz.speed.saved(),
                alchemy: alchemy.map(|alchemy| SavedAlchemy {
                    tiles: alchemy.tiles,
                    boards: alchemy.boards,
                }),
            },
        }
    }

    fn restore(&self) -> Rules {
        match self {
            Self::Classic { level, progress } => Rules::Classic(Classic::new(*level, *progress)),
            Self::Poker(poker) => Rules::Poker(*poker),
            Self::Timed {
                time_left,
                speed,
                alchemy,
            } => Rules::Timed {
                blitz: Blitz::restore(*time_left, *speed),
                alchemy: alchemy
                    .as_ref()
                    .map(|saved| Alchemy::restore(saved.tiles, saved.boards)),
            },
        }
    }
}

impl Sim {
    /// Whether nothing at all is going on, so that nothing will change until the next swap.
    pub(super) fn is_idle(&self) -> bool {
        self.is_settled() && self.active.is_empty() && self.hold == 0
    }

    /// The game as it will be once everything has come to rest, if the player does nothing more. What
    /// is under way is played out on a copy, so its points are not lost, and a clock
    /// that runs meanwhile goes down. None if it does not come to rest.
    pub fn save(&self) -> Option<SavedSim> {
        let mut sim = self.clone();
        for _ in 0..PATIENCE {
            if sim.is_idle() && !sim.is_settling_hand() {
                break;
            }
            sim.step();
        }
        // A level that is done is not kept, but the next one is.
        sim.next_level();
        if !sim.is_idle() || sim.is_settling_hand() {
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
            rules: SavedRules::of(&sim.rules),
            stats: sim.stats,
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
        sim.rules = saved.rules.restore();
        sim.stats = saved.stats;
        sim
    }
}
