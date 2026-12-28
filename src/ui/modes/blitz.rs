//! Blitz: the score, and a panel for the multiplier with how many matches it takes to the next. The clock and the
//! speed bonus are on the bars along the board, see `meter.rs`.

use super::tracker::Tracker;
use crate::{
    graphics::effects::GOLDEN,
    sim::Variant,
    ui::{Places, kit::Painter, shown::When, status::spawn_score},
};
use bevy::prelude::*;

const COMBO: Tracker = Tracker {
    title: "MULTIPLIER",
    count: |game| {
        let (matches, goal) = game.visible_sim().combo_progress()?;
        Some(format!("{matches} / {goal} MATCHES"))
    },
    layers: &[(
        |game| {
            let (matches, goal) = game.visible_sim().combo_progress()?;
            Some(matches as f32 / goal as f32)
        },
        GOLDEN,
    )],
};

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup);
}

fn setup(mut commands: Commands) {
    for (on, places) in Places::all() {
        let when = When::Playing(Variant::Blitz);
        let mut painter = Painter::new(&mut commands, when.on(on), places.scale);
        spawn_score(&mut painter, &places, None);
        COMBO.spawn(&mut commands, when, on, &places);
    }
}
