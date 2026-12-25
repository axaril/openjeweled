//! The ways to play, and where the rules differ between them.
//!
//! Most rules are shared. What only one way to play needs, both its state and its rules, goes in a
//! file of its own, such as `blitz.rs`. The state is a part of [`Sim`], so that replays repeat it.

use super::{
    Event, Moves, Sim,
    blitz::Blitz,
    classic::{Classic, Levels},
    twist::Twisting,
};

/// A way to play, as chosen in the main menu.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Variant {
    /// Goes on through the levels until there is no move left.
    Classic,
    /// Turn four gems at a time, whether they match or not. Has levels too, and goes on forever.
    Twist,
    /// As many points as possible in a minute.
    Blitz,
}

/// A way to play, with the state that only it needs.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Rules {
    Classic(Classic),
    Twist(Twisting),
    Blitz(Blitz),
}

impl Rules {
    pub(super) fn new(variant: Variant) -> Self {
        let levels = Levels {
            level: 1,
            progress: 0,
        };
        match variant {
            Variant::Classic => Self::Classic(Classic::new(levels)),
            Variant::Twist => Self::Twist(Twisting { levels }),
            Variant::Blitz => Self::Blitz(Blitz::new()),
        }
    }
}

impl Rules {
    pub(super) fn levels(&self) -> Option<&Levels> {
        match self {
            Self::Classic(classic) => Some(&classic.levels),
            Self::Twist(twist) => Some(&twist.levels),
            Self::Blitz(_) => None,
        }
    }

    pub(super) fn levels_mut(&mut self) -> Option<&mut Levels> {
        match self {
            Self::Classic(classic) => Some(&mut classic.levels),
            Self::Twist(twist) => Some(&mut twist.levels),
            Self::Blitz(_) => None,
        }
    }
}

impl Sim {
    pub fn variant(&self) -> Variant {
        match self.rules {
            Rules::Classic(_) => Variant::Classic,
            Rules::Twist(_) => Variant::Twist,
            Rules::Blitz(_) => Variant::Blitz,
        }
    }

    /// Which moves the player can make.
    pub(super) fn moves(&self) -> Moves {
        match self.rules {
            Rules::Classic(_) | Rules::Blitz(_) => Moves::Swaps,
            Rules::Twist(_) => Moves::Twists,
        }
    }

    /// Classic and twist have levels. The first is 1.
    pub fn level(&self) -> Option<u32> {
        self.rules.levels().map(|levels| levels.level)
    }

    /// In ticks, if there is a limit. Blazing speed may go on for a while at 0.
    pub fn time_left(&self) -> Option<u32> {
        match &self.rules {
            Rules::Classic(_) | Rules::Twist(_) => None,
            Rules::Blitz(blitz) => Some(blitz.time_left()),
        }
    }

    /// Whether the player may still move gems.
    pub fn accepts_moves(&self) -> bool {
        match &self.rules {
            Rules::Classic(classic) => !classic.is_stuck(),
            Rules::Twist(_) => true,
            Rules::Blitz(blitz) => !blitz.is_time_up(),
        }
    }

    /// The phase of a tick for the rules that are not shared. `events` has all that has happened on
    /// this tick, and takes what these rules add.
    pub(super) fn apply_variant(&mut self, events: &mut Vec<Event>) {
        match &mut self.rules {
            Rules::Twist(twist) => twist.levels.advance(),
            &mut Rules::Classic(mut classic) => {
                self.step_classic(&mut classic, events);
                self.rules = Rules::Classic(classic);
            }
            &mut Rules::Blitz(mut blitz) => {
                self.step_blitz(&mut blitz, events);
                self.rules = Rules::Blitz(blitz);
            }
        }
    }
}
