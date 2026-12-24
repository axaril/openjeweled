//! The game rules: a deterministic, fixed-timestep simulation with no engine types.
//!
//! The board is *live*. There is no global "resolving" phase: every gem is
//! independently idle, falling, swapping or clearing, and a swap only needs its own
//! two gems to be at rest.
//!
//! Everything that affects the outcome (including the RNG) lives in [`Sim`], so a clone
//! of it plus the swaps (and debug setups) that followed reproduces the same game. Replays rely on this.

mod blitz;
mod event;
mod explosions;
mod falling;
mod gem;
mod grid;
mod leaps;
mod matching;
mod rng;
mod setup;
mod speed;
#[cfg(test)]
mod tests;
mod variant;
mod waiting;

pub use event::*;
pub use explosions::{STRIKE_CHARGE, STRIKE_STEP, strike_end, strike_reach};
pub use gem::{Gem, GemState};
pub use grid::*;
pub use leaps::{CUBE_CHARGE, GEM_CHARGE};
pub use setup::Setup;
pub use speed::TOP_STREAK;
pub use variant::Variant;

use explosions::{Detonation, Storm};
use gem::{CLEAR_TICKS, Cell, SWAP_TICKS};
use matching::{Colors, crossing, earned_specials, has_move, makes_match, match_groups, moves_in};
use rng::Rng;
use variant::Rules;

/// Rows and columns of the board.
pub const SIZE: usize = 8;
/// How many colours of gem there are. A colour is an index below this.
pub const COLORS: usize = 7;
/// Stands in for a colour where a hypercube destroys them all, and as that of its own pieces.
pub const EVERY_COLOR: usize = COLORS;
pub const TICK_HZ: f64 = 120.0;

/// How long so many ticks take.
pub const fn seconds(ticks: u32) -> f32 {
    ticks as f32 / TICK_HZ as f32
}

/// A move whose cascades are still running, and what it has scored so far.
#[derive(Clone, Copy, PartialEq, Debug)]
struct ActiveMove {
    id: MoveId,
    points: u32,
}

/// A game: the board, the score, and everything that decides what happens next.
#[derive(Clone, PartialEq, Debug)]
pub struct Sim {
    cells: [[Cell; SIZE]; SIZE],
    rng: Rng,
    next_gem: u32,
    next_move: MoveId,
    active: Vec<ActiveMove>,
    /// Ticks until gems may start to fall again, after a lightning gem or a hypercube has gone off,
    /// or a flame gem that set off another special gem.
    hold: u32,
    /// Whether that is for a lightning gem or a hypercube.
    is_striking: bool,
    /// The lightning gems that are going off, oldest first.
    storms: Vec<Storm>,
    /// The cells whose swap completed on this tick, or whose match has been waiting since.
    swapped: Vec<Pos>,
    /// The cells of the matches that wait for more gems to land. See `waiting.rs`.
    waiting: Vec<Pos>,
    /// What is special about this way to play.
    rules: Rules,
    pub tick: u64,
    pub score: u32,
}

impl Sim {
    pub fn new(seed: u64, variant: Variant) -> Self {
        let mut sim = Self {
            cells: [[Cell::Empty(None); SIZE]; SIZE],
            rng: Rng::new(seed),
            next_gem: 0,
            next_move: 0,
            active: Vec::new(),
            hold: 0,
            is_striking: false,
            storms: Vec::new(),
            swapped: Vec::new(),
            waiting: Vec::new(),
            rules: Rules::new(variant),
            tick: 0,
            score: 0,
        };
        let colors = sim.fresh_colors();
        for (row, line) in colors.iter().enumerate() {
            for (col, &color) in line.iter().enumerate() {
                // Drop in from above, bottom rows first.
                let y = row as f32 - SIZE as f32 - (SIZE - row) as f32 * 0.3;
                sim.cells[row][col] = Cell::Gem(sim.new_gem(color, y, None));
            }
        }
        sim
    }

