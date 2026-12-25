//! The rules that only alchemy blitz has: the tiles below the gems, which matches turn to lead and then
//! to gold, and what a board that is all gold earns. The clock, the speed bonus and the end of the
//! game are those of blitz, see `blitz.rs`.
//!
//! After `old_assets/transmutation-blitz.md`, but with less time.

use super::{
    Blasted, Event, Explosion, Match, Pos, SIZE, Sim, SpecialKind, TICK_HZ, blitz::Blitz,
    matching::lines, positions,
};

const MINUTE: u32 = 60 * TICK_HZ as u32;
/// How long a game lasts if no board is turned to gold, in ticks.
pub(super) const ALCHEMY_TIME: u32 = 3 * MINUTE;
/// There is never more time left than this, whatever a board earns.
const MOST_TIME: u32 = 5 * MINUTE;
const SECOND: u32 = TICK_HZ as u32;
/// How much time each of the first boards of gold earns, in ticks. Each one after them earns a second
/// less than the one before, but no less than the least.
const REWARDS: [u32; 4] = [135 * SECOND, 90 * SECOND, 45 * SECOND, 30 * SECOND];
const LEAST_REWARD: u32 = 10 * SECOND;

/// How much time a board earns when so many have been turned to gold before it.
fn reward(boards: u32) -> u32 {
    let last = REWARDS.len() - 1;
    match REWARDS.get(boards as usize) {
        Some(&reward) => reward,
        None => REWARDS[last]
            .saturating_sub((boards - last as u32).saturating_mul(SECOND))
            .max(LEAST_REWARD),
    }
}

/// What a tile is made of. Each flip turns it into the next.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default)]
pub enum Metal {
    #[default]
    Base,
    Lead,
    /// Stays as it is until the whole board is gold.
    Gold,
}

impl Metal {
    fn flipped(self) -> Self {
        match self {
            Self::Base => Self::Lead,
            Self::Lead | Self::Gold => Self::Gold,
        }
    }
}

/// What a game of alchemy blitz keeps track of besides the board.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Alchemy {
    pub(super) blitz: Blitz,
    pub(super) tiles: [[Metal; SIZE]; SIZE],
    /// How many boards have been turned to gold.
    boards: u32,
}

impl Alchemy {
    pub(super) fn new() -> Self {
        Self {
            blitz: Blitz::new(ALCHEMY_TIME),
            tiles: Default::default(),
            boards: 0,
        }
    }

    /// All points are multiplied by it.
    pub(super) fn multiplier(&self) -> u32 {
        self.boards + 1
    }

    /// Flip these tiles, once each. Returns those that were not gold yet.
    fn flip(&mut self, places: impl Iterator<Item = Pos>) -> Vec<Pos> {
        places
            .filter(|p| {
                let tile = &mut self.tiles[p.row][p.col];
                let before = *tile;
                *tile = before.flipped();
                *tile != before
            })
            .collect()
    }

    fn is_all_gold(&self) -> bool {
        self.tiles.iter().flatten().all(|tile| *tile == Metal::Gold)
    }
}

/// The tiles in every row and column that a match has a line in.
fn aligned_with(m: &Match) -> impl Iterator<Item = Pos> {
    let lines = lines(&m.cells);
    positions().filter(move |p| {
        lines.iter().any(|line| {
            let (first, second) = (line[0], line[1]);
            if first.row == second.row {
                p.row == first.row
            } else {
                p.col == first.col
            }
        })
    })
}

/// The tile behind something drawn at this height.
fn tile_at(y: f32, col: usize) -> Pos {
    Pos::new((y.round().max(0.0) as usize).min(SIZE - 1), col)
}

/// The tiles behind the gems that a flame gem destroys at once, and behind itself, unless it was
/// `matched`: then the match has seen to that. Lightning reports each gem as it breaks instead.
fn blasted_by(explosion: &Explosion, matched: &[Pos]) -> Vec<Pos> {
    if explosion.kind != SpecialKind::Flame {
        return Vec::new();
    }
    let behind = |gem: &Blasted| tile_at(gem.y, gem.col);
    let center = tile_at(explosion.y, explosion.col);
    let mut tiles: Vec<Pos> = explosion.gems.iter().map(behind).collect();
    if !matched.contains(&center) {
        tiles.push(center);
    }
    // Two falling gems may be level with the same tile.
    tiles.sort_by_key(|p| (p.row, p.col));
    tiles.dedup();
    tiles
}

impl Sim {
    /// `alchemy` is put back in `self.rules` afterwards, so change that and not the original.
    pub(super) fn step_alchemy(&mut self, alchemy: &mut Alchemy, events: &mut Vec<Event>) {
        let matched: Vec<Pos> = events
            .iter()
            .filter_map(|event| match event {
                Event::Matched(m) => Some(&m.cells),
                _ => None,
            })
            .flatten()
            .copied()
            .collect();
        let mut flips = Vec::new();
        for event in events.iter() {
            let (from, tiles) = match event {
                Event::Matched(m) => (m.origin, alchemy.flip(aligned_with(m))),
                Event::Exploded(e) => {
                    let tiles = blasted_by(e, &matched);
                    (tile_at(e.y, e.col), alchemy.flip(tiles.into_iter()))
                }
                Event::Struck(gem) => {
                    let tile = tile_at(gem.y, gem.col);
                    (tile, alchemy.flip(std::iter::once(tile)))
                }
                _ => continue,
            };
            if !tiles.is_empty() {
                let is_gold = |p: &Pos| alchemy.tiles[p.row][p.col] == Metal::Gold;
                flips.push(Event::Flipped {
                    from,
                    makes_gold: tiles.iter().any(is_gold),
                    tiles,
                });
            }
        }
        // Where the last tile was turned.
        let last = flips.last().and_then(|event| match event {
            Event::Flipped { from, .. } => Some(*from),
            _ => None,
        });
        events.append(&mut flips);
        if let Some(from) = last
            && alchemy.is_all_gold()
        {
            // Before the clock runs on, so that the last moment still counts. Once the time is up it
            // is, however well the final hurrah goes.
            let reward = if alchemy.blitz.is_time_up() {
                0
            } else {
                let room = MOST_TIME.saturating_sub(alchemy.blitz.time_left());
                reward(alchemy.boards).min(room)
            };
            alchemy.blitz.add_time(reward);
            alchemy.boards += 1;
            alchemy.tiles = Default::default();
            events.push(Event::BoardGilded {
                from,
                multiplier: alchemy.multiplier(),
                reward,
            });
        }
        self.step_blitz(&mut alchemy.blitz, events);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rewards_shrink_to_ten_seconds() {
        let seconds: Vec<u32> = (0..40).map(|boards| reward(boards) / SECOND).collect();
        assert_eq!(seconds[..7], [135, 90, 45, 30, 29, 28, 27]);
        assert_eq!(seconds[22..26], [11, 10, 10, 10]);
        assert_eq!(reward(u32::MAX), LEAST_REWARD);
    }
}
