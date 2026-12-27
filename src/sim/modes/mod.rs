//! The ways to play, listed in `variant`, and the rules that only some of them have: `classic`,
//! `poker`, `blitz`, with its `speed` bonus and final `hurrah`, and `alchemy`.

pub(super) mod alchemy;
pub(super) mod blitz;
pub(super) mod classic;
mod hurrah;
pub(super) mod poker;
pub(super) mod speed;
pub(super) mod variant;
