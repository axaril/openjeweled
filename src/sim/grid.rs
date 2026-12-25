//! Places on the board, and the moves between them: swaps, or twists of four gems.

use super::SIZE;

/// Board coordinates. Row 0 is the top.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub struct Pos {
    pub row: usize,
    pub col: usize,
}

impl Pos {
    pub const fn new(row: usize, col: usize) -> Self {
        Self { row, col }
    }

    pub fn adjacent(self, other: Pos) -> bool {
        self.distance(other) == 1
    }

    /// In steps along the rows and columns.
    pub(super) fn distance(self, other: Pos) -> usize {
        self.row.abs_diff(other.row) + self.col.abs_diff(other.col)
    }

    /// The places beside this one: right, below, left and above. Leaves out any off the board.
    pub fn neighbors(self) -> impl Iterator<Item = Pos> {
        [(0, 1), (1, 0), (0, -1), (-1, 0)]
            .into_iter()
            .filter_map(move |(row, col)| self.offset(row, col))
    }

    pub fn offset(self, row: i32, col: i32) -> Option<Pos> {
        let r = self.row as i32 + row;
        let c = self.col as i32 + col;
        let range = 0..SIZE as i32;
        (range.contains(&r) && range.contains(&c)).then(|| Pos::new(r as usize, c as usize))
    }
}

/// A swap of two adjacent gems.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Swap {
    /// The gem the player picked up.
    pub from: Pos,
    pub to: Pos,
}

/// A quarter turn, either way, of a block of 2x2 gems.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Twist {
    /// The top left of the block.
    pub corner: Pos,
    pub clockwise: bool,
}

impl Twist {
    /// None if the block would not be on the board.
    pub fn at(corner: Pos, clockwise: bool) -> Option<Self> {
        corner.offset(1, 1).map(|_| Self { corner, clockwise })
    }

    /// From the top left, in the direction of the turn, so that each gem moves to the next one.
    fn cells(self) -> [Pos; 4] {
        let Pos { row, col } = self.corner;
        let around = if self.clockwise {
            [(0, 0), (0, 1), (1, 1), (1, 0)]
        } else {
            [(0, 0), (1, 0), (1, 1), (0, 1)]
        };
        around.map(|(r, c)| Pos::new(row + r, col + c))
    }
}

/// What the player does to the board. The only input the simulation takes, but for
/// [`Setup`](super::Setup) in debug mode.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Move {
    Swap(Swap),
    Twist(Twist),
}

impl From<Swap> for Move {
    fn from(swap: Swap) -> Self {
        Self::Swap(swap)
    }
}

impl From<Twist> for Move {
    fn from(twist: Twist) -> Self {
        Self::Twist(twist)
    }
}

impl Move {
    /// The places of the gems that it moves.
    pub fn cells(self) -> impl Iterator<Item = Pos> {
        let (cells, count) = match self {
            Self::Swap(Swap { from, to }) => ([from, to, from, to], 2),
            Self::Twist(twist) => (twist.cells(), 4),
        };
        cells.into_iter().take(count)
    }

    /// Where the gem at `p` goes. It stays there if this does not move it.
    pub fn target(self, p: Pos) -> Pos {
        self.step_from(p, 1)
    }

    /// Where the gem comes from that ends up at `p`.
    pub fn source(self, p: Pos) -> Pos {
        self.step_from(p, 3)
    }

    /// So many quarter turns from `p`. A swap goes back and forth.
    fn step_from(self, p: Pos, turns: usize) -> Pos {
        match self {
            Self::Swap(Swap { from, to }) if p == from => to,
            Self::Swap(Swap { from, to }) if p == to => from,
            Self::Swap(_) => p,
            Self::Twist(twist) => {
                let cells = twist.cells();
                let at = cells.iter().position(|&cell| cell == p);
                at.map_or(p, |i| cells[(i + turns) % 4])
            }
        }
    }
}

/// Which moves a way to play has.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Moves {
    Swaps,
    Twists,
}

impl Moves {
    /// Every one there is on the board, whether it matches or not. Each swap is there in one direction.
    pub(super) fn all(self) -> impl Iterator<Item = Move> {
        let swap = |from: Pos, to: Option<Pos>| Some(Move::Swap(Swap { from, to: to? }));
        positions()
            .flat_map(move |p| match self {
                Self::Swaps => [swap(p, p.offset(0, 1)), swap(p, p.offset(1, 0))],
                Self::Twists => {
                    [false, true].map(|clockwise| Twist::at(p, clockwise).map(Move::Twist))
                }
            })
            .flatten()
    }

    /// One that takes a gem from here to there, which must be next to each other.
    pub(super) fn carrying(self, from: Pos, to: Pos) -> Option<Move> {
        match self {
            Self::Swaps => Some(Move::Swap(Swap { from, to })),
            Self::Twists => self.all().find(|play| play.target(from) == to),
        }
    }
}

/// Every place on the board, row by row.
pub fn positions() -> impl Iterator<Item = Pos> {
    (0..SIZE).flat_map(|row| (0..SIZE).map(move |col| Pos::new(row, col)))
}
