//! The board and what happens on it in every way to play. `grid` has the places and `gem` what is in
//! them. `swapping` moves gems, `matching` finds matches, `waiting` puts some off, and `clearing`
//! takes them away. Then gems fall (`falling`), and `generation` colours the new ones. `shuffle` moves
//! them all between two levels of classic.

mod clearing;
mod falling;
pub(super) mod gem;
pub(super) mod generation;
pub(super) mod grid;
pub(super) mod matching;
mod shuffle;
mod swapping;
mod waiting;
