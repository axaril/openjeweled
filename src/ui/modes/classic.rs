//! Classic: the level beside the score. The bar below the board grows towards the next.

use crate::{
    sim::Variant,
    ui::{
        Places,
        kit::{INK, Painter},
        shown::When,
        status::{Badge, Field, spawn_score},
    },
};
use bevy::prelude::*;

pub const LEVEL: Field = Field::new(|game| game.level(), |level| level.to_string());

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup);
}

fn setup(mut commands: Commands) {
    for (on, places) in Places::all() {
        let shown = When::Playing(Variant::Classic).on(on);
        let badge = Badge {
            field: LEVEL,
            color: INK,
            has_cross: false,
        };
        let mut painter = Painter::new(&mut commands, shown, places.scale);
        spawn_score(&mut painter, &places, Some(badge));
    }
}
