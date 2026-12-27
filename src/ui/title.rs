//! The main menu: the name of the game, and what there is to play.

use super::{
    Places, When,
    name::{self, Name, NameMaterial},
    places::{Grid, STRIP_GAP},
    widgets::{Button, Note, set_text, spawn_strips},
};
use crate::{
    Frame,
    game::{Action, Game, SavedGame},
    sim::{SavedSim, TICK_HZ, Variant},
    window::layout::{Orientation, at, z},
};
use bevy::prelude::*;

const CLASSIC_KEY: &str = "Enter";

/// A new way to play gets a row here.
const ROWS: &[(&str, &str, Action)] = &[
    ("CLASSIC", CLASSIC_KEY, Action::Play(Variant::Classic)),
    ("BLITZ", "1 minute", Action::Play(Variant::Blitz)),
    ("ALCHEMY BLITZ", "2:30", Action::Play(Variant::Alchemy)),
    ("SETTINGS", "", Action::ToggleSettings),
    // A web page has nothing to quit to.
    #[cfg(not(target_arch = "wasm32"))]
    ("QUIT", "", Action::Quit),
];

/// The size of a button, before scaling.
const BUTTON: Vec2 = Vec2::new(460.0, 64.0);

/// How far things are above the middle of the view. For the menu, its top: it grows downwards.
const NAME_ABOVE: f32 = 270.0;
const MENU_ABOVE: f32 = 100.0;

impl Places {
    /// The buttons of the main menu.
    pub fn title_menu(&self) -> Grid {
        let size = BUTTON * self.scale;
        Grid {
            first: self.middle + Vec2::Y * (size.y / 2.0 - MENU_ABOVE),
            size,
            per_column: ROWS.len(),
            gap: Vec2::new(0.0, STRIP_GAP),
            scale: self.scale,
        }
    }

    /// The middle of the name in the main menu.
    pub fn title_name(&self) -> Vec2 {
        self.middle - Vec2::Y * NAME_ABOVE
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(
        Update,
        show_saved_games
            .run_if(|game: Res<Game>| game.is_at_title())
            .in_set(Frame::Draw),
    );
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<NameMaterial>>,
) {
    let name = name::build(&mut meshes, &mut materials);
    for on in Orientation::ALL {
        let places = Places::of(on);
        let shown = When::Title.on(on);
        commands.spawn((shown, Name, name.clone(), at(places.title_name(), z::HUD)));
        let menu = places.title_menu();
        spawn_strips(&mut commands, shown, ROWS, &menu);
    }
}

/// Beside each way to play, show how far the game is that it goes on with, if there is one.
fn show_saved_games(
    saved: Res<SavedGame>,
    buttons: Query<(&Button, &Children)>,
    mut notes: Query<&mut Text2d, With<Note>>,
) {
    for (button, children) in &buttons {
        let row = ROWS
            .iter()
            .find(|(_, _, action)| *action == button.action());
        let Some(&(_, usual, Action::Play(variant))) = row else {
            continue;
        };
        let content = saved.sim(variant).map_or(usual.to_string(), progress);
        for &child in children {
            if let Ok(mut note) = notes.get_mut(child) {
                set_text(&mut note, content.clone());
            }
        }
    }
}

/// The level of a saved game, or the time it has left.
fn progress(saved: &SavedSim) -> String {
    if let Some(level) = saved.level() {
        return format!("Level {level}");
    }
    let seconds = saved.time_left().unwrap_or(0).div_ceil(TICK_HZ as u32);
    format!("{}:{:02} left", seconds / 60, seconds % 60)
}
