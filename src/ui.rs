//! The sidebar with the score, level and buttons, the replay controls and the menu.
//!
//! The style is that of a plain web page: panels with thin borders, monospaced text, and lists of
//! rows between rules, where the row under the pointer is inverted.

mod panel;

use crate::{
    Frame,
    game::{Action, Game},
    input::Pointer,
    layout::{BOARD, BOARD_SIZE, DESIGN, SIDEBAR, VIEW_CENTER, at, to_design, z},
    sim::{Setup, level_for},
};
use bevy::{
    prelude::*,
    sprite::{Anchor, Text2dShadow},
    text::LetterSpacing,
};

/// The colour of text and of the row under the pointer.
const INK: Color = Color::srgb(0.906, 0.898, 0.894);
/// Text on such a row.
const INVERSE: Color = Color::BLACK;
/// Less important text.
const MUTED: Color = Color::srgb(0.659, 0.635, 0.620);
/// The lines between rows.
const RULE: Color = Color::srgba(0.906, 0.898, 0.894, 0.18);
const ACCENT: Color = Color::srgb(0.0, 0.66, 0.71);

const LINE: f32 = 2.0;
/// How far the light of an inverted row sticks out on both sides of its text.
const BLEED: f32 = 14.0;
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
pub const MENU: Vec2 = Vec2::new(SIDEBAR_MIDDLE, HINT.y + ROW);
/// Just below the board, so that it covers no gems.
pub const REPLAY: Vec2 = Vec2::new(BOARD.x + BOARD_SIZE / 2.0, 1118.0);
pub const RESUME: Vec2 = Vec2::new(VIEW_CENTER.x, VIEW_CENTER.y - 38.0);
/// The first of the buttons of debug mode. The others are below.
pub const DEBUG: Vec2 = Vec2::new(SIDEBAR_MIDDLE, 595.0);
pub const DEBUG_SPACING: f32 = 58.0;
/// The height of the other rows.
const ROW: f32 = 72.0;

/// An area that can be clicked, in design space.
#[derive(Component)]
struct Button {
    action: Action,
    center: Vec2,
    half_size: Vec2,
    /// Whether the pointer is over it, and it can be used.
    over: bool,
}

impl Button {
    fn contains(&self, p: Vec2) -> bool {
        ((p - self.center) / self.half_size).abs().max_element() <= 1.0
    }
}

/// The colour of a text on a button while the pointer is elsewhere.
#[derive(Component)]
struct Ink(Color);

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
    app.add_plugins(panel::plugin)
        .add_systems(
            Startup,
            (
                spawn_sidebar,
                spawn_replay_controls,
                spawn_menu,
                spawn_debug,
            ),
        )
        .add_systems(Update, press_buttons.in_set(Frame::Buttons))
        .add_systems(
            PostUpdate,
            put_shadows_behind.before(TransformSystems::Propagate),
        )
        .add_systems(
            Update,
            (show_and_hide, light_buttons, show_hint_charge, update_score).in_set(Frame::Draw),
        );
}

/// Bevy draws a text and its shadow at the same depth, in any order. Leaning the text a little,
/// too little to see, puts the shadow behind it, as that is lower down.
fn put_shadows_behind(mut texts: Query<&mut Transform, Added<Text2dShadow>>) {
    for mut transform in &mut texts {
        transform.rotate_local_x(0.01);
    }
}

/// Monospaced text. `spacing` between the letters is relative to the size.
fn text(content: &str, size: f32, spacing: f32, color: Color) -> impl Bundle {
    (
        Text2d::new(content),
        TextFont {
            font_size: FontSize::Px(size),
            ..default()
        },
        LetterSpacing::Px(size * spacing),
        TextColor(color),
    )
}

/// A horizontal line around `middle`.
fn rule(middle: Vec2, width: f32, z: f32) -> impl Bundle {
    (
        Sprite::from_color(RULE, Vec2::new(width, LINE)),
        at(middle.x, middle.y, z),
    )
}

/// A small square, a title and a line that fills the rest of the width.
fn spawn_heading(
    commands: &mut Commands,
    shown: Shown,
    title: &str,
    left: Vec2,
    width: f32,
    z: f32,
) {
    const SQUARE: f32 = 11.0;
    const SIZE: f32 = 20.0;
    const SPACING: f32 = 0.2;
    /// The width of a letter of the built-in font, relative to its size.
    const LETTER: f32 = 0.6;
    commands.spawn((
        shown,
        Sprite::from_color(MUTED, Vec2::splat(SQUARE)),
        at(left.x + SQUARE / 2.0, left.y, z),
    ));
    let start = 2.0 * SQUARE;
    commands.spawn((
        shown,
        text(title, SIZE, SPACING, MUTED),
        Anchor::CENTER_LEFT,
        at(left.x + start, left.y, z),
    ));
    let end = start + title.len() as f32 * SIZE * (LETTER + SPACING) + SQUARE;
    let middle = Vec2::new(left.x + (end + width) / 2.0, left.y);
    commands.spawn((shown, rule(middle, width - end, z)));
}

