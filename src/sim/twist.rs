//! The rules that only twist has. The game never ends by itself: four gems can always be turned, and
//! they stay where they are even if they match nothing, so there is no need for a move that does.

use super::classic::Levels;

/// What a game of twist keeps track of besides the board.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Twisting {
    /// The same as in classic.
    pub(super) levels: Levels,
}
