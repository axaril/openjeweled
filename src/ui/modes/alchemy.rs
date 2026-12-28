//! Alchemy blitz: the score, and a panel for the multiplier with how many tiles are gold. The clock and the speed
//! bonus are on the bars along the board, see `meter.rs`, and the tiles are drawn by `graphics/board/tiles.rs`.

use super::tracker::Tracker;
use crate::{
    game::Game,
    graphics::effects::GOLDEN,
    sim::{Metal, SIZE, Variant},
    ui::{
        Places,
        kit::Painter,
        shown::When,
        status::{Field, spawn_score},
    },
};
use bevy::prelude::*;

/// The multiplier, for the result.
pub const BEST_MULTIPLIER: Field = Field::new(
    |game| game.multiplier(),
    |multiplier| format!("x{multiplier}"),
);

const TILES: usize = SIZE * SIZE;
/// Brighter than the tiles, to stand out as gold does.
const LEADEN: Color = Color::srgb(0.42, 0.47, 0.55);

/// Gold grows over the tiles that are lead at least, which are halfway there.
const GILDED: Tracker = Tracker {
    title: "TILES GILDED",
    count: |game| Some(format!("{} / {TILES}", turned(game, Metal::Gold)?)),
    layers: &[
        (|game| part_turned(game, Metal::Lead), LEADEN),
        (|game| part_turned(game, Metal::Gold), GOLDEN),
    ],
};

/// How many tiles have become this metal, or a better one since.
fn turned(game: &Game, metal: Metal) -> Option<usize> {
    game.visible_sim().tiles_turned(metal)
}

fn part_turned(game: &Game, metal: Metal) -> Option<f32> {
    Some(turned(game, metal)? as f32 / TILES as f32)
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup);
}

fn setup(mut commands: Commands) {
    for (on, places) in Places::all() {
        let when = When::Playing(Variant::Alchemy);
        let mut painter = Painter::new(&mut commands, when.on(on), places.scale);
        spawn_score(&mut painter, &places, None);
        GILDED.spawn(&mut commands, when, on, &places);
    }
}
