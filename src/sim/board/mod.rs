//! The board and what happens on it in every way to play. It knows nothing of the rules that differ, and is
//! told what depends on them. `grid` has the places and `gem` what is in
//! them. `swapping` moves gems, `matching` finds matches, `waiting` puts some off, and `clearing`
//! takes them away. Then gems fall (`falling`), and `generation` colours the new ones. `shuffle` moves
//! them all between two levels of classic.

mod clearing;
mod falling;
pub(super) mod gem;
pub(super) mod generation;
pub(super) mod grid;
pub(super) mod matching;
mod shuffle;
mod swapping;
mod waiting;

use super::{
    Cause, Gem, GemState, MoveId, Pos, Rng, SIZE, Stats, positions, scoring::ActiveMove,
    specials::explosions::Storm,
};
use gem::Cell;
use generation::Batch;
use matching::{Colors, has_move};

/// All there is to a game but the rules of its way to play: the gems, the moves under way, the score, and
/// where the random numbers have got to.
#[derive(Clone, PartialEq, Debug)]
pub struct Board {
    pub(in crate::sim) cells: [[Cell; SIZE]; SIZE],
    pub(in crate::sim) rng: Rng,
    pub(in crate::sim) next_gem: u32,
    pub(in crate::sim) next_move: MoveId,
    pub(in crate::sim) active: Vec<ActiveMove>,
    /// How many of the compliments count as paid already, see `compliments.rs`.
    pub(in crate::sim) praised: usize,
    /// Ticks until gems may start to fall again, after a lightning gem or a hypercube has gone off,
    /// or a flame gem that set off another special gem.
    pub(in crate::sim) hold: u32,
    /// Whether that is for a lightning gem or a hypercube.
    pub(in crate::sim) is_striking: bool,
    /// The lightning gems that are going off, oldest first.
    pub(in crate::sim) storms: Vec<Storm>,
    /// The cells whose swap completed on this tick, or whose match has been waiting since.
    pub(in crate::sim) swapped: Vec<Pos>,
    /// The cells of the matches that wait for more gems to land. See `waiting.rs`.
    pub(in crate::sim) waiting: Vec<Pos>,
    pub(in crate::sim) stats: Stats,
    pub tick: u64,
    pub score: u32,
}

impl Board {
    pub(in crate::sim) fn new(seed: u64) -> Self {
        let mut board = Self {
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
            stats: Stats::default(),
            tick: 0,
            score: 0,
        };
        for Pos { row, col } in positions() {
            // Drop in from above, bottom rows first.
            let y = row as f32 - SIZE as f32 - (SIZE - row) as f32 * 0.3;
            board.cells[row][col] = Cell::Gem(board.new_gem(y, None));
        }
        board.draw_board();
        board
    }

    /// A gem without a colour of its own yet, see [`Board::draw_colors`].
    pub(in crate::sim) fn new_gem(&mut self, y: f32, cause: Option<Cause>) -> Gem {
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
            credited_to: None,
        }
    }

    pub fn gem(&self, p: Pos) -> Option<&Gem> {
        match &self.cells[p.row][p.col] {
            Cell::Gem(gem) => Some(gem),
            Cell::Empty(_) => None,
        }
    }

    pub(in crate::sim) fn gem_mut(&mut self, p: Pos) -> Option<&mut Gem> {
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
    pub(in crate::sim) fn is_ready(&self, p: Pos) -> bool {
        self.is_at_rest(p) && !self.waiting.contains(&p)
    }

    /// Whether a lightning gem or a hypercube is going off. It is over once gems may fall again.
    pub fn is_detonating(&self) -> bool {
        self.is_striking
    }

    /// The height at which the gem at `p` is drawn, in rows. That of its cell if there is none.
    pub(in crate::sim) fn height_at(&self, p: Pos) -> f32 {
        self.gem(p).map_or(p.row as f32, |gem| gem.y)
    }

    /// Whether every cell holds a gem at rest.
    pub fn is_settled(&self) -> bool {
        positions().all(|p| self.is_at_rest(p))
    }

    /// Whether there is a hypercube that is not being destroyed. If so, there is always a move.
    pub(in crate::sim) fn has_hypercube(&self) -> bool {
        self.gems()
            .any(|(_, gem)| gem.is_hypercube() && !gem.is_doomed())
    }

    /// The moves whose cascades are still running, oldest first.
    pub fn active_moves(&self) -> impl Iterator<Item = MoveId> {
        self.active.iter().map(|m| m.id)
    }

    /// The id the next accepted swap will get.
    pub fn next_move_id(&self) -> MoveId {
        self.next_move
    }

    /// The colours that can match right now.
    pub(in crate::sim) fn colors_at_rest(&self) -> Colors {
        self.colors_where(|p| self.is_at_rest(p))
    }

    /// Leaves out the hypercubes, which match nothing.
    pub(in crate::sim) fn colors_where(&self, include: impl Fn(Pos) -> bool) -> Colors {
        let mut colors = [[None; SIZE]; SIZE];
        for (p, gem) in self.gems() {
            if include(p) && !gem.is_hypercube() {
                colors[p.row][p.col] = Some(gem.color);
            }
        }
        colors
    }

    /// Draw new colours for every gem.
    pub(in crate::sim) fn draw_board(&mut self) {
        let all: Vec<Pos> = positions().collect();
        self.draw_colors(&all, Batch::Board);
    }

    /// Whether the board has come to rest without a move left.
    pub(in crate::sim) fn lacks_moves(&self) -> bool {
        self.is_settled() && !self.has_hypercube() && !has_move(&self.colors_at_rest())
    }
}
