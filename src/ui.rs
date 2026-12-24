//! The score, level and buttons beside the board, or above and below it, the replay controls and the
//! menu. [`Places`] says where they are.
//!
//! The style is that of a plain web page: panels with thin borders, monospaced text, and lists of
//! rows between rules, where the row under the pointer is inverted.

mod panel;
mod widgets;

use crate::{
    Frame,
    game::{Action, Game},
    layout::{
        BOARD, BOARD_SIZE, DESIGN, FOOTER, HEADER, Orientation, SIDEBAR, VIEW_CENTER, at,
        visible_if, z,
    },
    sim::{Setup, level_for},
};
use bevy::{prelude::*, sprite::Anchor};
use widgets::{ACCENT, INK, Ink, LINE, MUTED, button, spawn_heading, spawn_rows, text};

/// Between the edge of a panel and its text.
const PADDING: f32 = 44.0;
/// Between columns.
const GAP: f32 = 48.0;
/// How far a number is below its heading, before scaling.
const NUMBER_BELOW: f32 = 58.0;
/// The same for a heading and the top of the buttons below it.
const HEADING_ABOVE: f32 = 38.0;

/// Where buttons are. They fill one column after another.
pub struct Grid {
    /// The middle of the first one.
    first: Vec2,
    /// The size of each.
    size: Vec2,
    per_column: usize,
    /// How much larger the text is than in landscape.
    scale: f32,
}

impl Grid {
    /// The middle of a button.
    pub fn middle(&self, i: usize) -> Vec2 {
        let place = Vec2::new((i / self.per_column) as f32, (i % self.per_column) as f32);
        self.first + place * (self.size + Vec2::X * GAP)
    }
}

/// Where everything is in one orientation. Positions of text are those of its left end.
pub struct Places {
    /// How much larger things are than in landscape. In portrait the view is narrower, and mostly
    /// that of a phone, where they must be large enough for a finger.
    scale: f32,
    title: Vec2,
    score: Vec2,
    score_width: f32,
    level: Vec2,
    level_width: f32,
    /// Hint and menu.
    pub buttons: Grid,
    /// The replay button. Below the board, so that it covers no gems.
    pub replay: Vec2,
    /// The middle of the menu.
    middle: Vec2,
    /// The buttons of debug mode.
    pub debug: Grid,
}

/// In portrait, the panel below everything else with the buttons of debug mode.
const DEBUG_PANEL: Rect = Rect {
    min: Vec2::new(BOARD.x, 1368.0),
    max: Vec2::new(BOARD.x + BOARD_SIZE, 1660.0),
};

impl Places {
    pub const fn of(orientation: Orientation) -> Self {
        match orientation {
            Orientation::Landscape => Self::landscape(),
            Orientation::Portrait => Self::portrait(),
        }
    }

    const fn landscape() -> Self {
        const LEFT: f32 = BOARD.x - SIDEBAR + PADDING;
        const WIDTH: f32 = SIDEBAR - 2.0 * PADDING;
        const MIDDLE: f32 = BOARD.x - SIDEBAR / 2.0;
        Self {
            scale: 1.0,
            title: Vec2::new(LEFT, 122.0),
            score: Vec2::new(LEFT, 218.0),
            score_width: WIDTH,
            level: Vec2::new(LEFT, 368.0),
            level_width: WIDTH,
            buttons: Grid {
                first: Vec2::new(MIDDLE, 920.0),
                size: Vec2::new(WIDTH, 72.0),
                per_column: 2,
                scale: 1.0,
            },
            replay: Vec2::new(BOARD.x + BOARD_SIZE / 2.0, 1118.0),
            middle: VIEW_CENTER,
            debug: Grid {
                first: Vec2::new(MIDDLE, 595.0),
                size: Vec2::new(WIDTH, 48.0),
                per_column: 6,
                scale: 1.0,
            },
        }
    }

