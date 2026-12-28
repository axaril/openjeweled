//! Swaps: which can be made, and carrying them out.

use super::{
    Board,
    gem::SWAP_TICKS,
    matching::{makes_match, moves_in},
};
use crate::sim::{Cause, Event, Gem, GemState, Pos, Sim, Swap, positions, scoring::ActiveMove};

impl Sim {
    pub fn can_swap(&self, swap: Swap) -> bool {
        self.accepts_moves()
            && swap.from.adjacent(swap.to)
            && self.is_ready(swap.from)
            && self.is_ready(swap.to)
    }

    /// Swaps that would match right now, using only gems at rest.
    pub fn available_moves(&self) -> Vec<Swap> {
        if !self.accepts_moves() {
            return Vec::new();
        }
        let mut moves = moves_in(&self.colors_where(|p| self.is_ready(p)));
        moves.extend(self.hypercube_moves());
        moves
    }

    /// A hypercube can be swapped with any gem beside it.
    fn hypercube_moves(&self) -> impl Iterator<Item = Swap> {
        self.gems()
            .filter(|(_, gem)| gem.is_hypercube())
            .flat_map(|(from, _)| from.neighbors().map(move |to| Swap { from, to }))
            .filter(|&swap| self.can_swap(swap))
    }

    /// One of the [`available_moves`](Self::available_moves), which differs from moment to moment.
    pub fn suggest_move(&self) -> Option<Swap> {
        let moves = self.available_moves();
        moves.get(self.tick as usize % moves.len().max(1)).copied()
    }

    /// Start a swap. Returns false, changing nothing, unless both gems are at rest
    /// and not in a match already, and there is time left.
    pub fn swap(&mut self, swap: Swap) -> bool {
        if !self.can_swap(swap) {
            return false;
        }
        let cause = Cause {
            move_id: self.next_move,
            depth: 0,
        };
        self.next_move += 1;
        let was_good = self.would_match(swap);
        self.active.push(ActiveMove {
            was_good,
            ..ActiveMove::new(cause.move_id)
        });
        if !self.trigger_hypercube(swap, cause) {
            self.begin_swap(swap, cause, false);
        }
        true
    }
}

impl Board {
    fn begin_swap(&mut self, swap: Swap, cause: Cause, returning: bool) {
        for (p, with) in [(swap.from, swap.to), (swap.to, swap.from)] {
            if let Some(gem) = self.gem_mut(p) {
                gem.cause = Some(cause);
                gem.state = GemState::Swapping {
                    with,
                    ticks: 0.0,
                    returning,
                };
            }
        }
    }

    /// Move the swaps along, at `rate` times the usual speed, and note the cells of those that complete on this tick.
    pub(in crate::sim) fn advance_swaps(&mut self, rate: f32, events: &mut Vec<Event>) {
        let mut done = Vec::new();
        for p in positions() {
            if let Some(gem) = self.gem_mut(p)
                && let GemState::Swapping {
                    with,
                    ticks,
                    returning,
                } = &mut gem.state
            {
                *ticks += rate;
                // Each pair is seen twice; handle it from its first cell.
                if *ticks >= SWAP_TICKS as f32 && (p.row, p.col) < (with.row, with.col) {
                    done.push((p, *with, *returning));
                }
            }
        }

        for (a, b, returning) in done {
            self.exchange(a, b);
            if !returning && self.is_swap_wasted(a, b) {
                let cause = self.gem(a).and_then(|gem| gem.cause);
                if let Some(cause) = cause {
                    self.begin_swap(Swap { from: a, to: b }, cause, true);
                }
                let id = cause.map(|cause| cause.move_id);
                events.push(Event::SwapRejected {
                    was_spoiled: self.active.iter().any(|m| Some(m.id) == id && m.was_good),
                });
            } else {
                self.swapped.extend([a, b]);
            }
        }
    }

    /// Trade the contents of two cells, and put both gems at rest.
    fn exchange(&mut self, a: Pos, b: Pos) {
        let (cell_a, cell_b) = (self.cells[a.row][a.col], self.cells[b.row][b.col]);
        self.cells[a.row][a.col] = cell_b;
        self.cells[b.row][b.col] = cell_a;
        for p in [a, b] {
            if let Some(gem) = self.gem_mut(p) {
                gem.y = p.row as f32;
                gem.vy = 0.0;
                gem.state = GemState::Free;
            }
        }
    }

    /// Whether this swap would make a match if nothing else changed until it completes.
    fn would_match(&self, Swap { from, to }: Swap) -> bool {
        let mut colors = self.colors_at_rest();
        let color = colors[from.row][from.col];
        colors[from.row][from.col] = colors[to.row][to.col];
        colors[to.row][to.col] = color;
        makes_match(&colors, from) || makes_match(&colors, to)
    }

    /// Whether the gems that have just traded places must go back, as they made no match.
    /// Judged against the board as it is now, not as it was when the swap began.
    fn is_swap_wasted(&self, a: Pos, b: Pos) -> bool {
        // A swap interrupted by an explosion has nothing to go back to.
        if [a, b]
            .iter()
            .any(|&p| self.gem(p).is_some_and(Gem::is_doomed))
        {
            return false;
        }
        let colors = self.colors_at_rest();
        !makes_match(&colors, a) && !makes_match(&colors, b)
    }
}
