//! Places on the board, and swaps between them.

use crate::sim::SIZE;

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
    pub(in crate::sim) fn distance(self, other: Pos) -> usize {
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

/// A swap of two adjacent gems. The only input the simulation takes, but for
/// [`Setup`](crate::sim::Setup) in debug mode.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Swap {
    /// The gem the player picked up.
    pub from: Pos,
    pub to: Pos,
}

/// Every place on the board, row by row.
pub fn positions() -> impl Iterator<Item = Pos> {
    (0..SIZE).flat_map(|row| (0..SIZE).map(move |col| Pos::new(row, col)))
}
