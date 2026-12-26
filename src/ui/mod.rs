//! The interface: `status` has the score, level and buttons beside the board, or above and below it,
//! and `title` the main menu, which `intro` opens. The replay controls, the menu and the result are here, and `dialog` moves them in and out. [`Places`] says
//! where they all are.
//!
//! The style is that of a plain web page: panels with thin borders, monospaced text, and lists of
//! rows between rules, where the row under the pointer is inverted.

mod debug;
mod dialog;
mod intro;
mod meter;
mod panel;
mod places;
mod status;
mod title;
mod widgets;

pub use intro::Cue;
#[cfg(all(debug_assertions, not(target_arch = "wasm32")))]
pub use intro::Intro;
pub use places::Places;

use crate::{
    game::{Action, Game},
    window::layout::{Orientation, at, visible_if, z},
};
use bevy::prelude::*;
use dialog::Dialogs;
use places::Dialog;
use status::{ScoreText, spawn_status};
use widgets::{INK, Ink, LINE, MUTED, NUMBER, button, number, spawn_heading, spawn_rows, text};

/// How far a number is below its heading, before scaling.
const NUMBER_BELOW: f32 = 58.0;

/// When something is on screen.
#[derive(Clone, Copy, PartialEq, Eq)]
enum When {
    /// In the main menu.
    Title,
    /// Visible outside the main menu, but only usable while playing.
    InGame,
    /// The same, but only in games with levels, or with a time limit.
    Leveled,
    Timed,
    /// With a time limit, and with a multiplier or without one.
    Multiplied,
    Unmultiplied,
    ReplayOffered,
    Replaying,
    Menu,
    /// The result of a game.
    Over,
    /// The dialog of debug mode.
    Debug,
}

impl When {
    fn on(self, on: Orientation) -> Shown {
        Shown { when: self, on }
    }

    fn holds(self, game: &Game) -> bool {
        match self {
            When::Title => game.is_at_title(),
            When::InGame => !game.is_at_title(),
            When::Leveled => !game.is_at_title() && game.level().is_some(),
            When::Timed => !game.is_at_title() && game.seconds_left().is_some(),
            When::Multiplied => When::Timed.holds(game) && game.multiplier().is_some(),
            When::Unmultiplied => When::Timed.holds(game) && game.multiplier().is_none(),
            When::ReplayOffered => game.replay_offered(),
            When::Replaying => game.is_replaying(),
            When::Menu => game.is_paused(),
            When::Over => game.is_over(),
            When::Debug => game.is_debugging(),
        }
    }
}

/// When something is on screen, and in which orientation. Everything is there once for each.
/// Buttons need one, and only work while shown.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
struct Shown {
    when: When,
    on: Orientation,
}

impl Shown {
    fn now(self, game: &Game, orientation: Orientation) -> bool {
        self.on == orientation && self.when.holds(game)
    }

    fn usable(self, game: &Game, orientation: Orientation) -> bool {
        let needs_play = self.when == When::InGame;
        self.now(game, orientation) && (!needs_play || game.is_playing())
    }
}

pub fn plugin(app: &mut App) {
    app.add_plugins((
        dialog::plugin,
        intro::plugin,
        meter::plugin,
        panel::plugin,
        status::plugin,
        title::plugin,
        widgets::plugin,
    ))
    .add_systems(Startup, setup);
    // Not for players: it is left out of release builds.
    if cfg!(debug_assertions) {
        app.add_plugins(debug::plugin);
    }
}

fn setup(mut commands: Commands) {
    for on in Orientation::ALL {
        let places = Places::of(on);
        spawn_status(&mut commands, on, &places);
        spawn_replay_controls(&mut commands, on, &places);
        spawn_menu(&mut commands, on, &places);
        spawn_result(&mut commands, on, &places);
    }
}

/// The button that offers a replay, and what is shown during one.
fn spawn_replay_controls(commands: &mut Commands, on: Orientation, places: &Places) {
    let size = Vec2::new(320.0, 48.0) * places.scale;
    for (when, label, z) in [
        (When::ReplayOffered, "INSTANT REPLAY", z::HUD),
        (When::Replaying, "CLICK TO SKIP", z::POPUPS + 1.5),
    ] {
        let shown = when.on(on);
        // A border, and the ground inside it.
        commands.spawn((
            shown,
            Sprite::from_color(MUTED, size + 2.0 * LINE),
            at(places.replay, z),
        ));
        commands.spawn((
            shown,
            Sprite::from_color(Color::BLACK, size),
            at(places.replay, z + 0.1),
        ));
        let label = (
            Ink(INK),
            text(label, 24.0 * places.scale, 0.08, INK),
            Transform::from_xyz(0.0, 0.0, 0.1),
        );
        let place = at(places.replay, z + 0.2);
        if when == When::ReplayOffered {
            commands
                .spawn((shown, button(Action::Replay, place, size)))
                .with_child(label);
        } else {
            // A click anywhere skips, so this is not a button.
            commands
                .spawn((shown, place, Visibility::Hidden))
                .with_child(label);
        }
    }
}

/// The buttons of the menu.
const MENU: [(&str, &str, Action); 3] = [
    ("RESUME", "Esc", Action::Resume),
    ("NEW GAME", "", Action::NewGame),
    ("MAIN MENU", "", Action::MainMenu),
];

/// What is on the panel of the menu.
fn spawn_menu(commands: &mut Commands, on: Orientation, places: &Places) {
    let shown = When::Menu.on(on);
    let z = z::DIALOG + 2.0;
    spawn_dialog(commands, shown, "PAUSED", &MENU, &places.menu(), z);
}

/// The buttons below the result of a game.
const RESULT: [(&str, &str, Action); 2] = [
    ("PLAY AGAIN", "Enter", Action::NewGame),
    ("MAIN MENU", "Esc", Action::MainMenu),
];

/// What is on the panel with the result of a game.
fn spawn_result(commands: &mut Commands, on: Orientation, places: &Places) {
    let shown = When::Over.on(on);
    let z = z::DIALOG + 2.0;
    let dialog = places.result();
    spawn_dialog(commands, shown, "FINAL SCORE", &RESULT, &dialog, z);
    let size = NUMBER * places.scale;
    commands.spawn((
        shown,
        ScoreText::new(size, dialog.buttons.size.x),
        number(
            "0",
            size,
            at(dialog.heading + Vec2::Y * NUMBER_BELOW * places.scale, z),
        ),
    ));
}

/// What is on the panel of a dialog.
fn spawn_dialog(
    commands: &mut Commands,
    shown: Shown,
    title: &str,
    rows: &[(&str, &str, Action)],
    dialog: &Dialog,
    z: f32,
) {
    let grid = &dialog.buttons;
    let (width, scale) = (grid.size.x, grid.scale);
    spawn_heading(commands, shown, title, dialog.heading, width, scale, z);
    spawn_rows(commands, shown, rows, grid, z);
}

fn show_and_hide(
    game: Res<Game>,
    orientation: Res<Orientation>,
    dialogs: Res<Dialogs>,
    mut items: Query<(&Shown, &mut Visibility)>,
) {
    for (shown, mut visibility) in &mut items {
        let is_shown = match dialogs.progress(shown.when) {
            // Also while it goes away.
            Some(progress) => shown.on == *orientation && progress > 0.0,
            None => shown.now(&game, *orientation),
        };
        visibility.set_if_neq(visible_if(is_shown));
    }
}
