//! Prepares something to try out, for debug mode: a match or a special gem that takes one move
//! to use.

use super::{
    COLORS, Gem, Move, Moves, Pos, SIZE, Sim, SpecialKind, Swap,
    matching::{Colors, after_move, match_groups, moves_in},
    positions,
};
use std::ops::RangeInclusive;

/// What to prepare.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Setup {
    /// A swap that matches this many in a line, see [`Setup::LINES`].
    Line(usize),
    /// An L or T, of a line of this many and one of three, see [`Setup::MULTIS`].
    Multi(usize),
    /// A flame gem or a lightning gem, and two gems to match it with. Or a hypercube: if there is
    /// one already, beside it, so that the two can be swapped.
    Special(SpecialKind),
    /// A swap that matches a row of this many but for one, which is still falling into place, see
    /// [`Setup::WAITS`]. Gives the match something to wait for if the swap is made at once.
    Waiting(usize),
    /// A board without a move, which ends a game of classic.
    Stuck,
}

/// The longest line that a swap can complete: two gems on each side of the one that moves. In a
/// longer one, three or more must be next to each other before.
const LONGEST: usize = 5;

/// How many rows the fourth gem falls. It has to take longer than the swap.
const LIFT: usize = 5;

impl Setup {
    /// The lengths there are of each, for which `ui/debug.rs` has buttons.
    #[cfg(test)]
    pub const LINES: RangeInclusive<usize> = 4..=SIZE;
    pub const MULTIS: RangeInclusive<usize> = 3..=SIZE;
    #[cfg(test)]
    pub const WAITS: RangeInclusive<usize> = 4..=LONGEST;

    /// Whether part of the line has to match already. The rules leave such a match alone until
    /// a move reaches it, as its gems have no [`Cause`](super::Cause).
    fn is_ready_made(self, moves: Moves) -> bool {
        match self {
            Self::Line(length) => length > LONGEST,
            // A twist takes the gem from where the lines cross into one of them, so it has their colour,
            // and the other line is whole before.
            Self::Multi(length) => length > LONGEST || (moves == Moves::Twists && length > 3),
            _ => false,
        }
    }
}

/// One way to do it.
struct Plan {
    play: Move,
    /// Where it takes the gem that completes the match.
    to: Pos,
    /// The cells that match after the move, row by row.
    line: Vec<Pos>,
    color: usize,
}

impl Plan {
    /// The cells that need the colour before the move.
    fn colored(&self) -> impl Iterator<Item = Pos> {
        self.line.iter().map(|&p| self.play.source(p))
    }

    /// The gem at the end of the row that is to fall into place, in [`Setup::Waiting`].
    fn last_to_land(&self) -> Pos {
        let (first, last) = (self.line[0], self.line[self.line.len() - 1]);
        if self.to == first { last } else { first }
    }
}

impl Sim {
    /// Recolour a few gems to prepare `setup`, and return the move that uses it. Does nothing
    /// unless the board is settled and the game goes on. There is no move for [`Setup::Stuck`].
    pub fn prepare(&mut self, setup: Setup) -> Option<Move> {
        if !self.is_settled() || !self.accepts_moves() {
            return None;
        }
        if setup == Setup::Stuck {
            self.prepare_stuck();
            return None;
        }
        if setup == Setup::Special(SpecialKind::Hypercube) {
            return self.prepare_hypercube();
        }
        let others = self.worthwhile(&self.colors_at_rest());
        let mut plans = plans(setup, self.moves());
        let mut spoiling = None;
        while !plans.is_empty() {
            let pick = self.rng.next() as usize % plans.len();
            let plan = plans.swap_remove(pick);
            if !self.is_possible(&plan, setup) {
                continue;
            }
            if self.spares(&others, &plan) {
                return Some(self.carry_out(&plan, setup));
            }
            spoiling.get_or_insert(plan);
        }
        spoiling.map(|plan| self.carry_out(&plan, setup))
    }

