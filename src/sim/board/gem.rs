//! A gem, and what the cells of the board hold.

use crate::sim::{Blasted, Cause, EVERY_COLOR, Leap, MoveId, Pos, SpecialKind};

/// How long a swap takes.
pub(in crate::sim) const SWAP_TICKS: u32 = 24;
/// How long a gem takes to vanish. Until then it holds up the gems above it.
pub(in crate::sim) const CLEAR_TICKS: u32 = 30;
/// How much of that a matched gem swells for, before it shrinks.
pub const SWELL: f32 = 0.25;
/// How long one that a flame gem destroys stays, instead. The fire needs that long to cover it.
pub(in crate::sim) const BURN_TICKS: u32 = 24;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum GemState {
    /// At rest, or falling if `y` is still above its row.
    Free,
    /// Trading places with the gem at `with`.
    Swapping {
        with: Pos,
        /// Not a whole number if it goes quicker than usual.
        ticks: f32,
        returning: bool,
    },
    Clearing {
        /// Not a whole number if it goes quicker than usual.
        ticks: f32,
        cause: Cause,
        ending: Ending,
    },
}

/// How a gem vanishes.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ending {
    /// It was matched. It swells, then shrinks.
    Shrinks,
    /// Looks the same, but it was destroyed by lightning or a hypercube, or went off. The ignition
    /// meter does not make this quicker.
    Breaks,
    /// A flame gem destroys it, and it goes up in the fire.
    Burns,
    /// It is pulled into the special gem with this id, which its match has earned.
    Joins(u32),
}

impl Ending {
    /// How far the clearing gets in a tick that starts at `ticks`, if animations are `rate` times as
    /// quick as usual. That goes for the pull into a special gem and for the swell, but not for
    /// the shrinking after it.
    pub(in crate::sim) fn advance(self, ticks: f32, rate: f32) -> f32 {
        match self {
            Ending::Joins(_) => rate,
            Ending::Shrinks => {
                let swell = (SWELL * CLEAR_TICKS as f32 - ticks).max(0.0);
                // The swell may end within this tick.
                let share = (swell / rate).min(1.0);
                share * rate + (1.0 - share)
            }
            Ending::Breaks | Ending::Burns => 1.0,
        }
    }
}

