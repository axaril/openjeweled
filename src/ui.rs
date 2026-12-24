//! The score, level and buttons beside the board, or above and below it, the replay controls, the
//! menu, and the main menu in `title`. [`Places`] says where they are.
//!
//! The style is that of a plain web page: panels with thin borders, monospaced text, and lists of
//! rows between rules, where the row under the pointer is inverted.

mod debug;
mod panel;
mod title;
mod widgets;

use crate::{
    Frame,
    game::{Action, Game},
    layout::{
        BOARD, BOARD_SIZE, DESIGN, FOOTER, HEADER, Orientation, PANEL_GAP, SIDEBAR, VIEW_CENTER,
        at, visible_if, z,
    },
    sim::level_for,
};
use bevy::{prelude::*, sprite::Anchor};
use widgets::{ACCENT, INK, Ink, LINE, MUTED, button, spawn_heading, spawn_rows, text};

/// Between the edge of a panel and its text.
const PADDING: f32 = 44.0;
/// Between columns.
const GAP: f32 = 48.0;
/// How far a number is below its heading, before scaling.
const NUMBER_BELOW: f32 = 58.0;
/// The height of a button in a dialog, before scaling.
const DIALOG_ROW: f32 = 72.0;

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

/// A panel with a heading and one column of buttons.
pub struct Dialog {
    area: Rect,
    /// The left end of the heading.
    heading: Vec2,
    pub buttons: Grid,
}

/// Where everything is in one orientation. Positions of text are those of its left end.
pub struct Places {
    /// How much larger things are than in landscape. In portrait the view is narrower, and mostly
    /// that of a phone, where they must be large enough for a finger.
    scale: f32,
    /// The panel at the top, with the title, the score and the level.
    status: Rect,
    /// The panel at the bottom, with the buttons.
    controls: Rect,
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
    /// The button that opens the dialog of debug mode, which is described in `ui/debug.rs`.
    pub debug: Grid,
}

impl Places {
    pub const fn of(orientation: Orientation) -> Self {
        match orientation {
            Orientation::Landscape => Self::landscape(),
            Orientation::Portrait => Self::portrait(),
        }
    }

