//! The list of the ways to play, and how the simulation reaches the rules of the one that is played.

use super::{
    ModeRules, Stage, SwapOutcome,
    alchemy::Alchemy,
    blitz::{BLITZ_TIME, Blitz},
    classic::Classic,
    poker::Poker,
    stratamax::Stratamax,
    timed::Timed,
};
use crate::sim::{Event, Sim, saving::SavedRules};

/// A way to play, as chosen in the main menu.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Variant {
    /// Goes on through the levels until there is no move left.
    Classic,
    /// The levels of classic, with moves that are paid from a bank of gems, until that is empty.
    Stratamax,
    /// The best hands of five cards, one for each swap, until a skull ends it.
    Poker,
    /// As many points as possible in a minute, with a multiplier for making no mistakes.
    Blitz,
    /// Blitz, but turning the whole board to gold earns more time and a higher multiplier.
    Alchemy,
}

impl Variant {
    pub const ALL: [Self; 5] = [
        Self::Classic,
        Self::Stratamax,
        Self::Poker,
        Self::Blitz,
        Self::Alchemy,
    ];
}

/// A way to play, with the state that only it needs.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(in crate::sim) enum Rules {
    Classic(Classic),
    Stratamax(Stratamax),
    Poker(Poker),
    Blitz(Blitz),
    Alchemy(Alchemy),
}

impl Rules {
    pub(in crate::sim) fn new(variant: Variant) -> Self {
        match variant {
            Variant::Classic => Self::Classic(Classic::new(1, 0)),
            Variant::Stratamax => Self::Stratamax(Stratamax::new()),
            Variant::Poker => Self::Poker(Poker::default()),
            Variant::Blitz => Self::Blitz(Blitz::new()),
            Variant::Alchemy => Self::Alchemy(Alchemy::new()),
        }
    }

    /// Go on with a saved game.
    pub(in crate::sim) fn restore(saved: &SavedRules) -> Self {
        match saved {
            SavedRules::Classic { level, progress } => {
                Self::Classic(Classic::new(*level, *progress))
            }
            SavedRules::Stratamax {
                level,
                progress,
                bank,
                peak,
            } => Self::Stratamax(Stratamax::restore(*level, *progress, *bank, *peak)),
            SavedRules::Poker(poker) => Self::Poker(*poker),
            SavedRules::Timed {
                time_left,
                speed,
                alchemy,
                combo,
            } => {
                let timed = |full| Timed::restore(*time_left, full, *speed);
                match alchemy {
                    None => Self::Blitz(Blitz {
                        timed: timed(BLITZ_TIME),
                        // Games from before there was one start at x1.
                        combo: combo.unwrap_or_default(),
                    }),
                    Some(alchemy) => {
                        Self::Alchemy(Alchemy::restore(timed(alchemy.full_time), alchemy))
                    }
                }
            }
        }
    }

    pub(in crate::sim) fn variant(&self) -> Variant {
        match self {
            Self::Classic(_) => Variant::Classic,
            Self::Stratamax(_) => Variant::Stratamax,
            Self::Poker(_) => Variant::Poker,
            Self::Blitz(_) => Variant::Blitz,
            Self::Alchemy(_) => Variant::Alchemy,
        }
    }

    pub(in crate::sim) fn time_left(&self) -> Option<u32> {
        self.mode().timed().map(Timed::time_left)
    }

    pub(in crate::sim) fn mode(&self) -> &dyn ModeRules {
        match self {
            Self::Classic(classic) => classic,
            Self::Stratamax(stratamax) => stratamax,
            Self::Poker(poker) => poker,
            Self::Blitz(blitz) => blitz,
            Self::Alchemy(alchemy) => alchemy,
        }
    }

    pub(in crate::sim) fn mode_mut(&mut self) -> &mut dyn ModeRules {
        match self {
            Self::Classic(classic) => classic,
            Self::Stratamax(stratamax) => stratamax,
            Self::Poker(poker) => poker,
            Self::Blitz(blitz) => blitz,
            Self::Alchemy(alchemy) => alchemy,
        }
    }
}

impl Sim {
    pub fn variant(&self) -> Variant {
        self.rules.variant()
    }

    pub fn stage(&self) -> Stage {
        self.rules.mode().stage()
    }

    /// Whether the player may swap gems.
    pub fn accepts_moves(&self) -> bool {
        self.stage() == Stage::Playing
    }

    /// What all points are multiplied by, from 1. Only in blitz and alchemy blitz.
    pub fn multiplier(&self) -> Option<u32> {
        self.rules.mode().multiplier()
    }

    /// Whether a good move earns an offer to watch it again. Otherwise the best one comes with the result.
    pub fn offers_replays(&self) -> bool {
        self.rules.mode().offers_replays()
    }

    /// The phase of a tick for the rules that are not shared. `events` has all that has happened on
    /// this tick, and takes what these rules add.
    pub(in crate::sim) fn step_mode(&mut self, events: &mut Vec<Event>) {
        let mode = self.rules.mode_mut();
        mode.step(&mut self.board, events);
        if !mode.ends_without_moves() && mode.stage() != Stage::Ending && self.board.lacks_moves() {
            self.board.draw_board();
            events.push(Event::Shuffled);
        }
    }

    /// Tell the rules that are not shared what swaps have done on this tick.
    pub(in crate::sim) fn report_swaps(&mut self, swaps: &[SwapOutcome], events: &mut Vec<Event>) {
        let mode = self.rules.mode_mut();
        mode.after_swaps(&mut self.board, swaps, events);
    }
}