impl GemState {
    /// That of a gem that starts to vanish because of an explosion.
    pub(in crate::sim) fn clearing(cause: Cause) -> Self {
        Self::Clearing {
            ticks: 0.0,
            cause,
            ending: Ending::Breaks,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Gem {
    pub id: u32,
    /// For a hypercube it means nothing until it is set off. Then it is that of the gems it
    /// destroys, or [`EVERY_COLOR`].
    pub color: usize,
    /// Vertical position in rows. A gem owns the cell it is falling to, so `y <= row`.
    pub y: f32,
    /// Falling speed in rows per second.
    pub(in crate::sim) vy: f32,
    pub state: GemState,
    pub special: Option<SpecialKind>,
    /// Burns down while the gem is free, so a gem hit in mid-swap finishes the swap first.
    pub(in crate::sim) fuse: Option<Fuse>,
    /// Ticks until it goes off in the final hurrah, see `hurrah.rs`. Only for special gems.
    pub(in crate::sim) countdown: Option<u32>,
    /// The tick from which flame gems can destroy it. Only for special gems, just after they are made.
    pub(in crate::sim) protected_until: u64,
    /// Set while the gem is being moved by a player's move, directly or by cascade.
    pub(in crate::sim) cause: Option<Cause>,
    /// The last move that has cleared it, or made it a special gem. See `Sim::credit_to`.
    pub(in crate::sim) credited_to: Option<MoveId>,
}

impl Gem {
    pub(in crate::sim) fn at_rest(&self, row: usize) -> bool {
        self.state == GemState::Free && self.fuse.is_none() && self.y == row as f32
    }

    /// Whether it is surrounded by fire. A supernova gem has the fire of a flame gem and the lightning of a
    /// lightning gem.
    pub fn burns(&self) -> bool {
        self.is_flame() || self.is_supernova()
    }

    /// Whether it is surrounded by lightning.
    pub fn sparks(&self) -> bool {
        self.is_lightning() || self.is_supernova()
    }

    pub fn is_flame(&self) -> bool {
        self.special == Some(SpecialKind::Flame)
    }

    pub fn is_lightning(&self) -> bool {
        self.special == Some(SpecialKind::Lightning)
    }

    pub fn is_supernova(&self) -> bool {
        self.special == Some(SpecialKind::Supernova)
    }

    pub fn is_hypercube(&self) -> bool {
        self.special == Some(SpecialKind::Hypercube)
    }

    /// Whether the gem has gone off, but is still there while it destroys others.
    pub fn is_spent(&self) -> bool {
        self.fuse.is_some_and(|fuse| fuse.spent)
    }

    /// Whether the gem waits to be destroyed by lightning or a hypercube. It stays where it is until then.
    pub(in crate::sim) fn is_held(&self) -> bool {
        self.fuse.is_some_and(|fuse| fuse.struck)
    }

    /// Whether the gem is being destroyed, or is about to be.
    pub(in crate::sim) fn is_doomed(&self) -> bool {
        self.fuse.is_some() || matches!(self.state, GemState::Clearing { .. })
    }

    /// Have a lightning gem or a hypercube destroy this gem after so many ticks.
    pub(in crate::sim) fn strike(&mut self, ticks: u32, cause: Cause) {
        self.vy = 0.0;
        self.fuse = Some(Fuse {
            struck: true,
            ..Fuse::new(ticks, cause)
        });
    }

    pub(in crate::sim) fn blasted(&self, col: usize) -> Blasted {
        Blasted {
            y: self.y,
            col,
            color: if self.is_hypercube() {
                EVERY_COLOR
            } else {
                self.color
            },
        }
    }

    /// Progress of the current swap or clear, 0 to 1.
    pub fn progress(&self) -> f32 {
        match self.state {
            GemState::Free => 0.0,
            GemState::Swapping { ticks, .. } => (ticks / SWAP_TICKS as f32).min(1.0),
            GemState::Clearing {
                ticks,
                ending: Ending::Burns,
                ..
            } => 1.0 - (CLEAR_TICKS as f32 - ticks) / BURN_TICKS as f32,
            GemState::Clearing { ticks, .. } => ticks / CLEAR_TICKS as f32,
        }
    }
}

/// A gem that an explosion has reached but not yet destroyed.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(in crate::sim) struct Fuse {
    pub(in crate::sim) ticks: u32,
    pub(in crate::sim) cause: Cause,
    /// Whether it was lit by a lightning gem or a hypercube.
    pub(in crate::sim) struck: bool,
    /// Whether the gem has gone off already, if it is a special gem.
    pub(in crate::sim) spent: bool,
    /// The id of the gem that a hypercube was swapped with, if that set it off.
    pub(in crate::sim) partner: Option<u32>,
    /// The lightning of a hypercube that has yet to strike it.
    pub(in crate::sim) leap: Option<Leap>,
}

impl Fuse {
    /// That of a gem hit by a flame gem. The other fields are for lightning gems and hypercubes.
    pub(in crate::sim) fn new(ticks: u32, cause: Cause) -> Self {
        Self {
            ticks,
            cause,
            struck: false,
            spent: false,
            partner: None,
            leap: None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(in crate::sim) enum Cell {
    /// A hole remembers what made it, so that gems falling into it join the chain.
    Empty(Option<Cause>),
    Gem(Gem),
}

impl Cell {
    /// What the cell is part of: what is destroying its gem, or else what moved it.
    pub(in crate::sim) fn cause(&self) -> Option<Cause> {
        match self {
            Cell::Empty(cause) => *cause,
            Cell::Gem(gem) => match (gem.fuse, gem.state) {
                (Some(fuse), _) => Some(fuse.cause),
                (None, GemState::Clearing { cause, .. }) => Some(cause),
                (None, _) => gem.cause,
            },
        }
    }
}
