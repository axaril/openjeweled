//! Prepares something to try out, for debug mode: a special gem, or five in a line, that takes
//! one swap to use.

use super::{
    COLORS, Gem, Pos, Sim, SpecialKind, Swap,
    matching::{Colors, makes_match, match_groups, moves_in},
    positions,
};

/// What to prepare.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Setup {
    /// A flame gem, and two gems to match it with.
    Flame,
    /// The same with a lightning gem.
    Lightning,
    /// Four gems in a line with a gap, and a fifth beside the gap.
    Five,
    /// A swap that makes three in a row, while a fourth gem is falling into place beside them.
    /// Gives the match something to wait for if the swap is made at once.
    Waiting,
    /// An L or T with a line of four, which leaves both a lightning gem and a flame gem.
    Multi,
    /// A hypercube. If there is one already, beside it, so that the two can be swapped.
    Hypercube,
}

/// How many rows the fourth gem falls. It has to take longer than the swap.
const LIFT: usize = 5;

impl Setup {
    fn special(self) -> Option<SpecialKind> {
        match self {
            Self::Flame => Some(SpecialKind::Flame),
            Self::Lightning => Some(SpecialKind::Lightning),
            Self::Hypercube => Some(SpecialKind::Hypercube),
            Self::Five | Self::Waiting | Self::Multi => None,
        }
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

    /// The gem at the end of the line that is to fall into place, in [`Setup::Waiting`].
    fn last_to_land(&self) -> Pos {
        let (first, last) = (self.line[0], self.line[self.line.len() - 1]);
        if self.swap.to == first { last } else { first }
    }
}

impl Sim {
    /// Recolour a few gems to prepare `setup`, and return the swap that uses it. Does nothing
    /// unless the board is settled.
    pub fn prepare(&mut self, setup: Setup) -> Option<Swap> {
        if !self.is_settled() {
            return None;
        }
        if setup == Setup::Hypercube {
            return self.prepare_hypercube();
        }
        let mut plans = plans(setup);
        let mut spoiling = None;
        while !plans.is_empty() {
            let pick = self.rng.next() as usize % plans.len();
            let plan = plans.swap_remove(pick);
            if !self.is_possible(&plan) {
                continue;
            }
            if self.spares_others(&plan) {
                return Some(self.carry_out(&plan, setup));
            }
            spoiling.get_or_insert(plan);
        }
        spoiling.map(|plan| self.carry_out(&plan, setup))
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
        // As in `spares_others`.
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

    /// Whether the plan makes just the match it should, and only once the swap is made.
    fn is_possible(&self, plan: &Plan) -> bool {
        let is_plain = |p| self.gem(p).is_some_and(|gem| gem.special.is_none());
        let before = self.colors_after(plan);
        // Swapping a hypercube would set it off.
        if self.gem(plan.swap.to).is_some_and(Gem::is_hypercube) {
            return false;
        }
        if !plan.colored().all(is_plain) || plan.colored().any(|p| makes_match(&before, p)) {
            return false;
        }
        let groups = match_groups(&swapped(before, plan.swap));
        groups.len() == 1 && groups[0].1 == plan.line
    }

    /// Whether what was prepared earlier can still be used.
    fn spares_others(&self, plan: &Plan) -> bool {
        let after = self.worthwhile(&self.colors_after(plan));
        self.worthwhile(&self.colors_at_rest())
            .iter()
            .all(|found| after.contains(found))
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
            for (_, cells) in match_groups(&swapped(*colors, swap)) {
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
            gem.special = setup.special();
        }
        if setup == Setup::Waiting {
            self.lift(plan.last_to_land());
        }
        plan.swap
    }
}

impl Sim {
    /// Move a gem and all those above it up, to fall back to where they were.
    fn lift(&mut self, lowest: Pos) {
        for row in 0..=lowest.row {
            if let Some(gem) = self.gem_mut(Pos::new(row, lowest.col)) {
                gem.y -= LIFT as f32;
            }
        }
    }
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
            for (down, right) in [(0, 1), (1, 0), (0, -1), (-1, 0)] {
                let Some(from) = to.offset(down, right) else {
                    continue;
                };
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
        Setup::Flame | Setup::Lightning => [across(3), down(3)].concat(),
        Setup::Five => [across(5), down(5)].concat(),
        // It needs no match.
        Setup::Hypercube => Vec::new(),
        // The falling gem must land in a row, and be in sight all the way.
        Setup::Waiting if to.row < LIFT => Vec::new(),
        Setup::Waiting => across(4),
        Setup::Multi => [(across(4), down(3)), (across(3), down(4))]
            .iter()
            .flat_map(|(rows, columns)| {
                rows.iter()
                    .flat_map(|row| columns.iter().map(|column| join(row, column)))
            })
            .collect(),
    }
}

/// The lines of this length through `to`, in one direction.
fn lines(to: Pos, length: i32, (row, col): (i32, i32)) -> Vec<Vec<Pos>> {
    (0..length)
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
