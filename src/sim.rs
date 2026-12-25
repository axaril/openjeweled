//! The game rules: a deterministic, fixed-timestep simulation with no engine types.
//!
//! The board is *live*. There is no global "resolving" phase: every gem is
//! independently idle, falling, swapping or clearing, and a move only needs its own
//! gems to be at rest.
//!
//! Everything that affects the outcome (including the RNG) lives in [`Sim`], so a clone
//! of it plus the moves (and debug setups) that followed reproduces the same game. Replays rely on this.

mod blitz;
mod classic;
mod clearing;
mod compliments;
mod event;
mod explosions;
mod falling;
mod gem;
mod generation;
mod grid;
mod hurrah;
mod leaps;
mod matching;
mod rng;
mod saving;
mod scoring;
mod setup;
mod speed;
mod swapping;
#[cfg(test)]
mod tests;
mod twist;
mod variant;
mod waiting;

pub use compliments::COMPLIMENT_TIERS;
pub use event::*;
pub use explosions::{STRIKE_CHARGE, STRIKE_STEP, strike_end, strike_reach};
pub use gem::{Ending, Gem, GemState, SWELL};
pub use grid::*;
pub use leaps::{CUBE_CHARGE, GEM_CHARGE};
pub use saving::SavedSim;
pub use setup::Setup;
pub use speed::TOP_STREAK;
pub use variant::Variant;

use explosions::Storm;
use gem::Cell;
use generation::Batch;
use matching::{Colors, has_move};
use rng::Rng;
use scoring::ActiveMove;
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

/// A game: the board, the score, and everything that decides what happens next.
#[derive(Clone, PartialEq, Debug)]
pub struct Sim {
    cells: [[Cell; SIZE]; SIZE],
    rng: Rng,
    next_gem: u32,
    next_move: MoveId,
    active: Vec<ActiveMove>,
    /// How many of the compliments count as paid already, see `compliments.rs`.
    praised: usize,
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
            praised: 0,
            hold: 0,
            is_striking: false,
            storms: Vec::new(),
            swapped: Vec::new(),
            waiting: Vec::new(),
            rules: Rules::new(variant),
            tick: 0,
            score: 0,
        };
        for Pos { row, col } in positions() {
            // Drop in from above, bottom rows first.
            let y = row as f32 - SIZE as f32 - (SIZE - row) as f32 * 0.3;
            sim.cells[row][col] = Cell::Gem(sim.new_gem(y, None));
        }
        sim.draw_board();
        sim
    }

    /// A gem without a colour of its own yet, see [`Sim::draw_colors`].
    fn new_gem(&mut self, y: f32, cause: Option<Cause>) -> Gem {
        self.next_gem += 1;
        Gem {
            id: self.next_gem,
            color: 0,
            y,
            vy: 0.0,
            state: GemState::Free,
            special: None,
            fuse: None,
            countdown: None,
            protected_until: 0,
            cause,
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

    /// Whether a lightning gem or a hypercube is going off. It is over once gems may fall again.
    pub fn is_detonating(&self) -> bool {
        self.is_striking
    }

    /// The height at which the gem at `p` is drawn, in rows. That of its cell if there is none.
    fn height_at(&self, p: Pos) -> f32 {
        self.gem(p).map_or(p.row as f32, |gem| gem.y)
    }

    /// Whether every cell holds a gem at rest.
    pub fn is_settled(&self) -> bool {
        positions().all(|p| self.is_at_rest(p))
    }

    /// Whether there is a hypercube that is not being destroyed. If so, there is always a move.
    fn has_hypercube(&self) -> bool {
        self.gems()
            .any(|(_, gem)| gem.is_hypercube() && !gem.is_doomed())
    }

    /// The moves whose cascades are still running, oldest first.
    pub fn active_moves(&self) -> impl Iterator<Item = MoveId> {
        self.active.iter().map(|m| m.id)
    }

    /// The id the next accepted move will get.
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

    /// Advance by one tick. The order of the phases is part of the rules.
    pub fn step(&mut self) -> Vec<Event> {
        let mut events = Vec::new();
        self.tick += 1;
        self.advance_clears();
        self.advance_swaps(&mut events);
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
        self.rate_moves(&mut events);
        self.apply_variant(&mut events);
        self.shuffle_if_stuck(&mut events);
        events
    }

    /// Draw new colours for every gem.
    fn draw_board(&mut self) {
        let all: Vec<Pos> = positions().collect();
        self.draw_colors(&all, Batch::Board);
    }

    /// Whether the board has come to rest without a move left.
    fn lacks_moves(&self) -> bool {
        self.is_settled()
            && !self.has_hypercube()
            && !has_move(&self.colors_at_rest(), self.moves())
    }

    /// Recolour the board if there is no move left. Not in classic, where the game is then over, nor in
    /// twist, where the player can go on without one.
    fn shuffle_if_stuck(&mut self, events: &mut Vec<Event>) {
        // Without time left, none are needed.
        if self.variant() != Variant::Blitz || !self.accepts_moves() || !self.lacks_moves() {
            return;
        }
        self.draw_board();
        events.push(Event::Shuffled);
    }
}
