//! The interface: `status` has the score, level and buttons beside the board, or above and below it,
//! `counts` what the moves under way add up to,
//! and `title` the main menu, which `intro` opens. `result` has the result of a game. The replay controls and the menu are here, and `dialog` moves them in and out. [`Places`] says
//! where they all are.
//!
//! The style is that of a plain web page: monospaced text, dark strips with thin borders, and
//! dialogs with rows between rules. The button under the pointer is inverted, and what can be used is
//! faintly lit around it.

mod counts;
mod debug;
mod dialog;
mod intro;
mod meter;
mod name;
mod panel;
mod places;
mod result;
mod settings;
mod status;
mod title;
mod widgets;

pub use intro::{Cue, Intro, Unready};
pub use places::Places;
// Only the demo needs it.
#[cfg(all(debug_assertions, not(target_arch = "wasm32")))]
pub use result::Page;

use crate::{
    game::{Action, Game},
    sim::Variant,
    window::layout::{Orientation, visible_if, z},
};
use bevy::prelude::*;
use dialog::Dialogs;
use places::Dialog;
use status::spawn_status;
use widgets::{spawn_caption, spawn_heading, spawn_rows, spawn_strips};

/// How far a number is below its heading, before scaling.
const NUMBER_BELOW: f32 = 58.0;

/// When something is on screen.
#[derive(Clone, Copy, PartialEq, Eq)]
enum When {
    /// In the main menu. Visible but not usable behind its dialogs.
    Title,
    Settings,
    /// The question whether to go on with the saved game of this kind.
    Choice(Variant),
    /// Visible outside the main menu, but only usable while playing.
    InGame,
    /// The same, but only in games with levels, with a time limit and a multiplier, or with just a time
    /// limit.
    Leveled,
    Multiplied,
    Timed,
    /// With a speed bonus, and so with the bar for it.
    Speeding,
    ReplayOffered,
    Replaying,
    Menu,
    /// The result of a game, whatever is unfolded, and what is on it for one page.
    Over,
    Result {
        page: result::Page,
        /// Whether there is a replay of the best move.
        has_replay: bool,
    },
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
            When::Settings => game.is_in_settings(),
            When::Choice(variant) => game.choosing() == Some(variant),
            When::InGame => !game.is_at_title(),
            When::Leveled => !game.is_at_title() && game.level().is_some(),
            When::Multiplied => !game.is_at_title() && game.multiplier().is_some(),
            When::Timed => {
                !game.is_at_title() && game.seconds_left().is_some() && game.multiplier().is_none()
            }
            When::Speeding => !game.is_at_title() && game.visible_sim().speed_bonus() > 0,
            When::ReplayOffered => game.replay_offered(),
            When::Replaying => game.is_replaying(),
            When::Menu => game.is_paused(),
            When::Over => game.is_over(),
            When::Result { page, has_replay } => {
                game.is_over() && result::is_current(page, has_replay, game)
            }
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
        let is_covered = match self.when {
            When::InGame => !game.is_playing(),
            When::Title => game.is_in_settings() || game.choosing().is_some(),
            _ => false,
        };
        self.now(game, orientation) && !is_covered
    }
}

pub fn plugin(app: &mut App) {
    app.add_plugins((
        counts::plugin,
        dialog::plugin,
        intro::plugin,
        meter::plugin,
        name::plugin,
        panel::plugin,
        result::plugin,
        settings::plugin,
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
    }
}

/// The depth of what says how to skip a replay: over the picture of the tape.
const SKIP: f32 = z::POPUPS + 1.5;

/// The button that offers a replay, and what is shown during one.
fn spawn_replay_controls(commands: &mut Commands, on: Orientation, places: &Places) {
    let row = [("INSTANT REPLAY", "", Action::Replay)];
    let offered = When::ReplayOffered.on(on);
    spawn_strips(commands, offered, &row, &places.replay);
    // A click anywhere skips, so this is not a button.
    let playing = When::Replaying.on(on);
    spawn_caption(commands, playing, "CLICK TO SKIP", &places.replay, SKIP);
}

/// The buttons of the menu.
const MENU: [(&str, &str, Action); 3] = [
    ("RESUME", "Esc", Action::Resume),
    ("NEW GAME", "", Action::NewGame),
    ("MAIN MENU", "", Action::MainMenu),
];

/// The menu.
fn spawn_menu(commands: &mut Commands, on: Orientation, places: &Places) {
    let shown = When::Menu.on(on);
    let z = z::DIALOG + 2.0;
    spawn_dialog(commands, shown, "PAUSED", &MENU, &places.menu(), z);
}

/// The panel of a dialog, and what is on it.
fn spawn_dialog(
    commands: &mut Commands,
    shown: Shown,
    title: &str,
    rows: &[(&str, &str, Action)],
    dialog: &Dialog,
    z: f32,
) {
    commands.spawn((shown, panel::dialog(dialog.area)));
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
            Some(progress) => {
                let is_page = match shown.when {
                    When::Result { page, has_replay } => {
                        result::is_current(page, has_replay, &game)
                    }
                    _ => true,
                };
                shown.on == *orientation && progress > 0.0 && is_page
            }
            None => shown.now(&game, *orientation),
        };
        visibility.set_if_neq(visible_if(is_shown));
    }
}
