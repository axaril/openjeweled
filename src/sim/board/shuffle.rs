//! Shuffles the board between two levels of classic, after `old_assets/classic-level-shuffle.md`. Every
//! gem stays what it is, and only moves to another place.

use super::{
    Board,
    gem::Cell,
    matching::{Colors, has_match, has_move, makes_match},
};
use crate::sim::{Gem, Pos, SIZE, positions};

/// How many blocks are picked in a pass, and how many more if the board has no move after that.
const PICKS: u32 = 16;
const EXTRA_PICKS: u32 = 4;
/// How many pairs are tried before the board is looked at again.
const PAIRS: u32 = 3;
/// The lower half has to offer so many moves.
const LOW_MOVES: usize = 4;
/// The original goes on until it succeeds. These are far more than it takes, but a board with hardly
/// two gems alike must not stop the game. The board is then taken as it is.
const MAX_PASSES: u32 = 200;
const MAX_BATCHES: u32 = 2_000;

type Cells = [[Cell; SIZE]; SIZE];

impl Board {
    /// Move the gems around. All must be at rest.
    pub(in crate::sim) fn shuffle(&mut self) {
        self.turn_blocks();
        for _ in 0..MAX_BATCHES {
            self.swap_pairs();
            if self.has_low_moves() {
                break;
            }
        }
        for p in positions() {
            if let Some(gem) = self.gem_mut(p) {
                gem.y = p.row as f32;
            }
        }
    }

    /// Turn the whole board around, then some of its blocks, until there is a move.
    fn turn_blocks(&mut self) {
        for _ in 0..MAX_PASSES {
            self.turn_around();
            let baseline = self.cells;
            if self.turn_some_blocks(&baseline) {
                return;
            }
            self.cells = baseline;
        }
    }

    fn turn_around(&mut self) {
        self.cells.reverse();
        for row in &mut self.cells {
            row.reverse();
        }
    }

    /// Returns whether there is a move in the end.
    fn turn_some_blocks(&mut self, baseline: &Cells) -> bool {
        for pick in 1..=PICKS + EXTRA_PICKS {
            let col = self.draw(6);
            let row = self.draw(6);
            self.turn_block(Pos::new(row, col), baseline);
            if pick >= PICKS && (self.has_hypercube() || has_move(&self.colors())) {
                return true;
            }
        }
        false
    }

    /// Turn the four gems from `corner` on, clockwise or else the other way, unless both make a match or
    /// they have been turned already.
    fn turn_block(&mut self, corner: Pos, baseline: &Cells) {
        let Pos { row, col } = corner;
        let id = |cell: &Cell| match cell {
            Cell::Gem(gem) => Some(gem.id),
            Cell::Empty(_) => None,
        };
        if id(&self.cells[row][col]) != id(&baseline[row][col]) {
            return;
        }
        let (a, b) = (baseline[row][col], baseline[row][col + 1]);
        let (c, d) = (baseline[row + 1][col], baseline[row + 1][col + 1]);
        // The last puts them back.
        for [[e, f], [g, h]] in [[[c, a], [d, b]], [[b, d], [a, c]], [[a, b], [c, d]]] {
            (self.cells[row][col], self.cells[row][col + 1]) = (e, f);
            (self.cells[row + 1][col], self.cells[row + 1][col + 1]) = (g, h);
            if !has_match(&self.colors()) {
                return;
            }
        }
    }

    /// Have a few pairs from anywhere trade places, but not those that would make a match.
    fn swap_pairs(&mut self) {
        for _ in 0..PAIRS {
            let [row_a, col_a, row_b, col_b] = [(); 4].map(|()| self.draw(7));
            let (a, b) = (self.cells[row_a][col_a], self.cells[row_b][col_b]);
            self.cells[row_a][col_a] = b;
            self.cells[row_b][col_b] = a;
            if has_match(&self.colors()) {
                self.cells[row_a][col_a] = a;
                self.cells[row_b][col_b] = b;
            }
        }
    }

    /// Whether enough moves start in the lower half. Each is counted from the gem's place that the match
    /// goes through, so one swap may count twice, and the other gem may be higher up.
    pub(in crate::sim) fn has_low_moves(&self) -> bool {
        let colors = self.colors();
        positions()
            .filter(|p| p.row >= SIZE / 2)
            .flat_map(|p| p.neighbors().map(move |to| (p, to)))
            .filter(|&(p, to)| self.is_move_from(&colors, p, to))
            .nth(LOW_MOVES - 1)
            .is_some()
    }

