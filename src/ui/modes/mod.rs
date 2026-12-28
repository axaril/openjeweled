//! What only one way to play has on screen: each has a file with its score panel, whatever else it keeps track
//! of, and the values it shows. `ModeInfo` says which of the shared parts there are besides.

pub mod alchemy;
mod blitz;
pub mod classic;
pub mod poker;

use crate::{Frame, game::Game, window::layout::Headroom};
use bevy::prelude::*;

pub fn plugin(app: &mut App) {
    app.add_plugins((
        classic::plugin,
        poker::plugin,
        blitz::plugin,
        alchemy::plugin,
    ))
    .add_systems(Update, make_room.in_set(Frame::Draw));
}

/// In portrait, some have more above the board than others.
fn make_room(game: Res<Game>, mut room: ResMut<Headroom>) {
    let needed = if game.is_at_title() {
        0.0
    } else {
        game.variant().info().headroom
    };
    room.set_if_neq(Headroom(needed));
}