fn spawn_sidebar(mut commands: Commands) {
    commands.spawn((
        text("OPENJEWELED", 58.0, 0.12, INK),
        Anchor::CENTER_LEFT,
        at(LEFT, TITLE_Y, z::HUD),
    ));
    for (title, y) in [("SCORE", SCORE_Y), ("LEVEL", LEVEL_Y)] {
        let left = Vec2::new(LEFT, y);
        spawn_heading(&mut commands, Shown::InGame, title, left, WIDTH, z::HUD);
    }
    commands.spawn((
        ScoreText { shown: 0.0 },
        text("0", 60.0, 0.02, INK),
        Anchor::CENTER_LEFT,
        at(LEFT, SCORE_Y + NUMBER_BELOW, z::HUD),
    ));
    commands.spawn((
        LevelText,
        text("1", 60.0, 0.02, INK),
        Anchor::CENTER_LEFT,
        at(LEFT, LEVEL_Y + NUMBER_BELOW, z::HUD),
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
        at(LEFT, HINT.y + ROW / 2.0, z::HUD + 0.5),
        Visibility::Hidden,
    ));
}

/// A list of buttons, each with a label and a note, with rules around them. `first` is the middle
/// of the first one.
fn spawn_rows(
    commands: &mut Commands,
    shown: Shown,
    rows: &[(&str, &str, Action)],
    first: Vec2,
    size: Vec2,
    z: f32,
) {
    let above = Vec2::Y * size.y / 2.0;
    commands.spawn((shown, rule(first - above, size.x, z)));
    for (i, &(label, note, action)) in rows.iter().enumerate() {
        let middle = first + Vec2::Y * size.y * i as f32;
        commands.spawn((shown, rule(middle + above, size.x, z)));
        let half = size.x / 2.0;
        // Over the rules.
        let place = at(middle.x, middle.y, z + 1.0);
        let area = size + Vec2::new(2.0 * BLEED, LINE);
        commands
            .spawn((shown, button(action, place, area)))
            .with_children(|row| {
                row.spawn((
                    Ink(INK),
                    text(label, 28.0, 0.08, INK),
                    Anchor::CENTER_LEFT,
                    Transform::from_xyz(-half, 0.0, 1.0),
                ));
                row.spawn((
                    Ink(MUTED),
                    text(note, 22.0, 0.02, MUTED),
                    Anchor::CENTER_RIGHT,
                    Transform::from_xyz(half, 0.0, 1.0),
                ));
            });
    }
}

/// A button that is invisible until the pointer is over it.
fn button(action: Action, place: Transform, size: Vec2) -> impl Bundle {
    (
        Button {
            action,
            center: to_design(place.translation.xy()),
            half_size: size / 2.0,
            over: false,
        },
        Sprite::from_color(Color::NONE, size),
        place,
    )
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
            at(REPLAY.x, REPLAY.y, z),
        ));
        commands.spawn((
            shown,
            Sprite::from_color(Color::BLACK, SIZE),
            at(REPLAY.x, REPLAY.y, z + 0.1),
        ));
        let label = (
            Ink(INK),
            text(label, 24.0, 0.08, INK),
            Transform::from_xyz(0.0, 0.0, 0.1),
        );
        let place = at(REPLAY.x, REPLAY.y, z + 0.2);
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
        at(middle.x, middle.y, z::DIALOG),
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
    ];
    let size = Vec2::new(WIDTH, DEBUG_SPACING);
    spawn_rows(&mut commands, Shown::Debug, &rows, DEBUG, size, z::HUD);
}

/// Finds the button under the pointer, and claims the press if there is one.
fn press_buttons(
    game: Res<Game>,
    mut pointer: ResMut<Pointer>,
    mut buttons: Query<(&mut Button, &Shown)>,
    mut actions: MessageWriter<Action>,
) {
    for (mut button, shown) in &mut buttons {
        let over = shown.usable(&game) && pointer.position.is_some_and(|p| button.contains(p));
        button.over = over;
        if over && pointer.just_pressed {
            pointer.just_pressed = false;
            actions.write(button.action);
        }
    }
}

/// Inverts the button under the pointer.
fn light_buttons(
    game: Res<Game>,
    mut buttons: Query<(&Button, &mut Sprite, &Children)>,
    mut texts: Query<(&Ink, &mut TextColor)>,
) {
    for (button, mut sprite, children) in &mut buttons {
        let ground = if button.over { INK } else { Color::NONE };
        if sprite.color != ground {
            sprite.color = ground;
        }
        let is_charging = button.action == Action::Hint && game.hint_charge() < 1.0;
        for &child in children {
            if let Ok((ink, mut color)) = texts.get_mut(child) {
                color.set_if_neq(TextColor(if button.over {
                    INVERSE
                } else if is_charging {
                    MUTED
                } else {
                    ink.0
                }));
            }
        }
    }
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
