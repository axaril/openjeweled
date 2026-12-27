//! What the player does: keys, buttons and gestures on the board.

use super::{
    Game, Mode, Section, clock_seed,
    transition::{Perform, Transition, direct, is_not_closing, is_not_covering},
};
use crate::{
    Frame,
    game::SavedGame,
    settings::Setting,
    sim::{Setup, SpecialKind, Variant},
    window::input::{Pointer, is_shift_held},
};
use bevy::prelude::*;

/// What a button or key asks for.
#[derive(Message, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    Hint,
    /// Watch the replay on offer, or that of the best move once the game is over.
    Replay,
    SkipReplay,
    OpenMenu,
    Resume,
    /// Ask whether to go on with the saved game of this kind. See [`SavedGame::choose`].
    Choose(Variant),
    /// Go back from there to the main menu.
    CancelChoice,
    /// Start a game of this kind, or go on with the one that was saved.
    Play(Variant),
    /// Start a game of this kind, in place of the one that was saved.
    StartOver(Variant),
    /// Start another game of the same kind.
    NewGame,
    /// Go back to the main menu. The game is saved, unless it is over.
    MainMenu,
    /// Open or close the settings.
    ToggleSettings,
    /// Go on to the next choice of this setting, see `settings.rs`.
    Change(Setting),
    /// Erase all that is stored, once this is asked for twice. See `erase.rs`.
    Erase,
    /// Unfold or fold this part of the result.
    Unfold(Section),
    /// Open or close the dialog of debug mode.
    ToggleDebug,
    /// Get this ready to try out, and go back to the game.
    Prepare(Setup),
    /// The same, but keep the dialog open to add more.
    Queue(Setup),
    /// Go on to the next level. Not for the player to choose: the game asks when a level is over.
    NextLevel,
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    Quit,
}

pub fn plugin(app: &mut App) {
    app.add_message::<Action>()
        .add_message::<Perform>()
        .init_resource::<Transition>()
        .add_systems(
            Update,
            keyboard.run_if(is_not_closing).in_set(Frame::Buttons),
        )
        .add_systems(
            Update,
            (
                finish_level.run_if(is_not_closing),
                direct,
                handle_actions,
                // Not on a board that cannot be seen.
                (board_gestures, direction_keys)
                    .chain()
                    .run_if(is_not_covering),
            )
                .chain()
                .in_set(Frame::Act),
        );
}

const DIGITS: [KeyCode; 10] = [
    KeyCode::Digit0,
    KeyCode::Digit1,
    KeyCode::Digit2,
    KeyCode::Digit3,
    KeyCode::Digit4,
    KeyCode::Digit5,
    KeyCode::Digit6,
    KeyCode::Digit7,
    KeyCode::Digit8,
    KeyCode::Digit9,
];

/// What a digit prepares in debug mode. The notes in `ui/debug.rs` must match.
fn setup_for(digit: usize, shift: bool) -> Option<Setup> {
    if shift {
        return match digit {
            1 => Some(Setup::Special(SpecialKind::Supernova)),
            9 => Some(Setup::Stuck),
            0 => Some(Setup::Waiting(6)),
            length => Setup::MULTIS
                .contains(&length)
                .then_some(Setup::Multi(length)),
        };
    }
    Some(match digit {
        1 => Setup::Special(SpecialKind::Flame),
        2 => Setup::Special(SpecialKind::Lightning),
        3 => Setup::Special(SpecialKind::Hypercube),
        9 => Setup::Waiting(4),
        0 => Setup::Waiting(5),
        length => Setup::Line(length),
    })
}

fn keyboard(
    keys: Res<ButtonInput<KeyCode>>,
    game: Res<Game>,
    saved: Res<SavedGame>,
    mut actions: MessageWriter<Action>,
) {
    if keys.any_just_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]) {
        actions.write(Action::Hint);
    }
    if keys.just_pressed(KeyCode::KeyR) {
        actions.write(Action::Replay);
    }
    // Not for players: it is left out of release builds.
    if cfg!(debug_assertions) && keys.just_pressed(KeyCode::KeyG) {
        actions.write(Action::ToggleDebug);
    }
    // Work without opening the dialog, too.
    let shift = is_shift_held(&keys);
    for (digit, key) in DIGITS.into_iter().enumerate() {
        if cfg!(debug_assertions)
            && keys.just_pressed(key)
            && let Some(setup) = setup_for(digit, shift)
        {
            actions.write(Action::Prepare(setup));
        }
    }
    if keys.just_pressed(KeyCode::Enter) {
        actions.write_batch(match game.mode {
            Mode::Title => Some(saved.choose(Variant::Classic)),
            Mode::Choosing(variant) => Some(Action::Play(variant)),
            Mode::Over => Some(Action::NewGame),
            _ => None,
        });
    }
    if keys.just_pressed(KeyCode::Escape) {
        let action = match game.mode {
            // Not a way to quit: it is easily pressed once too often.
            Mode::Title => None,
            Mode::Settings => Some(Action::ToggleSettings),
            Mode::Choosing(_) => Some(Action::CancelChoice),
            Mode::Playing => Some(Action::OpenMenu),
            Mode::Paused => Some(Action::Resume),
            Mode::Debugging => Some(Action::ToggleDebug),
            Mode::Replaying { .. } => Some(Action::SkipReplay),
            Mode::Over => Some(Action::MainMenu),
        };
        actions.write_batch(action);
    }
}

