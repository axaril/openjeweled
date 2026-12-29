//! What the simulation reports: matches, explosions and finished moves, and their causes.

use super::{CUBE_CHARGE, EVERY_COLOR, GEM_CHARGE, Pos, Rank};
use serde::{Deserialize, Serialize};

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

/// A kind of special gem.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum SpecialKind {
    /// Four in a line. When matched, destroys the gems around it.
    Flame,
    /// An L, T or + shape. When matched, destroys the gems in its row and column.
    Lightning,
    /// Five in a line. It has no colour and matches nothing. When swapped with a gem,
    /// it stays where it is and destroys all gems of that colour; with another hypercube, the whole board.
    Hypercube,
    /// Six or more in a line. When matched, destroys the gems in three rows and three columns: its own,
    /// and those on either side.
    Supernova,
}

/// A special gem that a match has earned, and the cell where it appears.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Earned {
    pub kind: SpecialKind,
    pub at: Pos,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Match {
    pub cells: Vec<Pos>,
    pub color: usize,
    /// The swapped gem if there is one, otherwise where its lines cross, or its middle.
    /// This is where the first special gem appears.
    pub origin: Pos,
    /// More than one if an L, T or + has a line of four or more: the lightning gem comes first,
    /// then one for each such line.
    pub specials: Vec<Earned>,
    pub cause: Cause,
    pub points: u32,
}

impl Match {
    // Only the demo needs it.
    #[cfg_attr(any(not(debug_assertions), target_arch = "wasm32"), allow(dead_code))]
    pub fn earns(&self, kind: SpecialKind) -> bool {
        self.specials.iter().any(|earned| earned.kind == kind)
    }
}

/// A gem destroyed by an explosion, where it was drawn at the time.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Blasted {
    pub y: f32,
    pub col: usize,
    /// [`EVERY_COLOR`] for a hypercube.
    pub color: usize,
}

impl Blasted {
    /// How long it takes from being struck by the lightning of a hypercube until it breaks, in ticks.
    pub fn charge(&self) -> u32 {
        if self.color == EVERY_COLOR {
            CUBE_CHARGE
        } else {
            GEM_CHARGE
        }
    }
}

/// The lightning of a hypercube leaping to a gem.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Leap {
    /// Where it comes from, a `y` and a column: the hypercube, or a gem struck before.
    pub from: (f32, usize),
    pub to: Blasted,
    /// Whether the hypercube destroys the whole board.
    pub is_all: bool,
}

impl Leap {
    pub fn charge(&self) -> u32 {
        self.to.charge()
    }
}

/// A special gem going off.
#[derive(Clone, PartialEq, Debug)]
pub struct Explosion {
    pub kind: SpecialKind,
    /// Of the special gem. For a hypercube, that of the gems it destroys, or
    /// [`EVERY_COLOR`].
    pub color: usize,
    /// The centre, in rows. Not a whole number if the gem was falling.
    pub y: f32,
    pub col: usize,
    /// Those destroyed at once, without any special gems it has set off. For a flame gem, that
    /// is all but itself. For a lightning gem or a hypercube it is none: an [`Event::Struck`]
    /// follows for each, and for itself.
    pub gems: Vec<Blasted>,
    /// Those that a lightning gem or a hypercube has yet to destroy, special gems included. For a
    /// hypercube, an [`Event::Leapt`] follows for each, in this order.
    pub targets: Vec<Blasted>,
    /// The gem that a hypercube was swapped with, if that set it off.
    pub swapped: Option<Blasted>,
    pub cause: Cause,
    /// For going off, and for the ordinary gems it hits, including those that lightning has yet to
    /// destroy.
    pub points: u32,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Event {
    Matched(Match),
    Exploded(Explosion),
    /// The lightning of a hypercube has struck a gem, which breaks once it has charged.
    Leapt(Leap),
    /// A lightning gem or a hypercube has destroyed this gem, which may be itself. Any other special gem goes off instead, as [`Event::Exploded`].
    Struck(Blasted),
    /// One or more gems have landed on this tick, on another gem or at the bottom.
    Landed,
    /// The swap made no match, and the gems are going back.
    SwapRejected {
        /// Whether it would have made a match when it began, but something else changed the board meanwhile.
        was_spoiled: bool,
    },
    /// A move and all its cascades have finished.
    MoveFinished {
        move_id: MoveId,
        points: u32,
    },
    /// The moves under way have become good enough for a better compliment than before.
    Praised {
        /// From 0 up to [`COMPLIMENT_TIERS`](super::COMPLIMENT_TIERS), exclusive.
        tier: usize,
        earns_replay: bool,
    },
    /// The progress for this level is made, and all has come to rest. The next one begins in
    /// a moment.
    LevelDone,
    /// There are no moves left in classic, so the game will be over in a moment.
    NoMoves,
    /// The bank of stratamax was settled without a gem left, so the game will be over in a moment.
    BankEmpty,
    /// There were no moves left, and it is not classic, so the board was recoloured.
    Shuffled,
    /// A match made quickly after others has earned points on top of its own.
    SpeedBonus {
        /// Where the swapped gem is.
        at: Pos,
        points: u32,
        /// How many in a row have earned one. The bonus stays the same from
        /// [`TOP_STREAK`](super::TOP_STREAK) on.
        streak: u32,
    },
    /// The ignition meter is full. For a while each match made by a swap explodes.
    BlazingSpeed,
    /// Enough matches have been made without a mistake in blitz, or the whole board is gold in alchemy blitz,
    /// where [`Event::BoardGilded`] follows on the same tick.
    MultiplierRaised {
        /// What all points are multiplied by from now on.
        multiplier: u32,
    },
    /// In alchemy blitz, a match or an explosion has turned these tiles, spreading from here.
    Flipped {
        from: Pos,
        /// Leaves out those that were gold already.
        tiles: Vec<Pos>,
        /// Whether any of them has become gold, rather than lead.
        makes_gold: bool,
    },
    /// The last tile, turned from here, has made the whole board gold. All tiles have started over.
    BoardGilded {
        from: Pos,
        /// How much time it has added, in ticks. Less than it earns if the clock is nearly full, and
        /// none once the time is up.
        reward: u32,
    },
    /// The fifth card of a hand of poker has been dealt.
    HandSettled {
        rank: Rank,
        /// None if it `has_skull`.
        points: u32,
        /// Whether it is covered by a skull, so that the coin will be flipped.
        has_skull: bool,
        /// How many skulls there are more than before, or fewer.
        skulls: i32,
    },
    /// The coin is flipped for a hand under a skull.
    CoinFlipped,
    /// It has come to rest. The game is over unless it is a clover.
    CoinLanded {
        is_clover: bool,
    },
    /// The opening drop is over in a game against the clock: moves can be made, and the time runs.
    Started,
    /// No more moves can be made, but what they have set off goes on, and then the special gems that
    /// are left go off.
    TimeUp,
    /// The time was up, or there were no moves left, or nothing to pay for one, and now everything has come to rest.
    GameOver,
}
