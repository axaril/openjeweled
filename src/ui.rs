//! The sidebar with the score, level and buttons, the replay controls and the menu.
//!
//! The style is that of a plain web page: panels with thin borders, monospaced text, and lists of
//! rows between rules, where the row under the pointer is inverted.

mod panel;
mod widgets;

use crate::{
    Frame,
    game::{Action, Game},
    layout::{BOARD, BOARD_SIZE, DESIGN, SIDEBAR, VIEW_CENTER, at, z},
    sim::{Setup, level_for},
};
use bevy::{prelude::*, sprite::Anchor};
use widgets::{ACCENT, INK, Ink, LINE, MUTED, button, spawn_heading, spawn_rows, text};

/// Between the edge of the sidebar and its text.
const PADDING: f32 = 44.0;
const LEFT: f32 = BOARD.x - SIDEBAR + PADDING;
const WIDTH: f32 = SIDEBAR - 2.0 * PADDING;
const SIDEBAR_MIDDLE: f32 = BOARD.x - SIDEBAR / 2.0;

const TITLE_Y: f32 = 122.0;
const SCORE_Y: f32 = 218.0;
const LEVEL_Y: f32 = 368.0;
/// How far a number is below its heading.
const NUMBER_BELOW: f32 = 58.0;

// The middles of the buttons.
pub const HINT: Vec2 = Vec2::new(SIDEBAR_MIDDLE, 920.0);
// Only the demo needs it outside this file.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
pub const MENU: Vec2 = Vec2::new(SIDEBAR_MIDDLE, HINT.y + ROW);
/// Just below the board, so that it covers no gems.
pub const REPLAY: Vec2 = Vec2::new(BOARD.x + BOARD_SIZE / 2.0, 1118.0);
pub const RESUME: Vec2 = Vec2::new(VIEW_CENTER.x, VIEW_CENTER.y - 38.0);
/// The first of the buttons of debug mode. The others are below.
pub const DEBUG: Vec2 = Vec2::new(SIDEBAR_MIDDLE, 595.0);
pub const DEBUG_SPACING: f32 = 48.0;
/// The height of the other rows.
const ROW: f32 = 72.0;

/// The line that shows how far the hint has recharged.
#[derive(Component)]
struct HintCharge;

/// When something is on screen. Buttons need one, and only work while shown.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum Shown {
    /// Always visible, but only usable while playing.
    InGame,
    ReplayOffered,
    Replaying,
    Menu,
    /// In debug mode, but only usable while playing.
    Debug,
}

impl Shown {
    fn now(self, game: &Game) -> bool {
        match self {
            Shown::InGame => true,
            Shown::ReplayOffered => game.replay_offered(),
            Shown::Replaying => game.is_replaying(),
            Shown::Menu => game.is_paused(),
            Shown::Debug => game.debug,
        }
    }

    fn usable(self, game: &Game) -> bool {
        let needs_play = matches!(self, Shown::InGame | Shown::Debug);
        self.now(game) && (!needs_play || game.is_playing())
    }
}

#[derive(Component)]
struct ScoreText {
    /// Counts up to the score.
    shown: f32,
}

#[derive(Component)]
struct LevelText;

pub fn plugin(app: &mut App) {
    app.add_plugins((panel::plugin, widgets::plugin))
        .add_systems(
            Startup,
            (
                spawn_sidebar,
                spawn_replay_controls,
                spawn_menu,
                spawn_debug,
            ),
        )
        .add_systems(
            Update,
            (show_and_hide, show_hint_charge, update_score).in_set(Frame::Draw),
        );
}

fn spawn_sidebar(mut commands: Commands) {
    commands.spawn((
        text("OPENJEWELED", 40.0, 0.12, INK),
        Anchor::CENTER_LEFT,
        at(Vec2::new(LEFT, TITLE_Y), z::HUD),
    ));
    for (title, y) in [("SCORE", SCORE_Y), ("LEVEL", LEVEL_Y)] {
        let left = Vec2::new(LEFT, y);
        spawn_heading(&mut commands, Shown::InGame, title, left, WIDTH, z::HUD);
    }
    commands.spawn((
        ScoreText { shown: 0.0 },
        text("0", 60.0, 0.02, INK),
        Anchor::CENTER_LEFT,
        at(Vec2::new(LEFT, SCORE_Y + NUMBER_BELOW), z::HUD),
    ));
    commands.spawn((
        LevelText,
        text("1", 60.0, 0.02, INK),
        Anchor::CENTER_LEFT,
        at(Vec2::new(LEFT, LEVEL_Y + NUMBER_BELOW), z::HUD),
    ));

    let rows = [
        ("HINT", "H", Action::Hint),
        ("MENU", "Esc", Action::OpenMenu),
    ];
    spawn_rows(
        &mut commands,
        Shown::InGame,
        &rows,
        HINT,
        Vec2::new(WIDTH, ROW),
        z::HUD,
    );
    commands.spawn((
        HintCharge,
        Sprite::from_color(ACCENT, Vec2::new(0.0, LINE)),
        Anchor::CENTER_LEFT,
        at(Vec2::new(LEFT, HINT.y + ROW / 2.0), z::HUD + 0.5),
        Visibility::Hidden,
    ));
}

