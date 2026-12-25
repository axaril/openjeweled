//! Swaps and twists: which can be made, and carrying them out.

use super::{
    ActiveMove, Cause, Event, Gem, GemState, Move, Moves, Pos, Sim, Swap, Twist,
    gem::SWAP_TICKS,
    matching::{makes_match, moves_in},
    positions,
};

impl Sim {
    pub fn can_play(&self, play: impl Into<Move>) -> bool {
        let play = play.into();
        let is_allowed = match (self.moves(), play) {
            (Moves::Swaps, Move::Swap(Swap { from, to })) => from.adjacent(to),
            (Moves::Twists, Move::Twist(Twist { corner, clockwise })) => {
                Twist::at(corner, clockwise).is_some()
            }
            _ => false,
        };
        self.accepts_moves() && is_allowed && play.cells().all(|p| self.is_ready(p))
    }

    /// Moves that would match right now, using only gems at rest.
    pub fn available_moves(&self) -> Vec<Move> {
        if !self.accepts_moves() {
            return Vec::new();
        }
        let mut moves = moves_in(&self.colors_where(|p| self.is_ready(p)), self.moves());
        moves.extend(self.hypercube_moves());
        moves
    }

    /// A hypercube can be swapped with any gem beside it, or twisted with any three around it.
    fn hypercube_moves(&self) -> Vec<Move> {
        let mut moves: Vec<Move> = match self.moves() {
            Moves::Swaps => self
                .gems()
                .filter(|(_, gem)| gem.is_hypercube())
                .flat_map(|(from, _)| from.neighbors().map(move |to| Swap { from, to }.into()))
                .collect(),
            Moves::Twists => Moves::Twists
                .all()
                .filter(|&play| self.hypercube_swap(play).is_some())
                .collect(),
        };
        moves.retain(|&play| self.can_play(play));
        moves
    }

    /// The swap that a move amounts to if there is a hypercube in it: with the gem whose place it would
    /// take. Of several in a twist, that is one which would take the place of another, if it can be.
    fn hypercube_swap(&self, play: Move) -> Option<Swap> {
        let is_cube = |p: &Pos| self.gem(*p).is_some_and(Gem::is_hypercube);
        if let Move::Swap(swap) = play {
            return play.cells().any(|p| is_cube(&p)).then_some(swap);
        }
        let from = play
            .cells()
            .filter(is_cube)
            .max_by_key(|&p| is_cube(&play.target(p)))?;
        Some(Swap {
            from,
            to: play.target(from),
        })
    }

    /// One of the [`available_moves`](Self::available_moves), which differs from moment to moment.
    pub fn suggest_move(&self) -> Option<Move> {
        let moves = self.available_moves();
        moves.get(self.tick as usize % moves.len().max(1)).copied()
    }

    /// Start a move. Returns false, changing nothing, unless this way to play has such moves, all
    /// gems in it are at rest and not in a match already, and there is time left.
    pub fn play(&mut self, play: impl Into<Move>) -> bool {
        let play = play.into();
        if !self.can_play(play) {
            return false;
        }
        let cause = Cause {
            move_id: self.next_move,
            depth: 0,
        };
        self.next_move += 1;
        self.active.push(ActiveMove::new(cause.move_id));
        match self.hypercube_swap(play) {
            Some(swap) => {
                self.trigger_hypercube(swap, cause);
            }
            None => self.begin_move(play, cause, false),
        }
        true
    }

    fn begin_move(&mut self, play: Move, cause: Cause, returning: bool) {
        for p in play.cells() {
            if let Some(gem) = self.gem_mut(p) {
                gem.cause = Some(cause);
                gem.state = GemState::Swapping {
                    play,
                    ticks: 0.0,
                    returning,
                };
            }
        }
    }

    /// Move the swaps and twists along, and note the cells of those that complete on this tick.
    pub(super) fn advance_swaps(&mut self, events: &mut Vec<Event>) {
        let mut done = Vec::new();
        let rate = self.animation_rate();
        for p in positions() {
            if let Some(gem) = self.gem_mut(p)
                && let GemState::Swapping {
                    play,
                    ticks,
                    returning,
                } = &mut gem.state
            {
                *ticks += rate;
                // Each move is seen from all of its cells; handle it from the first.
                let is_first = || play.cells().all(|q| (p.row, p.col) <= (q.row, q.col));
                if *ticks >= SWAP_TICKS as f32 && is_first() {
                    done.push((*play, *returning));
                }
            }
        }

        for (play, returning) in done {
            self.exchange(play);
            if !returning && self.is_move_wasted(play) {
                if let Some(cause) = play.cells().find_map(|p| self.gem(p)?.cause) {
                    self.begin_move(play, cause, true);
                }
                events.push(Event::SwapRejected);
            } else {
                self.swapped.extend(play.cells());
            }
        }
    }

    /// Take the gems of a move to their new cells, and put them at rest. Doing it again takes swapped
    /// gems back.
    fn exchange(&mut self, play: Move) {
        let before = self.cells;
        for p in play.cells() {
            let source = play.source(p);
            self.cells[p.row][p.col] = before[source.row][source.col];
            if let Some(gem) = self.gem_mut(p) {
                gem.y = p.row as f32;
                gem.vy = 0.0;
                gem.state = GemState::Free;
            }
        }
    }

    /// Whether the gems that have just traded places must go back, as they made no match.
    /// Judged against the board as it is now, not as it was when the move began.
    fn is_move_wasted(&self, play: Move) -> bool {
        // A twist stays as it is.
        if let Move::Twist(_) = play {
            return false;
        }
        // One interrupted by an explosion has nothing to go back to.
        if play
            .cells()
            .any(|p| self.gem(p).is_some_and(Gem::is_doomed))
        {
            return false;
        }
        let colors = self.colors_at_rest();
        !play.cells().any(|p| makes_match(&colors, p))
    }
}
