//! The rules that only alchemy blitz has: the tiles below the gems, which matches turn to lead and then
//! to gold, and what a board that is all gold earns. The clock, the speed bonus and the end of the
//! game are in `timed.rs`.
//!
//! After `old_assets/transmutation-blitz.md`, but with less time.

use super::{
    ModeRules, Stage, SwapOutcome,
    timed::{TIMED_FACTOR, Timed},
    variant::Rules,
};
use crate::sim::{
    Blasted, Event, Explosion, Match, Pos, SIZE, Sim, SpecialKind, TICK_HZ,
    board::{Board, matching::lines},
    positions,
    saving::SavedRules,
};
use serde::{Deserialize, Serialize};

const SECOND: u32 = TICK_HZ as u32;
const MINUTE: u32 = 60 * SECOND;
/// How long a game lasts if no board is turned to gold, in ticks.
const ALCHEMY_TIME: u32 = 150 * SECOND;
/// There is never more time left than this, whatever a board earns.
const MOST_TIME: u32 = 5 * MINUTE;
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
#[derive(Clone, Copy, PartialEq, Debug)]
pub(in crate::sim) struct Alchemy {
    pub(in crate::sim) timed: Timed,
    pub(in crate::sim) tiles: [[Metal; SIZE]; SIZE],
    /// How many boards have been turned to gold.
    pub(in crate::sim) boards: u32,
    /// Where the last tile was turned, if all are gold but the board is not complete yet.
    finished_from: Option<Pos>,
}

/// What is saved of it, besides what all games against the clock have.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub(in crate::sim) struct SavedAlchemy {
    tiles: [[Metal; SIZE]; SIZE],
    /// How many have been turned to gold.
    boards: u32,
    /// How much time the clock is full at, in ticks. Games from before this was saved have it full at what is left.
    #[serde(default)]
    pub(in crate::sim) full_time: u32,
}

impl Alchemy {
    pub(in crate::sim) fn new() -> Self {
        Self {
            timed: Timed::new(ALCHEMY_TIME),
            tiles: Default::default(),
            boards: 0,
            finished_from: None,
        }
    }

    /// Go on with a saved game.
    pub(in crate::sim) fn restore(timed: Timed, saved: &SavedAlchemy) -> Self {
        Self {
            timed,
            tiles: saved.tiles,
            boards: saved.boards,
            finished_from: None,
        }
    }

    /// All points are multiplied by it.
    fn multiplier(&self) -> u32 {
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
    fn apply_events(&mut self, is_matching: bool, events: &mut Vec<Event>) {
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
            let reward = self.gild();
            events.push(Event::MultiplierRaised {
                multiplier: self.multiplier(),
            });
            events.push(Event::BoardGilded { from, reward });
        }
    }

    /// Reward a board that is all gold, and start over with the next. Returns how much time it has
    /// added.
    fn gild(&mut self) -> u32 {
        // Once the time is up it is, however well the final hurrah goes.
        let reward = if self.timed.is_time_up() {
            0
        } else {
            let room = MOST_TIME.saturating_sub(self.timed.time_left());
            reward(self.boards).min(room)
        };
        self.timed.add_time(reward);
        self.boards += 1;
        self.tiles = Default::default();
        reward
    }
}

impl ModeRules for Alchemy {
    fn stage(&self) -> Stage {
        self.timed.stage()
    }

    fn step(&mut self, board: &mut Board, events: &mut Vec<Event>) {
        // A board that was held up earns its time before the clock goes on.
        self.apply_events(board.is_matching(), events);
        self.timed.step(board, events);
    }

    fn saved(&self) -> SavedRules {
        SavedRules::Timed {
            time_left: self.timed.time_left(),
            speed: self.timed.speed.saved(),
            alchemy: Some(SavedAlchemy {
                tiles: self.tiles,
                boards: self.boards,
                full_time: self.timed.full_time(),
            }),
            combo: None,
        }
    }