    const fn landscape() -> Self {
        const RIGHT: f32 = BOARD.x - PANEL_GAP;
        const LEFT: f32 = RIGHT - SIDEBAR + PADDING;
        const WIDTH: f32 = SIDEBAR - 2.0 * PADDING;
        const MIDDLE: f32 = RIGHT - SIDEBAR / 2.0;
        /// The top of the buttons. Release builds have no DEBUG.
        const BUTTONS: f32 = if cfg!(debug_assertions) { 784.0 } else { 884.0 };
        Self {
            scale: 1.0,
            status: Rect {
                min: Vec2::new(RIGHT - SIDEBAR, BOARD.y),
                max: Vec2::new(RIGHT, 500.0),
            },
            controls: Rect {
                min: Vec2::new(RIGHT - SIDEBAR, BUTTONS - 42.0),
                max: Vec2::new(RIGHT, BOARD.y + BOARD_SIZE),
            },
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
                first: Vec2::new(MIDDLE, 820.0),
                size: Vec2::new(WIDTH, 72.0),
                per_column: 1,
                scale: 1.0,
            },
        }
    }

    const fn portrait() -> Self {
        const SCALE: f32 = 1.5;
        const LEFT: f32 = BOARD.x + PADDING;
        const WIDTH: f32 = BOARD_SIZE - 2.0 * PADDING;
        const TOP: f32 = BOARD.y - PANEL_GAP - HEADER;
        const BOTTOM: f32 = BOARD.y + BOARD_SIZE + PANEL_GAP + FOOTER;
        const MIDDLE: f32 = BOARD.x + BOARD_SIZE / 2.0;
        /// Has room for millions.
        const SCORE: f32 = 592.0;
        const HALF: f32 = (WIDTH - GAP) / 2.0;
        const LEVEL: f32 = WIDTH - SCORE - GAP;
        Self {
            scale: SCALE,
            status: Rect {
                min: Vec2::new(BOARD.x, TOP),
                max: Vec2::new(BOARD.x + BOARD_SIZE, TOP + HEADER),
            },
            controls: Rect {
                min: Vec2::new(BOARD.x, BOTTOM - FOOTER),
                max: Vec2::new(BOARD.x + BOARD_SIZE, BOTTOM),
            },
            title: Vec2::new(LEFT, TOP + 62.0),
            score: Vec2::new(LEFT, TOP + 138.0),
            score_width: SCORE,
            level: Vec2::new(LEFT + SCORE + GAP, TOP + 138.0),
            level_width: LEVEL,
            buttons: Grid {
                first: Vec2::new(LEFT + HALF / 2.0, BOTTOM - FOOTER / 2.0),
                size: Vec2::new(HALF, 72.0 * SCALE),
                per_column: 1,
                scale: SCALE,
            },
            replay: Vec2::new(MIDDLE, BOTTOM + 64.0),
            middle: Vec2::new(MIDDLE, BOARD.y + BOARD_SIZE / 2.0),
            debug: Grid {
                // Beside the title.
                first: Vec2::new(LEFT + SCORE + GAP + LEVEL / 2.0, TOP + 62.0),
                size: Vec2::new(LEVEL, 76.0),
                per_column: 1,
                scale: 1.3,
            },
        }
    }

    /// The menu, which pauses the game.
    pub fn menu(&self) -> Dialog {
        self.dialog(self.middle, MENU.len())
    }

    /// The size of a dialog with room for so many buttons.
    fn dialog_size(&self, rows: usize) -> Vec2 {
        Vec2::new(460.0, 174.0 + DIALOG_ROW * rows as f32) * self.scale
    }

    /// Such a dialog, around `middle`.
    fn dialog(&self, middle: Vec2, rows: usize) -> Dialog {
        let size = self.dialog_size(rows);
        let area = Rect::from_center_size(middle, size);
        let below_top = |x: f32, y: f32| Vec2::new(x, area.min.y + y * self.scale);
        Dialog {
            area,
            heading: below_top(area.min.x + PADDING * self.scale, 67.0),
            buttons: Grid {
                first: below_top(middle.x, 157.0),
                size: Vec2::new(size.x - 2.0 * PADDING * self.scale, DIALOG_ROW * self.scale),
                per_column: rows,
                scale: self.scale,
            },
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
    /// In the main menu.
    Title,
    /// Visible outside the main menu, but only usable while playing.
    InGame,
    ReplayOffered,
    Replaying,
    Menu,
    /// The dialog of debug mode.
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
                When::Title => game.is_at_title(),
                When::InGame => !game.is_at_title(),
                When::ReplayOffered => game.replay_offered(),
                When::Replaying => game.is_replaying(),
                When::Menu => game.is_paused(),
                When::Debug => game.is_debugging(),
            }
    }

    fn usable(self, game: &Game, orientation: Orientation) -> bool {
        let needs_play = self.when == When::InGame;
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
    app.add_plugins((debug::plugin, panel::plugin, title::plugin, widgets::plugin))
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
    // Not for players: it is left out of release builds.
    if cfg!(debug_assertions) {
        let row = [("DEBUG", "G", Action::ToggleDebug)];
        spawn_rows(commands, shown, &row, &places.debug, z::HUD);
    }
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

/// What dims the game behind a dialog.
fn spawn_dimmer(commands: &mut Commands, shown: Shown, places: &Places) {
    commands.spawn((
        shown,
        // Large enough to dim windows of any shape.
        Sprite::from_color(Color::srgba(0.0, 0.0, 0.0, 0.55), DESIGN * 5.0),
        at(places.middle, z::DIALOG),
    ));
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
    spawn_dimmer(commands, shown, places);
    let z = z::DIALOG + 2.0;
    spawn_dialog(commands, shown, "PAUSED", &MENU, &places.menu(), z);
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
