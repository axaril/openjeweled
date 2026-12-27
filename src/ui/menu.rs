//! The menu, which pauses the game.

use super::{
    Places,
    kit::{Row, spawn_dialog},
    places::{DIALOG, Dialog},
    shown::When,
};
use crate::game::Action;
use bevy::prelude::*;

const ROWS: &[Row] = &[
    Row::new("RESUME", Action::Resume).note("Esc"),
    Row::new("NEW GAME", Action::NewGame),
    Row::new("MAIN MENU", Action::MainMenu),
];

impl Places {
    /// The menu, which pauses the game.
    pub fn menu(&self) -> Dialog {
        self.dialog(DIALOG, ROWS.len())
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup);
}

fn setup(mut commands: Commands) {
    for (on, places) in Places::all() {
        let shown = When::Menu.on(on);
        spawn_dialog(&mut commands, shown, "PAUSED", ROWS, &places.menu());
    }
}