    /// A board that is all gold would have been replaced by the next.
    fn is_sound(&self) -> bool {
        self.timed.is_sound(MOST_TIME) && self.boards < u32::MAX && !self.is_all_gold()
    }

    fn points(&mut self, base: u32) -> u32 {
        base * TIMED_FACTOR * self.multiplier()
    }

    fn after_swaps(&mut self, board: &mut Board, swaps: &[SwapOutcome], events: &mut Vec<Event>) {
        let factor = self.multiplier();
        self.timed.credit_swaps(factor, board, swaps, events);
    }

    fn multiplier(&self) -> Option<u32> {
        Some(self.multiplier())
    }

    fn timed(&self) -> Option<&Timed> {
        Some(&self.timed)
    }

    #[cfg(test)]
    fn timed_mut(&mut self) -> Option<&mut Timed> {
        Some(&mut self.timed)
    }
}

impl Sim {
    fn alchemy(&self) -> Option<&Alchemy> {
        match &self.rules {
            Rules::Alchemy(alchemy) => Some(alchemy),
            _ => None,
        }
    }

    /// What the tile at `p` is made of. Only alchemy blitz has tiles.
    pub fn metal(&self, p: Pos) -> Option<Metal> {
        Some(self.alchemy()?.tiles[p.row][p.col])
    }

