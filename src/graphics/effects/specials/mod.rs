//! Special gems being made and going off, each with a shader of its own.
//!
//! `ignite` draws the making of a flame gem, `charge` that of a lightning gem, and `unfold` that of
//! a hypercube. `blast` draws the explosion of a flame gem, `strike` a lightning gem going off, and
//! `chain` and `flare` a hypercube going off. A supernova gem goes off with `strike` and `sun`. `burst` is what they share.

use bevy::prelude::*;

pub mod blast;
pub mod burst;
pub mod chain;
pub mod charge;
pub mod flare;
pub mod ignite;
pub mod strike;
pub mod sun;
pub mod unfold;

pub fn plugin(app: &mut App) {
    app.add_plugins((
        burst::plugin,
        blast::plugin,
        ignite::plugin,
        charge::plugin,
        unfold::plugin,
        flare::plugin,
        strike::plugin,
        sun::plugin,
        chain::plugin,
    ));
}
