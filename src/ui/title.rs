//! The main menu: the name of the game, and what there is to play.

use super::{
    Places, When,
    name::{self, Name, NameMaterial},
    places::{Grid, STRIP_GAP},
    spawn_dialog,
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
    ("CLASSIC", CLASSIC_KEY, Action::Choose(Variant::Classic)),
    ("BLITZ", "1 minute", Action::Choose(Variant::Blitz)),
    ("ALCHEMY", "2:30", Action::Choose(Variant::Alchemy)),
    ("SETTINGS", "", Action::ToggleSettings),
    // A web page has nothing to quit to.
    #[cfg(not(target_arch = "wasm32"))]
    ("QUIT", "", Action::Quit),
];

/// How many buttons there are to choose from if there is a saved game.
pub(super) const CHOICES: usize = 3;

/// Those buttons. How far the saved game is gets shown beside the first.
fn choices(variant: Variant) -> [(&'static str, &'static str, Action); CHOICES] {
    [
        ("CONTINUE", "", Action::Play(variant)),
        ("NEW GAME", "", Action::StartOver(variant)),
        ("BACK", "Esc", Action::CancelChoice),
    ]
}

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
        for &(label, _, action) in ROWS {
            if let Action::Choose(variant) = action {
                let shown = When::Choice(variant).on(on);
                let (rows, z) = (choices(variant), z::DIALOG + 2.0);
                spawn_dialog(&mut commands, shown, label, &rows, &places.choice(), z);
            }
        }
    }
}

/// Beside the button to continue, show how far the saved game is.
fn show_saved_games(
    saved: Res<SavedGame>,
    buttons: Query<(&Button, &Children)>,
    mut notes: Query<&mut Text2d, With<Note>>,
) {
    for (button, children) in &buttons {
        let Action::Play(variant) = button.action() else {
            continue;
        };
        let content = saved.sim(variant).map(progress).unwrap_or_default();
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
