//! Alchemy blitz: the multiplier beside the score. The clock and the speed bonus are on the bars along the board,
//! see `meter.rs`, and the tiles are drawn by `graphics/board/tiles.rs`.

use crate::{
    graphics::effects::GOLDEN,
    sim::Variant,
    ui::{
        Places,
        kit::Painter,
        shown::When,
        status::{Badge, Field, spawn_score},
    },
};
use bevy::prelude::*;

/// Without the cross, which the font does not have.
const MULTIPLIER: Field = Field::new(
    |game| game.visible_sim().multiplier(),
    |multiplier| multiplier.to_string(),
);
/// The same for the result.
pub const BEST_MULTIPLIER: Field = Field::new(
    |game| game.multiplier(),
    |multiplier| format!("x{multiplier}"),
);

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup);
}

fn setup(mut commands: Commands) {
    for (on, places) in Places::all() {
        let shown = When::Playing(Variant::Alchemy).on(on);
        let badge = Badge {
            field: MULTIPLIER,
            color: GOLDEN,
            has_cross: true,
        };
        let mut painter = Painter::new(&mut commands, shown, places.scale);
        spawn_score(&mut painter, &places, Some(badge));
    }
}
