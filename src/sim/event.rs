//! What the simulation reports: matches, explosions and finished moves, and their causes.

use super::Pos;

/// Numbers the accepted swaps of a game, from 0.
pub type MoveId = u32;

/// Which player move caused something, and how many matches deep in its chain it is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Cause {
    pub move_id: MoveId,
    pub depth: u32,
}

impl Cause {
    /// The deeper cause wins; the more recent move breaks ties.
    pub(super) fn strongest(a: Option<Cause>, b: Option<Cause>) -> Option<Cause> {
        a.into_iter().chain(b).max_by_key(|c| (c.depth, c.move_id))
    }
}

/// The special gem a match has earned.
///
/// Every match is classified and reported in [`Event::Matched`], but only flame gems are
/// created. In the other matches all the gems clear as usual.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SpecialKind {
    /// Four in a line. When matched, destroys the gems around it.
    Flame,
    /// An L, T or + shape.
    Star,
    /// Five or more in a line.
    Hypercube,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Match {
    pub cells: Vec<Pos>,
    pub color: usize,
    /// The swapped gem if there is one, otherwise the middle of the match.
    /// This is where a special gem appears.
    pub origin: Pos,
    pub special: Option<SpecialKind>,
    pub cause: Cause,
    pub points: u32,
}

/// A gem destroyed by an explosion, where it was drawn at the time.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Blasted {
    pub y: f32,
    pub col: usize,
    pub color: usize,
}

/// A flame gem going off.
#[derive(Clone, PartialEq, Debug)]
pub struct Explosion {
    /// The centre, in rows. Not a whole number if the gem was falling.
    pub y: f32,
    pub col: usize,
    /// Without the flame gem itself, or any flame gems it has set off.
    pub gems: Vec<Blasted>,
    pub cause: Cause,
    pub points: u32,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Event {
    Matched(Match),
    Exploded(Explosion),
    /// The swap made no match, and the gems are going back.
    SwapRejected,
    /// A move and all its cascades have finished.
    MoveFinished {
        move_id: MoveId,
        points: u32,
    },
    /// There were no moves left, so the board was recoloured.
    Shuffled,
}