    const fn portrait() -> Self {
        const SCALE: f32 = 1.5;
        const LEFT: f32 = BOARD.x + PADDING;
        const WIDTH: f32 = BOARD_SIZE - 2.0 * PADDING;
        const TOP: f32 = BOARD.y - HEADER;
        const BOTTOM: f32 = BOARD.y + BOARD_SIZE + FOOTER;
        const MIDDLE: f32 = BOARD.x + BOARD_SIZE / 2.0;
        /// Has room for millions.
        const SCORE: f32 = 592.0;
        const HALF: f32 = (WIDTH - GAP) / 2.0;
        const THIRD: f32 = (WIDTH - 2.0 * GAP) / 3.0;
        Self {
            scale: SCALE,
            title: Vec2::new(LEFT, TOP + 62.0),
            score: Vec2::new(LEFT, TOP + 138.0),
            score_width: SCORE,
            level: Vec2::new(LEFT + SCORE + GAP, TOP + 138.0),
            level_width: WIDTH - SCORE - GAP,
            buttons: Grid {
                first: Vec2::new(LEFT + HALF / 2.0, BOTTOM - FOOTER / 2.0),
                size: Vec2::new(HALF, 72.0 * SCALE),
                per_column: 1,
                scale: SCALE,
            },
            replay: Vec2::new(MIDDLE, BOTTOM + 64.0),
            middle: Vec2::new(MIDDLE, BOARD.y + BOARD_SIZE / 2.0),
            debug: Grid {
                first: Vec2::new(LEFT + THIRD / 2.0, DEBUG_PANEL.min.y + 127.0),
                size: Vec2::new(THIRD, 90.0),
                per_column: 2,
                scale: 1.3,
            },
        }
    }

    /// The buttons of the menu.
    pub fn dialog(&self) -> Grid {
        Grid {
            first: self.middle - Vec2::Y * 38.0 * self.scale,
            size: Vec2::new(
                panel::DIALOG_SIZE.x * self.scale - 2.0 * PADDING * self.scale,
                72.0 * self.scale,
            ),
            per_column: 3,
            scale: self.scale,
        }
    }
}

/// The line that shows how far the hint has recharged.
#[derive(Component)]
struct HintCharge {
    /// When full.
    width: f32,
    on: Orientation,
}

/// When something is on screen.
#[derive(Clone, Copy, PartialEq, Eq)]
enum When {
    /// Always visible, but only usable while playing.
    InGame,
    ReplayOffered,
    Replaying,
    Menu,
    /// In debug mode, but only usable while playing.
    Debug,
}

impl When {
    fn on(self, on: Orientation) -> Shown {
        Shown { when: self, on }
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
        self.on == orientation
            && match self.when {
                When::InGame => true,
                When::ReplayOffered => game.replay_offered(),
                When::Replaying => game.is_replaying(),
                When::Menu => game.is_paused(),
                When::Debug => game.debug,
            }
    }