/// Leave a level that is over.
fn finish_level(game: Res<Game>, mut actions: MessageWriter<Action>) {
    if game.awaits_next_level() {
        actions.write(Action::NextLevel);
    }
}

pub(super) fn handle_actions(
    mut game: ResMut<Game>,
    mut saved: ResMut<SavedGame>,
    mut actions: MessageReader<Perform>,
    mut exit: MessageWriter<AppExit>,
) {
    for Perform(action) in actions.read() {
        match action {
            Action::Hint => game.show_hint(),
            Action::Replay => game.start_replay(),
            Action::SkipReplay => game.end_replay(),
            Action::OpenMenu => {
                game.drop_gestures();
                game.mode = Mode::Paused;
            }
            Action::Resume => game.mode = Mode::Playing,
            Action::Choose(variant) => {
                if matches!(game.mode, Mode::Title) {
                    game.mode = Mode::Choosing(*variant);
                }
            }
            Action::CancelChoice => {
                if matches!(game.mode, Mode::Choosing(_)) {
                    game.mode = Mode::Title;
                }
            }
            Action::Play(variant) => {
                *game = saved
                    .resume(*variant)
                    .unwrap_or_else(|| Game::new(clock_seed(), *variant));
            }
            Action::StartOver(variant) => *game = Game::new(clock_seed(), *variant),
            Action::NewGame => {
                *game = Game::new(clock_seed(), game.variant());
            }
            Action::MainMenu => {
                saved.keep(&game);
                *game = Game::at_title(clock_seed());
            }
            Action::ToggleSettings => match game.mode {
                Mode::Title => game.mode = Mode::Settings,
                Mode::Settings => game.mode = Mode::Title,
                _ => {}
            },
            Action::Change(_) | Action::Erase => {}
            Action::Unfold(section) => game.unfold(*section),
            Action::ToggleDebug => {
                if game.is_debugging() {
                    game.mode = Mode::Playing;
                } else if game.is_playing() || game.is_paused() {
                    game.drop_gestures();
                    game.mode = Mode::Debugging;
                }
            }
            Action::Prepare(setup) => {
                if game.is_playing() || game.is_debugging() {
                    game.setups.push_back(*setup);
                    game.mode = Mode::Playing;
                }
            }
            Action::Queue(setup) => {
                if game.is_debugging() {
                    game.setups.push_back(*setup);
                }
            }
            Action::NextLevel => game.next_level(),
            Action::Quit => {
                exit.write(AppExit::Success);
            }
        }
    }
}

/// Swap by dragging a gem towards its neighbour, or by clicking one and then the other.
fn board_gestures(mut game: ResMut<Game>, mut pointer: ResMut<Pointer>) {
    if pointer.just_pressed && game.is_replaying() {
        // Click anywhere to skip.
        pointer.just_pressed = false;
        game.end_replay();
        return;
    }
    if !game.is_playing() {
        return;
    }
    match pointer.position {
        Some(position) if pointer.just_pressed => game.press(position),
        _ if !pointer.pressed => game.release(),
        Some(position) => game.drag_to(position),
        None => {}
    }
}

/// Swap the gem under the pointer with a neighbour, by WASD or the arrow keys.
pub(super) fn direction_keys(
    keys: Res<ButtonInput<KeyCode>>,
    pointer: Res<Pointer>,
    mut game: ResMut<Game>,
) {
    let Some(position) = pointer.position else {
        return;
    };
    if !game.is_playing() {
        return;
    }
    for (either, row, col) in [
        ([KeyCode::KeyW, KeyCode::ArrowUp], -1, 0),
        ([KeyCode::KeyA, KeyCode::ArrowLeft], 0, -1),
        ([KeyCode::KeyS, KeyCode::ArrowDown], 1, 0),
        ([KeyCode::KeyD, KeyCode::ArrowRight], 0, 1),
    ] {
        if keys.any_just_pressed(either) {
            game.swap_towards(position, row, col);
        }
    }
}
