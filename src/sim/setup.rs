//! Prepares something to try out, for debug mode: a match or a special gem that takes one swap
//! to use.

use super::{
    COLORS, Gem, Pos, SIZE, Sim, SpecialKind, Swap,
    board::{
        Board,
        matching::{Colors, match_groups, moves_in},
    },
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
    /// A flame gem, a lightning gem or a supernova gem, and two gems to match it with. Or a hypercube: if there is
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

/// How many rows the last gem falls in [`Setup::Waiting`]. It has to take longer than the swap.
const LIFT: usize = 6;

impl Setup {
    /// The lengths there are of each, for which `ui/debug.rs` has buttons.
    #[cfg(test)]
    pub const LINES: RangeInclusive<usize> = 4..=SIZE;
    pub const MULTIS: RangeInclusive<usize> = 3..=SIZE;
    #[cfg(test)]
    pub const WAITS: RangeInclusive<usize> = 4..=LONGEST + 1;

    /// Whether part of the line has to match already. The rules leave such a match alone until
    /// a move reaches it, as its gems have no [`Cause`](super::Cause). In [`Setup::Waiting`] it only would
    /// if the last gem had landed.
    fn is_ready_made(self) -> bool {
        matches!(self, Self::Line(length) | Self::Multi(length) | Self::Waiting(length) if length > LONGEST)
    }
}

/// One way to do it.
struct Plan {
    swap: Swap,
    /// The cells that match after the swap, row by row.
    line: Vec<Pos>,
    color: usize,
}

impl Plan {
    /// The cells that need the colour before the swap.
    fn colored(&self) -> impl Iterator<Item = Pos> {
        let Swap { from, to } = self.swap;
        self.line
            .iter()
            .map(move |&p| if p == to { from } else { p })
    }

    /// The gem at the end of the row that is to fall into place, in [`Setup::Waiting`]. It is the end
    /// farther from the swap, so that a swap can complete the rest.
    fn last_to_land(&self) -> Pos {
        let (first, last) = (self.line[0], self.line[self.line.len() - 1]);
        let to = self.swap.to;
        if to.distance(first) < to.distance(last) {
            last
        } else {
            first
        }
    }
}

impl Sim {
    /// Recolour a few gems to prepare `setup`, and return the swap that uses it. Does nothing
    /// unless the board is settled and the game goes on. There is no swap for [`Setup::Stuck`].
    pub fn prepare(&mut self, setup: Setup) -> Option<Swap> {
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
        let mut plans = plans(setup);
        let mut spoiling = None;
        while !plans.is_empty() {
            let pick = self.rng.next() as usize % plans.len();
            let plan = plans.swap_remove(pick);
            if !self.is_possible(&plan, setup.is_ready_made()) {
                continue;
            }
            if self.spares(&others, &plan) {
                return Some(self.carry_out(&plan, setup));
            }
            spoiling.get_or_insert(plan);
        }
        spoiling.map(|plan| self.carry_out(&plan, setup))
    }
}

impl Board {
    /// Colour the board so that no two gems next to each other in a line, or with one between them, are
    /// alike. A match needs such a pair before the swap.
    fn prepare_stuck(&mut self) {
        let first = self.rng.color();
        for p in positions() {
            if let Some(gem) = self.gem_mut(p) {
                gem.color = (first + p.col + 3 * p.row) % COLORS;
                gem.special = gem.special.filter(|kind| *kind != SpecialKind::Hypercube);
            }
        }
    }

    /// Turn a gem into a hypercube, and return the swap that uses it.
    fn prepare_hypercube(&mut self) -> Option<Swap> {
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
        Some(swap)
    }

    fn colors_after(&self, plan: &Plan) -> Colors {
        let mut colors = self.colors_at_rest();
        for p in plan.colored() {
            colors[p.row][p.col] = Some(plan.color);
        }
        colors
    }

    /// Whether the plan makes just the match it should, and only once the swap is made. If
    /// `ready_made`, parts of that match may be there before.
    fn is_possible(&self, plan: &Plan, ready_made: bool) -> bool {
        let is_plain = |p| self.gem(p).is_some_and(|gem| gem.special.is_none());
        // Swapping a hypercube would set it off.
        let is_in_the_way = |gem: &Gem| gem.is_hypercube() || gem.color == plan.color;
        if self.gem(plan.swap.to).is_some_and(is_in_the_way) || !plan.colored().all(is_plain) {
            return false;
        }
        let before = self.colors_after(plan);
        let is_early = |(_, cells): &(usize, Vec<Pos>)| {
            plan.colored().any(|p| cells.contains(&p))
                && !(ready_made && cells.iter().all(|p| plan.line.contains(p)))
        };
        if match_groups(&before).iter().any(is_early) {
            return false;
        }
        let made = matches_of(&before, plan.swap);
        made.len() == 1 && made[0] == plan.line
    }

    /// Whether what was prepared earlier, `others`, can still be used.
    fn spares(&self, others: &[(Swap, Vec<Pos>)], plan: &Plan) -> bool {
        if others.is_empty() {
            return true;
        }
        let after = self.worthwhile(&self.colors_after(plan));
        others.iter().all(|found| after.contains(found))
    }

    /// The swaps that match a special gem, or five gems, each with the match it makes.
    fn worthwhile(&self, colors: &Colors) -> Vec<(Swap, Vec<Pos>)> {
        let mut found = Vec::new();
        for swap in moves_in(colors) {
            let Swap { from, to } = swap;
            let is_special = |p: Pos| {
                // Where the gem at `p` was before the swap.
                let p = match p {
                    p if p == from => to,
                    p if p == to => from,
                    p => p,
                };
                self.gem(p).is_some_and(|gem| gem.special.is_some())
            };
            for cells in matches_of(colors, swap) {
                if cells.len() >= 5 || cells.iter().any(|&p| is_special(p)) {
                    found.push((swap, cells));
                }
            }
        }
        found
    }

    fn carry_out(&mut self, plan: &Plan, setup: Setup) -> Swap {
        for p in plan.colored() {
            if let Some(gem) = self.gem_mut(p) {
                gem.color = plan.color;
            }
        }
        if let Some(gem) = self.gem_mut(plan.swap.from) {
            gem.special = match setup {
                Setup::Special(kind) => Some(kind),
                _ => None,
            };
        }
        if let Setup::Waiting(_) = setup {
            self.lift(plan.last_to_land());
        }
        plan.swap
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

/// The matches that a swap makes. Leaves out those that were there before, which only
/// [`Setup::is_ready_made`] brings about.
fn matches_of(colors: &Colors, swap: Swap) -> Vec<Vec<Pos>> {
    match_groups(&swapped(*colors, swap))
        .into_iter()
        .map(|(_, cells)| cells)
        .filter(|cells| cells.contains(&swap.from) || cells.contains(&swap.to))
        .collect()
}

fn swapped(mut colors: Colors, Swap { from, to }: Swap) -> Colors {
    let moved = colors[from.row][from.col];
    colors[from.row][from.col] = colors[to.row][to.col];
    colors[to.row][to.col] = moved;
    colors
}

/// Every place, direction and colour, whether possible on this board or not.
fn plans(setup: Setup) -> Vec<Plan> {
    let mut plans = Vec::new();
    for to in positions() {
        for line in shapes(setup, to) {
            for from in to.neighbors() {
                if line.contains(&from) {
                    continue;
                }
                plans.extend((0..COLORS).map(|color| Plan {
                    swap: Swap { from, to },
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
