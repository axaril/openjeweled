//! The main menu: the name of the game, and what there is to play.

use super::{
    Places,
    kit::{Notes, Painter, Row, clock, spawn_dialog},
    name::{self, Name, NameMaterial},
    places::{DIALOG, Dialog, Grid, STRIP_GAP},
    shown::When,
};
use crate::{
    Frame,
    game::{Action, Game, SavedGame},
    sim::{SavedSim, TICK_HZ, Variant},
};
use bevy::prelude::*;

/// A new way to play gets a row here.
const ROWS: &[Row] = &[
    Row::new("CLASSIC", Action::Choose(Variant::Classic)).note("Enter"),
    Row::new("POKER", Action::Choose(Variant::Poker)).note("Hands"),
    Row::new("BLITZ", Action::Choose(Variant::Blitz)).note("1 minute"),
    Row::new("ALCHEMY", Action::Choose(Variant::Alchemy)).note("2:30"),
    Row::new("SETTINGS", Action::ToggleSettings),
    // A web page has nothing to quit to.
    #[cfg(not(target_arch = "wasm32"))]
    Row::new("QUIT", Action::Quit),
];

/// How many buttons there are to choose from if there is a saved game.
const CHOICES: usize = 3;

/// Those buttons. How far the saved game is gets shown beside the first.
fn choices(variant: Variant) -> [Row; CHOICES] {
    [
        Row::new("CONTINUE", Action::Play(variant)),
        Row::new("NEW GAME", Action::StartOver(variant)),
        Row::new("BACK", Action::CancelChoice).note("Esc"),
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

    /// The question whether to go on with a saved game, in the main menu.
    pub fn choice(&self) -> Dialog {
        self.dialog(DIALOG, CHOICES)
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
    for (on, places) in Places::all() {
        let mut painter = Painter::new(&mut commands, When::Title.on(on), places.scale);
        painter.spawn(places.title_name(), (Name, name.clone()));
        painter.strips(ROWS, &places.title_menu());
        for row in ROWS {
            if let Action::Choose(variant) = row.action {
                let shown = When::Choice(variant).on(on);
                let rows = choices(variant);
                spawn_dialog(&mut commands, shown, row.label, &rows, &places.choice());
            }
        }
    }
}

/// Beside the button to continue, show how far the saved game is.
fn show_saved_games(saved: Res<SavedGame>, mut notes: Notes) {
    notes.show(|action| match action {
        Action::Play(variant) => Some(saved.sim(variant).map(progress).unwrap_or_default()),
        _ => None,
    });
}

/// The level of a saved game, how many hands were played, or the time it has left.
fn progress(saved: &SavedSim) -> String {
    if let Some(level) = saved.level() {
        return format!("Level {level}");
    }
    if let Some(hands) = saved.hands() {
        return format!("Hand {}", hands + 1);
    }
    let seconds = saved.time_left().unwrap_or(0).div_ceil(TICK_HZ as u32);
    format!("{} left", clock(seconds))
}
