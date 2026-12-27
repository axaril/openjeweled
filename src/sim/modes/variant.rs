//! The ways to play, and where the rules differ between them.
//!
//! Most rules are shared. What only one way to play needs, both its state and its rules, goes in a
//! file of its own, such as `blitz.rs`. The state is a part of [`Sim`], so that replays repeat it.

use super::{
    alchemy::{ALCHEMY_TIME, Alchemy},
    blitz::{BLITZ_TIME, Blitz},
    classic::Classic,
    poker::Poker,
};
use crate::sim::{Event, Metal, Pos, Sim};

/// A way to play, as chosen in the main menu.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Variant {
    /// Goes on through the levels until there is no move left.
    Classic,
    /// The best hands of five cards, one for each swap, until a skull ends it.
    Poker,
    /// As many points as possible in a minute.
    Blitz,
    /// Blitz, but turning the whole board to gold earns more time and a higher multiplier.
    Alchemy,
}

impl Variant {
    pub const ALL: [Self; 4] = [Self::Classic, Self::Poker, Self::Blitz, Self::Alchemy];
}

/// A way to play, with the state that only it needs.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(in crate::sim) enum Rules {
    Classic(Classic),
    Poker(Poker),
    Timed {
        blitz: Blitz,
        alchemy: Option<Alchemy>,
    },
}

impl Rules {
    pub(in crate::sim) fn new(variant: Variant) -> Self {
        match variant {
            Variant::Classic => Self::Classic(Classic::new(1, 0)),
            Variant::Poker => Self::Poker(Poker::default()),
            Variant::Blitz => Self::Timed {
                blitz: Blitz::new(BLITZ_TIME),
                alchemy: None,
            },
            Variant::Alchemy => Self::Timed {
                blitz: Blitz::new(ALCHEMY_TIME),
                alchemy: Some(Alchemy::default()),
            },
        }
    }

    /// The clock and the speed bonus, if it is a game against the clock.
    pub(in crate::sim) fn blitz(&self) -> Option<&Blitz> {
        match self {
            Self::Classic(_) | Self::Poker(_) => None,
            Self::Timed { blitz, .. } => Some(blitz),
        }
    }

    pub(in crate::sim) fn blitz_mut(&mut self) -> Option<&mut Blitz> {
        match self {
            Self::Classic(_) | Self::Poker(_) => None,
            Self::Timed { blitz, .. } => Some(blitz),
        }
    }
}

impl Sim {
    pub fn variant(&self) -> Variant {
        match self.rules {
            Rules::Classic(_) => Variant::Classic,
            Rules::Poker(_) => Variant::Poker,
            Rules::Timed { alchemy: None, .. } => Variant::Blitz,
            Rules::Timed {
                alchemy: Some(_), ..
            } => Variant::Alchemy,
        }
    }

    /// Only classic has levels. The first is 1.
    pub fn level(&self) -> Option<u32> {
        match &self.rules {
            Rules::Classic(classic) => Some(classic.level),
            Rules::Poker(_) | Rules::Timed { .. } => None,
        }
    }

    fn alchemy(&self) -> Option<&Alchemy> {
        match &self.rules {
            Rules::Classic(_) | Rules::Poker(_) => None,
            Rules::Timed { alchemy, .. } => alchemy.as_ref(),
        }
    }

    /// What the tile at `p` is made of. Only alchemy blitz has tiles.
    pub fn metal(&self, p: Pos) -> Option<Metal> {
        Some(self.alchemy()?.tiles[p.row][p.col])
    }

    /// What the boards turned to gold multiply all points by, from 1. Only in alchemy blitz.
    pub fn multiplier(&self) -> Option<u32> {
        self.alchemy().map(Alchemy::multiplier)
    }

    /// In ticks, if there is a limit. Blazing speed may go on for a while at 0.
    pub fn time_left(&self) -> Option<u32> {
        self.rules.blitz().map(Blitz::time_left)
    }

    /// Whether a game against the clock has yet to start, as the opening drop is not over.
    pub fn is_starting(&self) -> bool {
        self.rules.blitz().is_some_and(|blitz| !blitz.has_started())
    }

    /// Whether the player may swap gems: not before the start, nor while a hand of poker is
    /// settled, nor once the game is ending.
    pub fn accepts_moves(&self) -> bool {
        match &self.rules {
            Rules::Classic(classic) => !classic.is_stuck() && !classic.is_done(),
            Rules::Poker(poker) => poker.accepts_moves(),
            Rules::Timed { blitz, .. } => blitz.has_started() && !blitz.is_time_up(),
        }
    }

    /// The phase of a tick for the rules that are not shared. `events` has all that has happened on
    /// this tick, and takes what these rules add.
    pub(in crate::sim) fn apply_variant(&mut self, events: &mut Vec<Event>) {
        match self.rules {
            Rules::Classic(mut classic) => {
                self.step_classic(&mut classic, events);
                self.rules = Rules::Classic(classic);
            }
            Rules::Poker(mut poker) => {
                self.step_poker(&mut poker, events);
                self.rules = Rules::Poker(poker);
                if !poker.is_lost() && self.lacks_moves() {
                    self.draw_board();
                    events.push(Event::Shuffled);
                }
            }
            Rules::Timed {
                mut blitz,
                mut alchemy,
            } => {
                // A board that was held up earns its time before the clock goes on.
                if let Some(alchemy) = &mut alchemy {
                    alchemy.apply_events(&mut blitz, self.is_matching(), events);
                }
                self.step_blitz(&mut blitz, events);
                self.rules = Rules::Timed { blitz, alchemy };
                if !blitz.is_time_up() && self.lacks_moves() {
                    self.draw_board();
                    events.push(Event::Shuffled);
                }
            }
        }
    }
}
