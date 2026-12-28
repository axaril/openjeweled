//! Blitz: just the score. The clock and the speed bonus are on the bars along the board, see `meter.rs`.

use crate::{
    sim::Variant,
    ui::{Places, kit::Painter, shown::When, status::spawn_score},
};
use bevy::prelude::*;

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup);
}

fn setup(mut commands: Commands) {
    for (on, places) in Places::all() {
        let shown = When::Playing(Variant::Blitz).on(on);
        let mut painter = Painter::new(&mut commands, shown, places.scale);
        spawn_score(&mut painter, &places, None);
    }
}