/// The button that offers a replay, and what is shown during one.
fn spawn_replay_controls(mut commands: Commands) {
    const SIZE: Vec2 = Vec2::new(320.0, 48.0);
    for (shown, label, z) in [
        (Shown::ReplayOffered, "INSTANT REPLAY", z::HUD),
        (Shown::Replaying, "CLICK TO SKIP", z::POPUPS + 1.5),
    ] {
        // A border, and the ground inside it.
        commands.spawn((
            shown,
            Sprite::from_color(MUTED, SIZE + 2.0 * LINE),
            at(REPLAY, z),
        ));
        commands.spawn((
            shown,
            Sprite::from_color(Color::BLACK, SIZE),
            at(REPLAY, z + 0.1),
        ));
        let label = (
            Ink(INK),
            text(label, 24.0, 0.08, INK),
            Transform::from_xyz(0.0, 0.0, 0.1),
        );
        let place = at(REPLAY, z + 0.2);
        if shown == Shown::ReplayOffered {
            commands
                .spawn((shown, button(Action::Replay, place, SIZE)))
                .with_child(label);
        } else {
            // A click anywhere skips, so this is not a button.
            commands
                .spawn((shown, place, Visibility::Hidden))
                .with_child(label);
        }
    }
}

/// What is on the panel of the menu, and what dims the game behind it.
fn spawn_menu(mut commands: Commands) {
    let middle = VIEW_CENTER;
    commands.spawn((
        Shown::Menu,
        // Large enough to dim windows of any shape.
        Sprite::from_color(Color::srgba(0.0, 0.0, 0.0, 0.55), DESIGN * 5.0),
        at(middle, z::DIALOG),
    ));
    let width = panel::DIALOG_SIZE.x - 2.0 * PADDING;
    let left = Vec2::new(middle.x - width / 2.0, middle.y - 128.0);
    let z = z::DIALOG + 2.0;
    spawn_heading(&mut commands, Shown::Menu, "PAUSED", left, width, z);
    let rows = [
        ("RESUME", "Esc", Action::Resume),
        ("NEW GAME", "", Action::NewGame),
        // A web page has nothing to quit to.
        #[cfg(not(target_arch = "wasm32"))]
        ("QUIT", "", Action::Quit),
    ];
    spawn_rows(
        &mut commands,
        Shown::Menu,
        &rows,
        RESUME,
        Vec2::new(width, ROW),
        z,
    );
}

/// What debug mode can prepare.
fn spawn_debug(mut commands: Commands) {
    let left = Vec2::new(LEFT, DEBUG.y - 62.0);
    spawn_heading(&mut commands, Shown::Debug, "DEBUG", left, WIDTH, z::HUD);
    let rows = [
        ("FLAME", "1", Action::Prepare(Setup::Flame)),
        ("LIGHTNING", "2", Action::Prepare(Setup::Lightning)),
        ("FIVE", "3", Action::Prepare(Setup::Five)),
        ("WAITING", "4", Action::Prepare(Setup::Waiting)),
        ("MULTI", "5", Action::Prepare(Setup::Multi)),
        ("HYPERCUBE", "6", Action::Prepare(Setup::Hypercube)),
    ];
    let size = Vec2::new(WIDTH, DEBUG_SPACING);
    spawn_rows(&mut commands, Shown::Debug, &rows, DEBUG, size, z::HUD);
}

fn show_hint_charge(
    game: Res<Game>,
    mut line: Single<(&mut Sprite, &mut Visibility), With<HintCharge>>,
) {
    let charge = game.hint_charge();
    let (sprite, visibility) = &mut *line;
    if charge < 1.0 {
        sprite.custom_size = Some(Vec2::new(WIDTH * charge, 2.0 * LINE));
        visibility.set_if_neq(Visibility::Visible);
    } else {
        visibility.set_if_neq(Visibility::Hidden);
    }
}

fn show_and_hide(game: Res<Game>, mut items: Query<(&Shown, &mut Visibility)>) {
    for (shown, mut visibility) in &mut items {
        visibility.set_if_neq(if shown.now(&game) {
            Visibility::Visible
        } else {
            Visibility::Hidden
        });
    }
}

fn update_score(
    game: Res<Game>,
    time: Res<Time>,
    mut score: Single<(&mut Text2d, &mut ScoreText), Without<LevelText>>,
    mut level: Single<&mut Text2d, With<LevelText>>,
) {
    let target = game.score() as f32;
    let (text, score) = &mut *score;
    // Count up to the new score, but drop to zero at once for a new game.
    let step = (target - score.shown) * (time.delta_secs() * 8.0).min(1.0);
    score.shown = if target - score.shown < 1.0 {
        target
    } else {
        score.shown + step.max(0.5)
    };
    set_text(text, with_commas(score.shown as u32));
    set_text(&mut level, level_for(game.score()).to_string());
}

/// Avoids laying out text that has not changed.
fn set_text(text: &mut Mut<Text2d>, value: String) {
    if text.0 != value {
        text.0 = value;
    }
}

fn with_commas(n: u32) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::with_commas;

    #[test]
    fn commas() {
        assert_eq!(with_commas(0), "0");
        assert_eq!(with_commas(950), "950");
        assert_eq!(with_commas(22_490), "22,490");
        assert_eq!(with_commas(1_000_000), "1,000,000");
    }
}