    /// Colour the board so that no two gems next to each other in a line, or with one between them, are
    /// alike. A match needs such a pair before the swap, or the twist.
    fn prepare_stuck(&mut self) {
        let first = self.rng.color();
        for p in positions() {
            if let Some(gem) = self.gem_mut(p) {
                gem.color = (first + p.col + 3 * p.row) % COLORS;
                gem.special = gem.special.filter(|kind| *kind != SpecialKind::Hypercube);
            }
        }
    }

    /// Turn a gem into a hypercube, and return the move that uses it.
    fn prepare_hypercube(&mut self) -> Option<Move> {
        let is_plain = |p| self.gem(p).is_some_and(|gem| gem.special.is_none());
        let is_cube = |p| self.gem(p).is_some_and(Gem::is_hypercube);
        let beside = |from: Pos| positions().filter(move |to| from.adjacent(*to));
        let mut swaps: Vec<Swap> = positions()
            .filter(|&from| is_plain(from))
            .flat_map(|from| beside(from).map(move |to| Swap { from, to }))
            .filter(|swap| is_cube(swap.to) || is_plain(swap.to))
            .collect();
        if swaps.iter().any(|swap| is_cube(swap.to)) {
            swaps.retain(|swap| is_cube(swap.to));
        }
        // As in `spares`.
        let colors = self.colors_at_rest();
        let before = self.worthwhile(&colors);
        let spares_others = |swap: &Swap| {
            let mut colors = colors;
            colors[swap.from.row][swap.from.col] = None;
            let after = self.worthwhile(&colors);
            before.iter().all(|found| after.contains(found))
        };
        let sparing: Vec<Swap> = swaps.iter().copied().filter(spares_others).collect();
        if !sparing.is_empty() {
            swaps = sparing;
        }
        if swaps.is_empty() {
            return None;
        }
        let swap = swaps[self.rng.next() as usize % swaps.len()];
        self.gem_mut(swap.from)?.special = Some(SpecialKind::Hypercube);
        self.moves().carrying(swap.from, swap.to)
    }

    fn colors_after(&self, plan: &Plan) -> Colors {
        let mut colors = self.colors_at_rest();
        for p in plan.colored() {
            colors[p.row][p.col] = Some(plan.color);
        }
        colors
    }

    /// Whether the plan makes just the match it should, and only once the move is made. If
    /// `setup` is ready-made, parts of that match may be there before.
    fn is_possible(&self, plan: &Plan, setup: Setup) -> bool {
        let is_plain = |p| self.gem(p).is_some_and(|gem| gem.special.is_none());
        // Moving a hypercube would set it off.
        let is_cube = |p| self.gem(p).is_some_and(Gem::is_hypercube);
        if plan.play.cells().any(is_cube) || !plan.colored().all(is_plain) {
            return false;
        }
        if let Setup::Waiting(_) = setup {
            // A twist can reach into the column that is still falling.
            let last = plan.last_to_land();
            let is_falling = |p: Pos| p.col == last.col && p.row <= last.row;
            if plan.play.cells().any(is_falling) {
                return false;
            }
        }
        let before = self.colors_after(plan);
        // With a twist, the gem that completes the match may be in line with a part that is ready-made.
        let may_match = |p: &Pos| {
            plan.line.contains(p)
                || self.moves() == Moves::Twists && plan.colored().any(|colored| colored == *p)
        };
        let is_early = |(_, cells): &(usize, Vec<Pos>)| {
            plan.colored().any(|p| cells.contains(&p))
                && !(setup.is_ready_made(self.moves()) && cells.iter().all(may_match))
        };
        if match_groups(&before).iter().any(is_early) {
            return false;
        }
        let made = matches_of(&before, plan.play);
        made.len() == 1 && made[0] == plan.line
    }

    /// Whether what was prepared earlier, `others`, can still be used.
    fn spares(&self, others: &[(Move, Vec<Pos>)], plan: &Plan) -> bool {
        if others.is_empty() {
            return true;
        }
        let after = self.worthwhile(&self.colors_after(plan));
        others.iter().all(|found| after.contains(found))
    }