    fn new_gem(&mut self, color: usize, y: f32, cause: Option<Cause>) -> Gem {
        self.next_gem += 1;
        Gem {
            id: self.next_gem,
            color,
            y,
            vy: 0.0,
            state: GemState::Free,
            special: None,
            fuse: None,
            protected_until: 0,
            cause,
        }
    }

    /// Random colours with no ready-made match and at least one move.
    fn fresh_colors(&mut self) -> [[usize; SIZE]; SIZE] {
        loop {
            let mut colors = [[0; SIZE]; SIZE];
            for row in 0..SIZE {
                for col in 0..SIZE {
                    colors[row][col] = loop {
                        let c = self.rng.color();
                        let across =
                            col >= 2 && colors[row][col - 1] == c && colors[row][col - 2] == c;
                        let down =
                            row >= 2 && colors[row - 1][col] == c && colors[row - 2][col] == c;
                        if !across && !down {
                            break c;
                        }
                    };
                }
            }
            if has_move(&colors.map(|line| line.map(Some))) {
                return colors;
            }
        }
    }

    pub fn gem(&self, p: Pos) -> Option<&Gem> {
        match &self.cells[p.row][p.col] {
            Cell::Gem(gem) => Some(gem),
            Cell::Empty(_) => None,
        }
    }

    fn gem_mut(&mut self, p: Pos) -> Option<&mut Gem> {
        match &mut self.cells[p.row][p.col] {
            Cell::Gem(gem) => Some(gem),
            Cell::Empty(_) => None,
        }
    }

    pub fn gems(&self) -> impl Iterator<Item = (Pos, &Gem)> {
        positions().filter_map(|p| Some((p, self.gem(p)?)))
    }

    pub fn is_at_rest(&self, p: Pos) -> bool {
        self.gem(p).is_some_and(|gem| gem.at_rest(p.row))
    }

    /// Whether the gem at `p` is at rest and not in a match that waits for more gems.
    fn is_ready(&self, p: Pos) -> bool {
        self.is_at_rest(p) && !self.waiting.contains(&p)
    }

    pub fn can_swap(&self, swap: Swap) -> bool {
        self.accepts_moves()
            && swap.from.adjacent(swap.to)
            && self.is_ready(swap.from)
            && self.is_ready(swap.to)
    }

    /// Whether a lightning gem or a hypercube is going off. It is over once gems may fall again.
    pub fn is_detonating(&self) -> bool {
        self.is_striking
    }

    /// Whether every cell holds a gem at rest.
    pub fn is_settled(&self) -> bool {
        positions().all(|p| self.is_at_rest(p))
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
            .flat_map(|(from, _)| {
                [(0, 1), (1, 0), (0, -1), (-1, 0)]
                    .into_iter()
                    .filter_map(move |(row, col)| from.offset(row, col))
                    .map(move |to| Swap { from, to })
            })
            .filter(|&swap| self.can_swap(swap))
    }

    /// Whether there is a hypercube that is not being destroyed. If so, there is always a move.
    fn has_hypercube(&self) -> bool {
        self.gems()
            .any(|(_, gem)| gem.is_hypercube() && !gem.is_doomed())
    }

    /// One of them, which differs from moment to moment.
    pub fn suggest_move(&self) -> Option<Swap> {
        let moves = self.available_moves();
        moves.get(self.tick as usize % moves.len().max(1)).copied()
    }

    /// The id the next accepted swap will get.
    pub fn next_move_id(&self) -> MoveId {
        self.next_move
    }

    /// The colours that can match right now.
    fn colors_at_rest(&self) -> Colors {
        self.colors_where(|p| self.is_at_rest(p))
    }

    /// Leaves out the hypercubes, which match nothing.
    fn colors_where(&self, include: impl Fn(Pos) -> bool) -> Colors {
        let mut colors = [[None; SIZE]; SIZE];
        for (p, gem) in self.gems() {
            if include(p) && !gem.is_hypercube() {
                colors[p.row][p.col] = Some(gem.color);
            }
        }
        colors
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
        self.active.push(ActiveMove {
            id: cause.move_id,
            points: 0,
        });
        if !self.trigger_hypercube(swap, cause) {
            self.begin_swap(swap, cause, false);
        }
        true
    }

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

