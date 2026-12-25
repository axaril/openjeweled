//! What changes the whole picture. `warp` bends it around explosions, and `dim` darkens it while a
//! lightning gem or a hypercube goes off. `tape` makes a replay look like an old video tape, and
//! `portal` leads from one scene to another.

use bevy::prelude::*;

pub mod dim;
pub mod portal;
pub mod tape;
pub mod warp;

pub fn plugin(app: &mut App) {
    app.add_plugins((warp::plugin, tape::plugin, portal::plugin));
}
