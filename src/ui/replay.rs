//! The button that offers a replay, and what is shown during one.

use super::{
    Places,
    kit::{Painter, Row},
    shown::When,
};
use crate::{game::Action, window::layout::z};
use bevy::prelude::*;

/// The depth of what says how to skip a replay: over the picture of the tape.
const SKIP: f32 = z::POPUPS + 1.5;

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup);
}

fn setup(mut commands: Commands) {
    for (on, places) in Places::all() {
        let grid = &places.replay;
        let offer = [Row::new("INSTANT REPLAY", Action::Replay)];
        Painter::new(&mut commands, When::ReplayOffered.on(on), grid.scale).strips(&offer, grid);
        // A click anywhere skips, so this is not a button.
        let skip = Row::new("CLICK TO SKIP", Action::SkipReplay);
        Painter::new(&mut commands, When::Replaying.on(on), grid.scale)
            .at_depth(SKIP)
            .caption(skip, grid);
    }
}
