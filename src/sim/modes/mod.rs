//! The ways to play, and what each has to say about its own rules.
//!
//! Most rules are shared. What only one way to play needs, both its state and its rules, goes in a file of
//! its own: `classic`, `stratamax`, `poker`, `blitz` or `alchemy`. The rest of the simulation only knows them as
//! [`ModeRules`]. `variant` lists them.
//!
//! What several of them have in common is a part that each holds, not a way to play that the others build on.
//! There are two: `timed`, a game against the clock, with its `speed` bonus and final `hurrah`, and `levels`.

pub(super) mod alchemy;
pub(super) mod blitz;
pub(super) mod classic;
pub(super) mod combo;
mod hurrah;
pub(super) mod levels;
pub(super) mod poker;
pub(super) mod speed;
pub(super) mod stratamax;
pub(super) mod timed;
pub(super) mod variant;

#[cfg(test)]
mod tests;

use super::{Event, Match, MoveId, board::Board, saving::SavedRules};
use levels::Levels;
use timed::Timed;

/// What a game is up to, whatever the way to play. Only in one of these can the player do anything, and
/// the others say what everyone else should make of that.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stage {
    /// The opening drop is not over in a game against the clock.
    Starting,
    /// Gems can be swapped.
    Playing,
    /// Something is brought to an end, and then the game goes on: a level, or a hand of poker.
    Interlude,
    /// No more moves can be made, but what they have set off goes on. Also once the game is over.
    Ending,
}

/// What a swap itself has done, apart from any cascade. One swap may do two of these at once.
pub(super) enum SwapOutcome {
    Matched {
        /// The one that swapped. The match itself may count for another that is under way.
        move_id: MoveId,
        matched: Match,
    },
    /// It has set off a hypercube, which destroys this colour, or [`EVERY_COLOR`](super::EVERY_COLOR).
    Cube { move_id: MoveId, color: usize },
}

impl SwapOutcome {
    fn move_id(&self) -> MoveId {
        match self {
            Self::Matched { move_id, .. } | Self::Cube { move_id, .. } => *move_id,
        }
    }
}

/// Where the rules differ between the ways to play. Each implements it for its own state, which is a part
/// of [`Sim`](super::Sim), so that replays repeat it. What has a default need only be there if it is different.
///
/// They only get to see the [`Board`], which knows nothing of the way to play.
pub(super) trait ModeRules {
    fn stage(&self) -> Stage;

    /// The last phase of a tick. `events` has all that has happened on it, and takes what these rules add.
    fn step(&mut self, board: &mut Board, events: &mut Vec<Event>);

    /// What is left of it to save once the board has come to rest. `Rules::restore` is the way back.
    fn saved(&self) -> SavedRules;

    /// Whether there can be such a game at rest. Asked of one that was just restored, as a file may hold
    /// anything.
    fn is_sound(&self) -> bool;

    /// What a match or an explosion scores that is worth `base` points.
    fn points(&mut self, base: u32) -> u32 {
        base
    }

    /// So many gems have been cleared, whether by a match or an explosion. Those that become special gems
    /// are among them, but none counts twice for the same move. A hypercube that is swapped is one of them.
    fn credit_gems(&mut self, _count: u32) {}

    /// Called on each tick for all that swaps have done on it, once the matches are cleared and the
    /// special gems have gone off.
    fn after_swaps(
        &mut self,
        _board: &mut Board,
        _swaps: &[SwapOutcome],
        _events: &mut Vec<Event>,
    ) {
    }

    /// Whether the gems that refill the board are drawn so that there is always a move.
    fn always_leaves_a_move(&self) -> bool {
        true
    }

    /// Whether it is up to `step` what happens on a board without a move. Otherwise that gets new colours,
    /// until the game is ending.
    fn ends_without_moves(&self) -> bool {
        false
    }

    /// Whether a good move earns an offer to watch it again. Otherwise the best one comes with the result.
    fn offers_replays(&self) -> bool {
        false
    }

    /// What all points are multiplied by, from 1, if that can change during a game and is shown.
    fn multiplier(&self) -> Option<u32> {
        None
    }

    /// The clock and the speed bonus, if it is a game against the clock.
    fn timed(&self) -> Option<&Timed> {
        None
    }

    /// The level and its progress, if there are levels.
    fn levels(&self) -> Option<&Levels> {
        None
    }

    fn levels_mut(&mut self) -> Option<&mut Levels> {
        None
    }

    /// Called once the next level has begun, if there are levels.
    fn begin_level(&mut self) {}

    /// Whether the gems trade places before the next level, if there are levels.
    fn shuffles_between_levels(&self) -> bool {
        true
    }

    #[cfg(test)]
    fn timed_mut(&mut self) -> Option<&mut Timed> {
        None
    }
}