    /// Advance by one tick. The order of the phases is part of the rules.
    pub fn step(&mut self) -> Vec<Event> {
        let mut events = Vec::new();
        self.tick += 1;
        self.advance_clears();
        let swapped = self.advance_swaps(&mut events);
        self.swapped.extend(swapped);
        if self.hold > 0 {
            // Only gems that are falling already go on, to the cells they own.
            self.hold -= 1;
            self.is_striking &= self.hold > 0;
        } else {
            self.apply_gravity();
            self.spawn_gems();
        }
        self.move_falling_gems(&mut events);
        self.find_matches(&mut events);
        self.finish_moves(&mut events);
        self.apply_variant(&mut events);
        self.shuffle_if_stuck(&mut events);
        events
    }

    /// Turn gems that have finished clearing into holes.
    fn advance_clears(&mut self) {
        for cell in self.cells.iter_mut().flatten() {
            if let Cell::Gem(gem) = cell
                && let GemState::Clearing { ticks, cause } = &mut gem.state
            {
                *ticks += 1;
                if *ticks >= CLEAR_TICKS {
                    *cell = Cell::Empty(Some(Cause {
                        depth: cause.depth + 1,
                        ..*cause
                    }));
                }
            }
        }
    }

    /// Returns the cells whose swap completed on this tick.
    fn advance_swaps(&mut self, events: &mut Vec<Event>) -> Vec<Pos> {
        let mut done = Vec::new();
        let rate = self.swap_rate();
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

        let mut landed = Vec::new();
        for (a, b, returning) in done {
            self.exchange(a, b);
            if !returning && self.is_swap_wasted(a, b) {
                if let Some(cause) = self.gem(a).and_then(|gem| gem.cause) {
                    self.begin_swap(Swap { from: a, to: b }, cause, true);
                }
                events.push(Event::SwapRejected);
            } else {
                landed.extend([a, b]);
            }
        }
        landed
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

    /// Clear the matches among the gems at rest, and set off the special gems that were hit.
    /// A match made by a swap may be left for later, see `waiting.rs`.
    fn find_matches(&mut self, events: &mut Vec<Event>) {
        let mut going_off = self.burn_fuses(events);
        // Special gems created on this tick, which are safe from its explosions.
        let mut created = Vec::new();
        let mut matched_cells = Vec::new();
        // The moves that made a match on this tick by their swap, and where.
        let mut quick = Vec::new();
        let mut groups = match_groups(&self.colors_at_rest());
        self.postpone_matches(&mut groups);
        for (color, cells) in groups {
            // Matches only form when a gem comes to rest, and those always carry a cause,
            // except for the opening drop, which is dealt without matches.
            let Some(cause) = self.strongest_cause(&cells) else {
                continue;
            };
            going_off.extend(cells.iter().filter_map(|&at| {
                let kind = self.gem(at)?.special?;
                Some(Detonation {
                    at,
                    kind,
                    color,
                    cause,
                    partner: None,
                })
            }));
            let swap_behind = self.swap_behind(&cells);
            let matched = self.clear_match(color, cells, cause);
            if let Some(id) = swap_behind {
                let at = matched.origin;
                quick.push((id, at));
                if self.is_blazing() && !going_off.iter().any(|other| other.at == at) {
                    // The swapped gem explodes as a flame gem does.
                    going_off.push(Detonation {
                        at,
                        kind: SpecialKind::Flame,
                        color,
                        cause,
                        partner: None,
                    });
                }
            }
            created.extend(matched.specials.iter().map(|earned| earned.at));
            matched_cells.extend_from_slice(&matched.cells);
            events.push(Event::Matched(matched));
        }
        for &detonation in &going_off {
            if detonation.kind.strikes() {
                self.is_striking = true;
                self.hold = self.hold.max(match detonation.kind {
                    // Longer if it has a lot to destroy, see `explode`.
                    SpecialKind::Hypercube => CUBE_CHARGE + CLEAR_TICKS,
                    _ => self.begin_storm(detonation.at),
                });
                self.delay_clears(&detonation, &matched_cells);
            }
            let explosion = self.explode(detonation, &created);
            events.push(Event::Exploded(explosion));
        }
        // Only now, as lightning gems that go off on the same tick may keep some of them.
        for detonation in &going_off {
            if detonation.kind == SpecialKind::Flame {
                self.vanish(detonation);
            }
        }
        // Only now, so that the match that ignites blazing speed does not explode itself.
        for (id, at) in quick {
            self.credit_speed(id, at, events);
        }
        self.swapped.retain(|p| self.waiting.contains(p));
        self.release_resting_gems();
    }

    fn strongest_cause(&self, cells: &[Pos]) -> Option<Cause> {
        cells
            .iter()
            .filter_map(|&p| self.gem(p)?.cause)
            .fold(None, |best, cause| Cause::strongest(best, Some(cause)))
    }

    /// Score a match and start clearing its gems, except those that become special gems.
    fn clear_match(&mut self, color: usize, cells: Vec<Pos>, cause: Cause) -> Match {
        let points = points_for(cells.len(), cause.depth);
        let origin = cells
            .iter()
            .copied()
            .find(|p| self.swapped.contains(p))
            .or_else(|| crossing(&cells))
            .unwrap_or(cells[cells.len() / 2]);
        let matched = Match {
            specials: earned_specials(&cells, origin),
            cells,
            color,
            origin,
            cause,
            points,
        };
        let protected_until = self.protected_until();
        for &p in &matched.cells {
            let Some(gem) = self.gem_mut(p) else { continue };
            if let Some(earned) = matched.specials.iter().find(|earned| earned.at == p) {
                // If it was a special gem already, it goes off and is made anew.
                gem.special = Some(earned.kind);
                gem.protected_until = protected_until;
            } else {
                gem.state = GemState::Clearing { ticks: 0, cause };
            }
        }
        self.award(points, cause);
        matched
    }

    /// Gems that came to rest without matching have left their chain.
    fn release_resting_gems(&mut self) {
        for p in positions() {
            if self.is_ready(p)
                && let Some(gem) = self.gem_mut(p)
            {
                gem.cause = None;
            }
        }
    }

    /// Add points to the score and to the move that earned them.
    fn award(&mut self, points: u32, cause: Cause) {
        self.score += points;
        if let Some(m) = self.active.iter_mut().find(|m| m.id == cause.move_id) {
            m.points += points;
        }
    }

    /// Report the moves that no gem or hole on the board belongs to any more.
    fn finish_moves(&mut self, events: &mut Vec<Event>) {
        if self.active.is_empty() {
            return;
        }
        let running: Vec<MoveId> = self
            .cells
            .iter()
            .flatten()
            .filter_map(Cell::cause)
            .map(|cause| cause.move_id)
            .collect();
        self.active.retain(|m| {
            let is_running = running.contains(&m.id);
            if !is_running {
                events.push(Event::MoveFinished {
                    move_id: m.id,
                    points: m.points,
                });
            }
            is_running
        });
    }

    /// Recolour the board if it has come to rest without a move left.
    fn shuffle_if_stuck(&mut self, events: &mut Vec<Event>) {
        if !self.accepts_moves() {
            // None are needed.
            return;
        }
        if !self.is_settled() || self.has_hypercube() || has_move(&self.colors_at_rest()) {
            return;
        }
        let colors = self.fresh_colors();
        for p in positions() {
            if let Some(gem) = self.gem_mut(p) {
                gem.color = colors[p.row][p.col];
            }
        }
        events.push(Event::Shuffled);
    }
}

/// 50, 100, 250, 400... for 3, 4, 5, 6... gems, multiplied by the position in the chain.
fn points_for(gems: usize, depth: u32) -> u32 {
    let base = match gems {
        0..=3 => 50,
        4 => 100,
        n => 250 + 150 * (n as u32 - 5),
    };
    base * (depth + 1)
}

/// The level reached with `score`. Each level takes 1500 points more than the last.
pub fn level_for(score: u32) -> u32 {
    (1..).find(|n| score < 750 * n * (n + 1)).unwrap_or(1)
}