    fn usable(self, game: &Game, orientation: Orientation) -> bool {
        let needs_play = matches!(self.when, When::InGame | When::Debug);
        self.now(game, orientation) && (!needs_play || game.is_playing())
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
        .add_systems(Startup, setup)
        .add_systems(
            Update,
            (show_and_hide, show_hint_charge, update_score).in_set(Frame::Draw),
        );
}

fn setup(mut commands: Commands) {
    for on in Orientation::ALL {
        let places = Places::of(on);
        spawn_status(&mut commands, on, &places);
        spawn_replay_controls(&mut commands, on, &places);
        spawn_menu(&mut commands, on, &places);
        spawn_debug(&mut commands, on, &places);
    }
}

/// The title, the score, the level, and the buttons that are always there.
fn spawn_status(commands: &mut Commands, on: Orientation, places: &Places) {
    let shown = When::InGame.on(on);
    let scale = places.scale;
    commands.spawn((
        shown,
        text("OPENJEWELED", 40.0 * scale, 0.12, INK),
        Anchor::CENTER_LEFT,
        at(places.title, z::HUD),
    ));
    for (title, left, width) in [
        ("SCORE", places.score, places.score_width),
        ("LEVEL", places.level, places.level_width),
    ] {
        spawn_heading(commands, shown, title, left, width, scale, z::HUD);
    }
    let below = Vec2::Y * NUMBER_BELOW * scale;
    commands.spawn((
        shown,
        ScoreText { shown: 0.0 },
        text("0", 60.0 * scale, 0.02, INK),
        Anchor::CENTER_LEFT,
        at(places.score + below, z::HUD),
    ));
    commands.spawn((
        shown,
        LevelText,
        text("1", 60.0 * scale, 0.02, INK),
        Anchor::CENTER_LEFT,
        at(places.level + below, z::HUD),
    ));

    let rows = [
        ("HINT", "H", Action::Hint),
        ("MENU", "Esc", Action::OpenMenu),
    ];
    let buttons = &places.buttons;
    spawn_rows(commands, shown, &rows, buttons, z::HUD);
    let bottom_left = buttons.middle(0) + Vec2::new(-buttons.size.x, buttons.size.y) / 2.0;
    commands.spawn((
        HintCharge {
            width: buttons.size.x,
            on,
        },
        Sprite::from_color(ACCENT, Vec2::new(0.0, LINE)),
        Anchor::CENTER_LEFT,
        at(bottom_left, z::HUD + 0.5),
        Visibility::Hidden,
    ));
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

/// What is on the panel of the menu, and what dims the game behind it.
fn spawn_menu(commands: &mut Commands, on: Orientation, places: &Places) {
    let shown = When::Menu.on(on);
    commands.spawn((
        shown,
        // Large enough to dim windows of any shape.
        Sprite::from_color(Color::srgba(0.0, 0.0, 0.0, 0.55), DESIGN * 5.0),
        at(places.middle, z::DIALOG),
    ));
    let grid = places.dialog();
    let width = grid.size.x;
    let left = places.middle - Vec2::new(width / 2.0, 128.0 * places.scale);
    let z = z::DIALOG + 2.0;
    spawn_heading(commands, shown, "PAUSED", left, width, places.scale, z);
    let rows = [
        ("RESUME", "Esc", Action::Resume),
        ("NEW GAME", "", Action::NewGame),
        // A web page has nothing to quit to.
        #[cfg(not(target_arch = "wasm32"))]
        ("QUIT", "", Action::Quit),
    ];
    spawn_rows(commands, shown, &rows, &grid, z);
}

/// What debug mode can prepare.
fn spawn_debug(commands: &mut Commands, on: Orientation, places: &Places) {
    let shown = When::Debug.on(on);
    let rows = [
        ("FLAME", "1", Action::Prepare(Setup::Flame)),
        ("LIGHTNING", "2", Action::Prepare(Setup::Lightning)),
        ("FIVE", "3", Action::Prepare(Setup::Five)),
        ("WAITING", "4", Action::Prepare(Setup::Waiting)),
        ("MULTI", "5", Action::Prepare(Setup::Multi)),
        ("HYPERCUBE", "6", Action::Prepare(Setup::Hypercube)),
    ];
    let grid = &places.debug;
    let left = grid.first - grid.size / 2.0;
    let right = grid.middle(rows.len() - 1).x + grid.size.x / 2.0;
    spawn_heading(
        commands,
        shown,
        "DEBUG",
        left - Vec2::Y * HEADING_ABOVE * grid.scale,
        right - left.x,
        grid.scale,
        z::HUD,
    );
    spawn_rows(commands, shown, &rows, grid, z::HUD);
}

fn show_hint_charge(
    game: Res<Game>,
    orientation: Res<Orientation>,
    mut lines: Query<(&HintCharge, &mut Sprite, &mut Visibility)>,
) {
    let charge = game.hint_charge();
    for (line, mut sprite, mut visibility) in &mut lines {
        let is_shown = charge < 1.0 && line.on == *orientation;
        visibility.set_if_neq(visible_if(is_shown));
        if is_shown {
            sprite.custom_size = Some(Vec2::new(line.width * charge, 2.0 * LINE));
        }
    }
}

fn show_and_hide(
    game: Res<Game>,
    orientation: Res<Orientation>,
    mut items: Query<(&Shown, &mut Visibility)>,
) {
    for (shown, mut visibility) in &mut items {
        visibility.set_if_neq(visible_if(shown.now(&game, *orientation)));
    }
}

fn update_score(
    game: Res<Game>,
    time: Res<Time>,
    mut scores: Query<(&mut Text2d, &mut ScoreText), Without<LevelText>>,
    mut levels: Query<&mut Text2d, With<LevelText>>,
) {
    let target = game.score() as f32;
    for (mut text, mut score) in &mut scores {
        // Count up to the new score, but drop to zero at once for a new game.
        let step = (target - score.shown) * (time.delta_secs() * 8.0).min(1.0);
        score.shown = if target - score.shown < 1.0 {
            target
        } else {
            score.shown + step.max(0.5)
        };
        set_text(&mut text, with_commas(score.shown as u32));
    }
    for mut level in &mut levels {
        set_text(&mut level, level_for(game.score()).to_string());
    }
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
