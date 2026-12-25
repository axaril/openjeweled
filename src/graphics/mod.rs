//! What is drawn, apart from the interface: the `background`, the `board`, the `gem`s on it and the
//! `effects`. `material` is what their shaders share, and those of the interface as well.

mod background;
mod board;
pub mod effects;
pub mod gem;
pub mod material;

use bevy::prelude::*;

pub fn plugin(app: &mut App) {
    app.add_plugins((
        background::plugin,
        material::plugin,
        gem::plugin,
        board::plugin,
        effects::plugin,
    ));
}
