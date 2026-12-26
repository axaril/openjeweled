//! The rules that only alchemy blitz has: the tiles below the gems, which matches turn to lead and then
//! to gold, and what a board that is all gold earns. The clock, the speed bonus and the end of the
//! game are those of blitz, see `blitz.rs`.
//!
//! After `old_assets/transmutation-blitz.md`, but with less time.

use super::blitz::Blitz;
use crate::sim::{
    Blasted, Event, Explosion, Match, Pos, SIZE, SpecialKind, TICK_HZ, board::matching::lines,
    positions,
};
use serde::{Deserialize, Serialize};

const SECOND: u32 = TICK_HZ as u32;
const MINUTE: u32 = 60 * SECOND;
/// How long a game lasts if no board is turned to gold, in ticks.
pub(in crate::sim) const ALCHEMY_TIME: u32 = 150 * SECOND;
/// There is never more time left than this, whatever a board earns.
pub(in crate::sim) const MOST_TIME: u32 = 5 * MINUTE;
/// How much time each of the first boards of gold earns, in ticks. Each one after them earns less
/// than the one before by `REWARD_STEP`, but no less than the least.
const REWARDS: [u32; 3] = [105 * SECOND, 60 * SECOND, 30 * SECOND];
const REWARD_STEP: u32 = 5 * SECOND;
const LEAST_REWARD: u32 = 15 * SECOND;

/// How much time a board earns when so many have been turned to gold before it.
fn reward(boards: u32) -> u32 {
    let last = REWARDS.len() - 1;
    match REWARDS.get(boards as usize) {
        Some(&reward) => reward,
        None => REWARDS[last]
            .saturating_sub((boards - last as u32).saturating_mul(REWARD_STEP))
            .max(LEAST_REWARD),
    }
}

/// What a tile is made of. Each flip turns it into the next.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default, Serialize, Deserialize)]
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
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub(in crate::sim) struct Alchemy {
    pub(in crate::sim) tiles: [[Metal; SIZE]; SIZE],
    /// How many boards have been turned to gold.
    pub(in crate::sim) boards: u32,
    /// Where the last tile was turned, if all are gold but the board is not complete yet.
    finished_from: Option<Pos>,
}

impl Alchemy {
    /// Go on with a saved game.
    pub(in crate::sim) fn restore(tiles: [[Metal; SIZE]; SIZE], boards: u32) -> Self {
        Self {
            tiles,
            boards,
            finished_from: None,
        }
    }

    /// All points are multiplied by it.
    pub(in crate::sim) fn multiplier(&self) -> u32 {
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

    /// Flip the tiles for all that has happened on this tick, and reward the board once it is all gold.
    /// While `is_matching`, which is when the clock stands still, it is not complete yet, so that
    /// special gems finish going off over the board they have turned. Adds what it does to `events`.
    pub(in crate::sim) fn apply_events(
        &mut self,
        blitz: &mut Blitz,
        is_matching: bool,
        events: &mut Vec<Event>,
    ) {
        // A flame can go off before its match appears in the event list.
        let mut matched = [[false; SIZE]; SIZE];
        for event in events.iter() {
            if let Event::Matched(m) = event {
                for p in &m.cells {
                    matched[p.row][p.col] = true;
                }
            }
        }

        // Append flips after the original events, without processing our own output.
        let original = events.len();
        let mut last = None;
        for i in 0..original {
            let (from, tiles) = match &events[i] {
                Event::Matched(m) => (m.origin, self.flip(aligned_with(m))),
                Event::Exploded(e) => {
                    let tiles = blasted_by(e, &matched);
                    (tile_at(e.y, e.col), self.flip(tiles.into_iter()))
                }
                Event::Struck(gem) => {
                    let tile = tile_at(gem.y, gem.col);
                    (tile, self.flip(std::iter::once(tile)))
                }
                _ => continue,
            };
            if !tiles.is_empty() {
                let is_gold = |p: &Pos| self.tiles[p.row][p.col] == Metal::Gold;
                last = Some(from);
                events.push(Event::Flipped {
                    from,
                    makes_gold: tiles.iter().any(is_gold),
                    tiles,
                });
            }
        }
        if last.is_some() && self.is_all_gold() {
            self.finished_from = last;
        }
        if !is_matching && let Some(from) = self.finished_from.take() {
            events.push(self.gild(blitz, from));
        }
    }

    /// Reward a board that is all gold, and start over with the next. `from` is where its last tile
    /// was turned.
    fn gild(&mut self, blitz: &mut Blitz, from: Pos) -> Event {
        // Once the time is up it is, however well the final hurrah goes.
        let reward = if blitz.is_time_up() {
            0
        } else {
            let room = MOST_TIME.saturating_sub(blitz.time_left());
            reward(self.boards).min(room)
        };
        blitz.add_time(reward);
        self.boards += 1;
        self.tiles = Default::default();
        Event::BoardGilded {
            from,
            multiplier: self.multiplier(),
            reward,
        }
    }
}

/// The tiles in every row and column that a match has a line in.
fn aligned_with(m: &Match) -> impl Iterator<Item = Pos> {
    let mut rows = [false; SIZE];
    let mut cols = [false; SIZE];
    for line in lines(&m.cells) {
        if line.horizontal {
            rows[line.start.row] = true;
        } else {
            cols[line.start.col] = true;
        }
    }
    positions().filter(move |p| rows[p.row] || cols[p.col])
}

/// The tile behind something drawn at this height.
fn tile_at(y: f32, col: usize) -> Pos {
    Pos::new((y.round().max(0.0) as usize).min(SIZE - 1), col)
}

/// The tiles behind the gems that a flame gem destroys at once, and behind itself, unless it was
/// `matched`: then the match has seen to that. Lightning reports each gem as it breaks instead.
fn blasted_by(explosion: &Explosion, matched: &[[bool; SIZE]; SIZE]) -> Vec<Pos> {
    if explosion.kind != SpecialKind::Flame {
        return Vec::new();
    }
    let behind = |gem: &Blasted| tile_at(gem.y, gem.col);
    let center = tile_at(explosion.y, explosion.col);
    let mut tiles: Vec<Pos> = explosion.gems.iter().map(behind).collect();
    if !matched[center.row][center.col] {
        tiles.push(center);
    }
    // Two falling gems may be level with the same tile.
    tiles.sort_by_key(|p| (p.row, p.col));
    tiles.dedup();
    tiles
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rewards_shrink_to_fifteen_seconds() {
        let seconds: Vec<u32> = (0..40).map(|boards| reward(boards) / SECOND).collect();
        assert_eq!(seconds[..8], [105, 60, 30, 25, 20, 15, 15, 15]);
        assert_eq!(reward(u32::MAX), LEAST_REWARD);
    }
}