    fn is_move_from(&self, colors: &Colors, p: Pos, to: Pos) -> bool {
        if self.gem(p).is_some_and(Gem::is_hypercube) {
            return true;
        }
        let mut swapped = *colors;
        swapped[p.row][p.col] = colors[to.row][to.col];
        swapped[to.row][to.col] = colors[p.row][p.col];
        makes_match(&swapped, p)
    }

    /// Those of all gems, wherever they are drawn.
    fn colors(&self) -> Colors {
        self.colors_where(|_| true)
    }

    /// A random number with only these bits.
    fn draw(&mut self, bits: u64) -> usize {
        (self.rng.next() & bits) as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::{COLORS, Setup, Sim, SpecialKind, Variant};

    fn settled(seed: u64) -> Sim {
        let mut sim = Sim::new(seed, Variant::Classic);
        while !sim.is_settled() {
            sim.step();
        }
        sim
    }

    /// What must not change, in any order.
    fn gems(sim: &Sim) -> Vec<(u32, usize, Option<SpecialKind>)> {
        let mut gems: Vec<_> = sim
            .gems()
            .map(|(_, g)| (g.id, g.color, g.special))
            .collect();
        gems.sort_by_key(|gem| gem.0);
        gems
    }

    #[test]
    fn a_shuffle_keeps_every_gem_and_leaves_moves_in_the_lower_half() {
        for seed in 0..300 {
            let mut sim = settled(seed);
            for (row, kind) in [
                (0, SpecialKind::Flame),
                (3, SpecialKind::Lightning),
                (6, SpecialKind::Hypercube),
            ] {
                if seed % 2 == 0 {
                    sim.gem_mut(Pos::new(row, 2)).unwrap().special = Some(kind);
                }
            }
            // One without a move gets some, too.
            if seed % 5 == 1 {
                sim.prepare(Setup::Stuck);
                assert!(sim.lacks_moves());
            }
            let (before, places) = (gems(&sim), sim.cells);
            sim.shuffle();
            assert_eq!(gems(&sim), before);
            assert_ne!(sim.cells, places);
            assert!(sim.is_settled());
            assert!(!has_match(&sim.colors()) && sim.has_low_moves());
            assert!(!sim.available_moves().is_empty());
        }
    }

    #[test]
    fn the_board_is_turned_around() {
        let mut sim = settled(1);
        let id = sim.gem(Pos::new(2, 1)).unwrap().id;
        sim.turn_around();
        assert_eq!(sim.gem(Pos::new(5, 6)).unwrap().id, id);
    }

    /// Colours without any match or move, but for these.
    fn quiet(cells: &[(usize, usize, usize)]) -> Sim {
        let mut sim = settled(1);
        for p in positions() {
            sim.gem_mut(p).unwrap().color = (p.col + 3 * p.row) % (COLORS - 1);
        }
        for &(row, col, color) in cells {
            sim.gem_mut(Pos::new(row, col)).unwrap().color = color;
        }
        assert!(!has_match(&sim.colors()));
        sim
    }

    /// The ids of a block, and those after it has been turned.
    fn turn(sim: &mut Sim) -> ([u32; 4], [u32; 4]) {
        let corner = Pos::new(2, 2);
        let ids = |sim: &Sim| {
            [(2, 2), (2, 3), (3, 2), (3, 3)].map(|(r, c)| sim.gem(Pos::new(r, c)).unwrap().id)
        };
        let (before, baseline) = (ids(sim), sim.cells);
        sim.turn_block(corner, &baseline);
        let after = ids(sim);
        if before != after {
            sim.turn_block(corner, &baseline);
            assert_eq!(ids(sim), after, "only once");
        }
        (before, after)
    }

    #[test]
    fn blocks_turn_clockwise_or_else_the_other_way_or_not_at_all() {
        const X: usize = COLORS - 1;
        let ([a, b, c, d], after) = turn(&mut quiet(&[]));
        assert_eq!(after, [c, a, d, b]);
        // The gem at the lower left would make a row with the two on the left once it is above.
        let row = [(2, 0, X), (2, 1, X), (3, 2, X)];
        let ([a, b, c, d], after) = turn(&mut quiet(&row));
        assert_eq!(after, [b, d, a, c]);
        // So would the one at the upper right.
        let both = [(2, 0, X), (2, 1, X), (3, 2, X), (2, 3, X)];
        let (before, after) = turn(&mut quiet(&both));
        assert_eq!(after, before);
    }

    #[test]
    fn hopeless_boards_do_not_take_forever() {
        // A match that is there already stops everything.
        let mut sim = settled(1);
        for p in positions() {
            sim.gem_mut(p).unwrap().color = 0;
        }
        let before = gems(&sim);
        sim.shuffle();
        assert_eq!(gems(&sim), before);
    }
}
