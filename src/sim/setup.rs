//! Prepares something to try out, for debug mode: a special gem, or five in a line, that takes
//! one swap to use.

use super::{
    COLORS, Pos, Sim, SpecialKind, Swap,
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
}

impl Setup {
    fn special(self) -> Option<SpecialKind> {
        match self {
            Self::Flame => Some(SpecialKind::Flame),
            Self::Lightning => Some(SpecialKind::Lightning),
            Self::Five => None,
        }
    }

    fn length(self) -> i32 {
        if self == Self::Five { 5 } else { 3 }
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
}

impl Sim {
    /// Recolour a few gems to prepare `setup`, and return the swap that uses it. Does nothing
    /// unless the board is settled.
    pub fn prepare(&mut self, setup: Setup) -> Option<Swap> {
        if !self.is_settled() {
            return None;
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
            .all(|swap| after.contains(swap))
    }

    /// The swaps that match a special gem, or five gems.
    fn worthwhile(&self, colors: &Colors) -> Vec<Swap> {
        let mut moves = moves_in(colors);
        moves.retain(|&swap| {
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
            match_groups(&swapped(*colors, swap))
                .iter()
                .any(|(_, cells)| cells.len() >= 5 || cells.iter().any(|&p| is_special(p)))
        });
        moves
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
        plan.swap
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
    let length = setup.length();
    for to in positions() {
        for (row, col) in [(0, 1), (1, 0)] {
            for before in 0..length {
                let line: Option<Vec<Pos>> = (0..length)
                    .map(|i| to.offset(row * (i - before), col * (i - before)))
                    .collect();
                let Some(line) = line else { continue };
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
    }
    plans
}