    /// How many tiles have become this metal, or a better one since. Only in alchemy blitz.
    pub fn tiles_turned(&self, metal: Metal) -> Option<usize> {
        let tiles = self.alchemy()?.tiles.iter().flatten();
        Some(tiles.filter(|tile| **tile >= metal).count())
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
    use crate::sim::{
        tests::{PLAIN, board, make_flame, make_special, matches, start, swap, timed},
        *,
    };

    #[test]
    fn rewards_shrink_to_fifteen_seconds() {
        let seconds: Vec<u32> = (0..40).map(|boards| reward(boards) / SECOND).collect();
        assert_eq!(seconds[..8], [105, 60, 30, 25, 20, 15, 15, 15]);
        assert_eq!(reward(u32::MAX), LEAST_REWARD);
    }

    /// A game of alchemy blitz with this board, whose clock has started.
    fn alchemy_board() -> Sim {
        let mut sim = board(PLAIN);
        start(&mut sim, Variant::Alchemy);
        sim
    }

    fn alchemy(sim: &mut Sim) -> &mut Alchemy {
        match &mut sim.rules {
            Rules::Alchemy(alchemy) => alchemy,
            _ => panic!("it is alchemy blitz"),
        }
    }

    /// Step until something has turned tiles, and return the events of that tick.
    fn step_to_flip(sim: &mut Sim) -> Vec<Event> {
        for _ in 0..1_000 {
            let events = sim.step();
            if events.iter().any(|e| matches!(e, Event::Flipped { .. })) {
                return events;
            }
        }
        panic!("nothing has turned");
    }

    fn tiles_of(sim: &Sim, metal: Metal) -> Vec<Pos> {
        positions()
            .filter(|p| sim.metal(*p) == Some(metal))
            .collect()
    }

    #[test]
    fn a_match_flips_the_row_it_is_in_up_to_gold() {
        let mut sim = alchemy_board();
        assert_eq!(tiles_of(&sim, Metal::Base).len(), 64);
        // One tile is ahead, and one is done.
        alchemy(&mut sim).tiles[7][5] = Metal::Lead;
        alchemy(&mut sim).tiles[7][6] = Metal::Gold;
        assert!(sim.swap(swap((7, 2), (6, 2))));
        let events = step_to_flip(&mut sim);
        let flipped = events.iter().find_map(|e| match e {
            Event::Flipped {
                tiles, makes_gold, ..
            } => Some((tiles.len(), *makes_gold)),
            _ => None,
        });
        assert_eq!(flipped, Some((7, true)));
        assert_eq!(tiles_of(&sim, Metal::Lead).len(), 6);
        assert!(tiles_of(&sim, Metal::Lead).iter().all(|p| p.row == 7));
        let gold = [Pos::new(7, 5), Pos::new(7, 6)];
        assert_eq!(tiles_of(&sim, Metal::Gold), gold);
    }

    #[test]
    fn crossing_lines_flip_a_row_and_a_column_once() {
        let mut sim = alchemy_board();
        // A T: the row 4 from 2 to 4, and the column 3 from 4 to 6.
        let cells = [(4, 2), (4, 3), (4, 4), (5, 3), (6, 3)].map(|(row, col)| Pos::new(row, col));
        let cause = Cause {
            move_id: 0,
            depth: 0,
        };
        let matched = sim.clear_match(0, cells.to_vec(), cause);
        sim.step_mode(&mut vec![Event::Matched(matched)]);
        let lead = tiles_of(&sim, Metal::Lead);
        assert_eq!(lead.len(), 15);
        assert!(lead.iter().all(|p| p.row == 4 || p.col == 3));
        assert!(tiles_of(&sim, Metal::Gold).is_empty());
    }

    #[test]
    fn what_special_gems_destroy_flips_its_tile() {
        // The flame gem lands at the end of the bottom row, so the row above it is hit.
        let mut sim = alchemy_board();
        make_flame(&mut sim, 6, 2);
        assert!(sim.swap(swap((7, 2), (6, 2))));
        step_to_flip(&mut sim);
        let above: Vec<Pos> = (1..4).map(|col| Pos::new(6, col)).collect();
        let lead = tiles_of(&sim, Metal::Lead);
        assert_eq!(lead.len(), 7 + 3, "{lead:?}");
        assert!(above.iter().all(|p| lead.contains(p)));
        // The gem beside the match is in its row, and then the flame gem destroys it as well.
        assert_eq!(tiles_of(&sim, Metal::Gold), [Pos::new(7, 3)]);

        // Lightning destroys the row that the match has turned already, and a column.
        let mut sim = alchemy_board();
        make_special(&mut sim, 6, 2, SpecialKind::Lightning);
        assert!(sim.swap(swap((7, 2), (6, 2))));
        step_to_flip(&mut sim);
        while sim.is_detonating() {
            sim.step();
        }
        let gold = tiles_of(&sim, Metal::Gold);
        assert!((0..8).all(|col| gold.contains(&Pos::new(7, col))));
        assert!((0..7).all(|row| sim.metal(Pos::new(row, 2)) == Some(Metal::Lead)));
    }

    /// The board is gold but for the bottom row, which is lead.
    fn gild_all_but_the_bottom(sim: &mut Sim) {
        alchemy(sim).tiles = [[Metal::Gold; SIZE]; SIZE];
        alchemy(sim).tiles[7] = [Metal::Lead; SIZE];
    }

    #[test]
    fn tiles_that_are_gold_have_been_lead_as_well() {
        let mut sim = alchemy_board();
        let turned = |sim: &Sim| [Metal::Lead, Metal::Gold].map(|metal| sim.tiles_turned(metal));
        assert_eq!(turned(&sim), [Some(0), Some(0)]);
        gild_all_but_the_bottom(&mut sim);
        assert_eq!(turned(&sim), [Some(64), Some(56)]);
        assert_eq!(turned(&Sim::new(1, Variant::Blitz)), [None, None]);
    }

    #[test]
    fn a_board_of_gold_earns_time_and_a_multiplier_and_starts_over() {
        let mut multiplier = 1;
        let mut earned = Vec::new();
        let mut state = alchemy_board().rules;
        for _ in 0..5 {
            let mut sim = alchemy_board();
            sim.rules = state;
            gild_all_but_the_bottom(&mut sim);
            // Far from full, so that all of the reward fits.
            timed(&mut sim).set_time_left(60 * 120);
            assert!(sim.swap(swap((7, 2), (6, 2))));
            // The match itself still scores as before.
            let events = step_to_flip(&mut sim);
            assert_eq!(matches(&events)[0].points, 250 * multiplier);
            let expected = loop {
                let before = sim.time_left().unwrap();
                let events = sim.step();
                let gilded = events.iter().find_map(|e| match e {
                    Event::BoardGilded { reward, .. } => Some(*reward),
                    _ => None,
                });
                if let Some(reward) = gilded {
                    multiplier += 1;
                    assert!(events.contains(&Event::MultiplierRaised { multiplier }));
                    assert_eq!(sim.multiplier(), Some(multiplier));
                    earned.push(reward / 120);
                    // The clock goes on at once.
                    break before + reward - 1;
                }
            };
            assert_eq!(sim.time_left(), Some(expected));
            // The bar is full with the new time, and drains from there.
            let full = (expected + 1) as f32;
            assert_eq!(sim.time_part(), Some(expected as f32 / full));
            let restored = Sim::restore(&sim.save().unwrap());
            let left = restored.time_left().unwrap() as f32;
            assert_eq!(restored.time_part(), Some(left / full));
            assert_eq!(tiles_of(&sim, Metal::Base).len(), 64);
            state = sim.rules;
        }
        assert_eq!(earned, [105, 60, 30, 25, 20]);
    }

    #[test]
    fn a_board_is_not_complete_until_special_gems_have_gone_off() {
        for kind in [SpecialKind::Flame, SpecialKind::Lightning] {
            let mut sim = alchemy_board();
            gild_all_but_the_bottom(&mut sim);
            make_special(&mut sim, 6, 2, kind);
            assert!(sim.swap(swap((7, 2), (6, 2))));
            step_to_flip(&mut sim);
            let time = sim.time_left();
            let mut held = 0;
            // All gold already, and stays so for as long as the clock stands still.
            while sim.is_matching() {
                assert_eq!(tiles_of(&sim, Metal::Gold).len(), 64);
                assert_eq!((sim.multiplier(), sim.time_left()), (Some(1), time));
                let events = sim.step();
                let is_gilded = events
                    .iter()
                    .any(|e| matches!(e, Event::BoardGilded { .. }));
                assert_eq!(is_gilded, !sim.is_matching());
                held += 1;
            }
            assert!(held > if kind.strikes() { 120 } else { 10 }, "{held}");
            assert_eq!(sim.multiplier(), Some(2));
            // Nothing of what went off before has turned a tile of the new board.
            assert_eq!(tiles_of(&sim, Metal::Base).len(), 64);
        }
    }

    #[test]
    fn two_hypercubes_leave_nothing_turned_on_the_next_board() {
        for (row, col) in [(0, 0), (3, 3), (4, 4), (7, 6)] {
            let mut sim = alchemy_board();
            for p in positions() {
                let is_top = p.row < SIZE / 2;
                alchemy(&mut sim).tiles[p.row][p.col] =
                    if is_top { Metal::Gold } else { Metal::Lead };
            }
            make_special(&mut sim, row, col, SpecialKind::Hypercube);
            make_special(&mut sim, row, col + 1, SpecialKind::Hypercube);
            assert!(sim.swap(swap((row, col), (row, col + 1))));
            let mut last_struck = 0;
            let gilded = loop {
                let events = sim.step();
                if events.iter().any(|e| matches!(e, Event::Struck(_))) {
                    last_struck = sim.tick;
                }
                if events
                    .iter()
                    .any(|e| matches!(e, Event::BoardGilded { .. }))
                {
                    break sim.tick;
                }
                assert!(sim.tick < 5_000);
            };
            assert!(gilded > last_struck);
            assert_eq!(tiles_of(&sim, Metal::Base).len(), 64);
            for _ in 0..240 {
                let events = sim.step();
                assert!(!events.iter().any(|e| matches!(e, Event::Struck(_))));
                if events.iter().any(|e| matches!(e, Event::Matched(_))) {
                    break;
                }
                assert_eq!(tiles_of(&sim, Metal::Base).len(), 64);
            }
        }
    }

    #[test]
    fn the_clock_never_shows_more_than_five_minutes() {
        let mut sim = alchemy_board();
        gild_all_but_the_bottom(&mut sim);
        // The first board earns 1:45, but there is only room for 1:00.
        timed(&mut sim).set_time_left(4 * 60 * 120);
        assert!(sim.swap(swap((7, 2), (6, 2))));
        let reward = loop {
            let before = sim.time_left().unwrap();
            let events = sim.step();
            if let Some(Event::BoardGilded { reward, .. }) = events
                .iter()
                .find(|e| matches!(e, Event::BoardGilded { .. }))
            {
                assert_eq!(before + reward, 5 * 60 * 120);
                break *reward;
            }
        };
        // The clock goes on at once.
        assert_eq!(sim.time_left(), Some(5 * 60 * 120 - 1));
        assert!((60 * 120..62 * 120).contains(&reward), "{reward}");
    }

    #[test]
    fn no_time_is_earned_once_it_is_up() {
        let mut sim = alchemy_board();
        gild_all_but_the_bottom(&mut sim);
        make_flame(&mut sim, 7, 4);
        alchemy(&mut sim).tiles[7] = [Metal::Gold; SIZE];
        alchemy(&mut sim).tiles[7][4] = Metal::Lead;
        timed(&mut sim).set_time_left(1);
        assert!(sim.step().contains(&Event::TimeUp));
        let mut rewards = Vec::new();
        loop {
            let events = sim.step();
            rewards.extend(events.iter().filter_map(|e| match e {
                Event::BoardGilded { reward, .. } => Some(*reward),
                _ => None,
            }));
            if events.contains(&Event::GameOver) {
                break;
            }
        }
        assert_eq!((rewards[0], sim.time_left()), (0, Some(0)));
        assert!(sim.multiplier() >= Some(2) && !sim.accepts_moves());
    }

    #[test]
    fn alchemy_lasts_two_and_a_half_minutes_and_multiplies_all_points() {
        let mut sim = Sim::new(3, Variant::Alchemy);
        assert_eq!(sim.time_left(), Some(150 * 120));
        timed(&mut sim).set_time_left(0);
        assert_eq!(Sim::new(3, Variant::Blitz).metal(Pos::new(0, 0)), None);

        // The speed bonus as well.
        let mut sim = alchemy_board();
        sim.unlock_meter();
        assert_eq!(sim.speed_bonus(), 1_000);
        gild_all_but_the_bottom(&mut sim);
        assert!(sim.swap(swap((7, 2), (6, 2))));
        while sim.multiplier() == Some(1) {
            sim.step();
        }
        while !sim.is_settled() {
            sim.step();
        }
        assert_eq!(sim.multiplier(), Some(2));
        // What is shown stays the same, but twice as much is earned.
        sim.unlock_meter();
        assert_eq!(sim.speed_bonus(), 1_000);
        let next = sim.suggest_move().unwrap();
        assert!(sim.swap(next));
        let earned = (0..400).find_map(|_| {
            sim.step().iter().find_map(|e| match e {
                Event::SpeedBonus { points, .. } => Some(*points),
                _ => None,
            })
        });
        assert_eq!(earned, Some(2_000));
        assert_eq!(sim.speed_bonus(), 1_000);
    }

    /// Not a check: prints how a bot that makes a move whenever a time has passed does, for tuning.
    /// `cargo test gilding -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn gilding() {
        for every in [120, 240, 360] {
            for seed in 0..4 {
                let mut sim = Sim::new(seed, Variant::Alchemy);
                let mut gilded = Vec::new();
                while sim.tick < 30 * 60 * 120 {
                    if sim.tick.is_multiple_of(every)
                        && let Some(swap) = sim.suggest_move()
                    {
                        sim.swap(swap);
                    }
                    let events = sim.step();
                    if events
                        .iter()
                        .any(|e| matches!(e, Event::BoardGilded { .. }))
                    {
                        gilded.push(sim.next_move_id());
                    }
                    if events.contains(&Event::GameOver) {
                        break;
                    }
                }
                let (minutes, score) = (sim.tick / 7_200, sim.score);
                println!("every {every}, {minutes} min, {score}: gold after moves {gilded:?}");
            }
        }
    }
}
