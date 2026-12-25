//! The ways to play, and where the rules differ between them.
//!
//! Most rules are shared. What only one way to play needs, both its state and its rules, goes in a
//! file of its own, such as `blitz.rs`. The state is a part of [`Sim`], so that replays repeat it.

use super::{Event, Sim, blitz::Blitz, classic::Classic};

/// A way to play, as chosen in the main menu.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Variant {
    /// Goes on through the levels until there is no move left.
    Classic,
    /// As many points as possible in a minute.
    Blitz,
}

/// A way to play, with the state that only it needs.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Rules {
    Classic(Classic),
    Blitz(Blitz),
}

impl Rules {
    pub(super) fn new(variant: Variant) -> Self {
        match variant {
            Variant::Classic => Self::Classic(Classic::new(1, 0)),
            Variant::Blitz => Self::Blitz(Blitz::new()),
        }
    }
}

impl Sim {
    pub fn variant(&self) -> Variant {
        match self.rules {
            Rules::Classic(_) => Variant::Classic,
            Rules::Blitz(_) => Variant::Blitz,
        }
    }

    /// Only classic has levels. The first is 1.
    pub fn level(&self) -> Option<u32> {
        match &self.rules {
            Rules::Classic(classic) => Some(classic.level),
            Rules::Blitz(_) => None,
        }
    }

    /// In ticks, if there is a limit. Blazing speed may go on for a while at 0.
    pub fn time_left(&self) -> Option<u32> {
        match &self.rules {
            Rules::Classic(_) => None,
            Rules::Blitz(blitz) => Some(blitz.time_left()),
        }
    }

    /// Whether the player may still swap gems.
    pub fn accepts_moves(&self) -> bool {
        match &self.rules {
            Rules::Classic(classic) => !classic.is_stuck(),
            Rules::Blitz(blitz) => !blitz.is_time_up(),
        }
    }

    /// The phase of a tick for the rules that are not shared. `events` has all that has happened on
    /// this tick, and takes what these rules add.
    pub(super) fn apply_variant(&mut self, events: &mut Vec<Event>) {
        match self.rules {
            Rules::Classic(mut classic) => {
                self.step_classic(&mut classic, events);
                self.rules = Rules::Classic(classic);
            }
            Rules::Blitz(mut blitz) => {
                self.step_blitz(&mut blitz, events);
                self.rules = Rules::Blitz(blitz);
            }
        }
    }
}