    /// The moves that match a special gem, or five gems, each with the match it makes.
    fn worthwhile(&self, colors: &Colors) -> Vec<(Move, Vec<Pos>)> {
        let mut found = Vec::new();
        for play in moves_in(colors, self.moves()) {
            let is_special = |p: Pos| {
                self.gem(play.source(p))
                    .is_some_and(|gem| gem.special.is_some())
            };
            for cells in matches_of(colors, play) {
                if cells.len() >= 5 || cells.iter().any(|&p| is_special(p)) {
                    found.push((play, cells));
                }
            }
        }
        found
    }

    fn carry_out(&mut self, plan: &Plan, setup: Setup) -> Move {
        for p in plan.colored() {
            if let Some(gem) = self.gem_mut(p) {
                gem.color = plan.color;
            }
        }
        if let Some(gem) = self.gem_mut(plan.play.source(plan.to)) {
            gem.special = match setup {
                Setup::Special(kind) => Some(kind),
                _ => None,
            };
        }
        if let Setup::Waiting(_) = setup {
            self.lift(plan.last_to_land());
        }
        plan.play
    }

    /// Move a gem and all those above it up, to fall back to where they were.
    fn lift(&mut self, lowest: Pos) {
        for row in 0..=lowest.row {
            if let Some(gem) = self.gem_mut(Pos::new(row, lowest.col)) {
                gem.y -= LIFT as f32;
            }
        }
    }
}

/// The matches that a move makes. Leaves out those that were there before, which only
/// [`Setup::is_ready_made`] brings about.
fn matches_of(colors: &Colors, play: Move) -> Vec<Vec<Pos>> {
    match_groups(&after_move(colors, play))
        .into_iter()
        .map(|(_, cells)| cells)
        .filter(|cells| play.cells().any(|p| cells.contains(&p)))
        .collect()
}

/// Every place, direction and colour, whether possible on this board or not.
fn plans(setup: Setup, moves: Moves) -> Vec<Plan> {
    let mut plans = Vec::new();
    for to in positions() {
        for line in shapes(setup, to) {
            for from in to.neighbors() {
                if line.contains(&from) {
                    continue;
                }
                let Some(play) = moves.carrying(from, to) else {
                    continue;
                };
                plans.extend((0..COLORS).map(|color| Plan {
                    play,
                    to,
                    line: line.clone(),
                    color,
                }));
            }
        }
    }
    plans
}

/// The matches that `setup` can make around `to`, each row by row.
fn shapes(setup: Setup, to: Pos) -> Vec<Vec<Pos>> {
    let across = |length| lines(to, length, (0, 1));
    let down = |length| lines(to, length, (1, 0));
    match setup {
        // It needs no match.
        Setup::Special(SpecialKind::Hypercube) | Setup::Stuck => Vec::new(),
        Setup::Special(_) => [across(3), down(3)].concat(),
        Setup::Line(length) => [across(length), down(length)].concat(),
        // The falling gem must land in a row, and be in sight all the way.
        Setup::Waiting(_) if to.row < LIFT => Vec::new(),
        Setup::Waiting(length) => across(length),
        Setup::Multi(length) => [(across(length), down(3)), (across(3), down(length))]
            .iter()
            .flat_map(|(rows, columns)| {
                rows.iter()
                    .flat_map(|row| columns.iter().map(|column| join(row, column)))
            })
            .collect(),
    }
}

/// The lines of this length through `to`, in one direction. In those longer than a swap can
/// complete, `to` is not near an end, so that as little as possible matches before.
fn lines(to: Pos, length: usize, (row, col): (i32, i32)) -> Vec<Vec<Pos>> {
    let margin = if length > LONGEST { 2 } else { 0 };
    let length = length as i32;
    (margin..length - margin)
        .filter_map(|before| {
            (0..length)
                .map(|i| to.offset(row * (i - before), col * (i - before)))
                .collect()
        })
        .collect()
}

/// Two lines that cross, as one match.
fn join(a: &[Pos], b: &[Pos]) -> Vec<Pos> {
    let mut cells = [a, b].concat();
    cells.sort_by_key(|p| (p.row, p.col));
    cells.dedup();
    cells
}
