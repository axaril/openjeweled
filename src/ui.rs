//! Everything around the board: score, level, buttons, replay controls and the menu.

mod console;
mod score;

use crate::{
    Frame,
    game::{Action, Game},
    input::Pointer,
    layout::{BOARD, BOARD_SIZE, DESIGN, VIEW_CENTER, at, to_design, z},
    sim::{Setup, level_for},
};
use bevy::{prelude::*, sprite::Text2dShadow};

const BOARD_MIDDLE: f32 = BOARD.x + BOARD_SIZE / 2.0;

// The middles of the score, the level and the buttons.
const SCORE: Vec2 = Vec2::new(410.0, 98.0);
const LEVEL: Vec2 = Vec2::new(410.0, 230.0);
pub const HINT: Vec2 = Vec2::new(410.0, 855.0);
pub const MENU: Vec2 = Vec2::new(410.0, 1025.0);
/// Just below the board, so that it covers no gems.
pub const REPLAY: Vec2 = Vec2::new(BOARD_MIDDLE, 1106.0);
pub const RESUME: Vec2 = Vec2::new(VIEW_CENTER.x, VIEW_CENTER.y - 60.0);
/// The first of the buttons of debug mode, to the right of the board. The others are below.
pub const DEBUG: Vec2 = Vec2::new(1815.0, 420.0);
pub const DEBUG_SPACING: f32 = 80.0;
/// The sign shown during a replay.
const BADGE_Y: f32 = 100.0;
const HINT_RADIUS: f32 = 93.0;
const MENU_RADIUS: f32 = 52.0;

/// An area that can be clicked, in design space.
#[derive(Component)]
struct Button {
    action: Action,
    center: Vec2,
    half_size: Vec2,
    /// An ellipse, not a rectangle.
    round: bool,
    /// Whether the pointer is over it, and it can be used.
    over: bool,
}

impl Button {
    fn contains(&self, p: Vec2) -> bool {
        let offset = (p - self.center) / self.half_size;
        if self.round {
            offset.length() <= 1.0
        } else {
            offset.abs().max_element() <= 1.0
        }
    }
}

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

/// Swaps the image while the pointer is over the button. For buttons that are images.
#[derive(Component)]
struct Hover {
    normal: Handle<Image>,
    over: Handle<Image>,
}

#[derive(Component)]
struct ScoreText {
    /// Counts up to the score.
    shown: f32,
}

#[derive(Component)]
struct LevelText;

/// The blinking sign over a replay.
#[derive(Component)]
struct ReplayBadge;

pub fn plugin(app: &mut App) {
    app.add_plugins((score::plugin, console::plugin))
        .add_systems(
            Startup,
            (spawn_hud, spawn_replay_controls, spawn_menu, spawn_debug),
        )
        .add_systems(Update, press_buttons.in_set(Frame::Buttons))
        .add_systems(
            PostUpdate,
            put_shadows_behind.before(TransformSystems::Propagate),
        )
        .add_systems(
            Update,
            (show_and_hide, update_score, blink_badge)
                .chain()
                .in_set(Frame::Draw),
        );
}

/// Bevy draws a text and its shadow at the same depth, in any order. Leaning the text a little,
/// too little to see, puts the shadow behind it, as that is lower down.
fn put_shadows_behind(mut texts: Query<&mut Transform, Added<Text2dShadow>>) {
    for mut transform in &mut texts {
        transform.rotate_local_x(0.01);
    }
}

fn text(content: &str, size: f32) -> impl Bundle {
    (
        Text2d::new(content),
        TextFont {
            font_size: FontSize::Px(size),
            ..default()
        },
        Text2dShadow {
            offset: Vec2::new(2.0, -2.0),
            color: Color::srgba(0.0, 0.0, 0.0, 0.8),
        },
    )
}

/// The writing on what `score` and `console` draw, and the buttons.
fn spawn_hud(mut commands: Commands) {
    commands.spawn((
        ScoreText { shown: 0.0 },
        text("0", 40.0),
        at(SCORE.x, SCORE.y, z::HUD + 0.5),
    ));
    commands.spawn((
        LevelText,
        text("1", 38.0),
        at(LEVEL.x, LEVEL.y, z::HUD + 0.5),
    ));
    for (label, size, action, center, radius) in [
        ("HINT", 50.0, Action::Hint, HINT, HINT_RADIUS),
        ("MENU", 28.0, Action::OpenMenu, MENU, MENU_RADIUS),
    ] {
        commands.spawn((
            Shown::InGame,
            round_button(action, center, Vec2::splat(2.0 * radius)),
            text(label, size),
            at(center.x, center.y, z::HUD + 0.5),
        ));
    }
}

fn round_button(action: Action, center: Vec2, size: Vec2) -> Button {
    Button {
        action,
        center,
        half_size: size / 2.0,
        round: true,
        over: false,
    }
}

/// The picture of a button: two frames from a folder in `art/ui`.
fn picture(assets: &AssetServer, folder: &str, normal: &str, over: &str) -> (Hover, Sprite) {
    let load = |frame: &str| assets.load(format!("art/ui/{folder}/{frame}.png"));
    let normal: Handle<Image> = load(normal);
    let hover = Hover {
        normal: normal.clone(),
        over: load(over),
    };
    (hover, Sprite::from_image(normal))
}

/// The button that offers a replay, and what is shown during one.
fn spawn_replay_controls(mut commands: Commands, assets: Res<AssetServer>) {
    commands.spawn((
        Shown::ReplayOffered,
        Sprite::from_image(assets.load("art/ui/in_game/replay_widget.png")),
        at(REPLAY.x, REPLAY.y, z::HUD),
    ));
    commands.spawn((
        Shown::ReplayOffered,
        round_button(Action::Replay, REPLAY, Vec2::new(230.0, 50.0)),
        picture(&assets, "in_game/replay_button_frames", "00", "01"),
        at(REPLAY.x, REPLAY.y, z::HUD + 0.1),
    ));

    // Dark strips behind the badge and the text.
    for (y, size) in [
        (BADGE_Y, Vec2::new(380.0, 74.0)),
        (REPLAY.y, Vec2::new(280.0, 46.0)),
    ] {
        commands.spawn((
            Shown::Replaying,
            Sprite::from_color(Color::srgba(0.0, 0.0, 0.0, 0.7), size),
            at(BOARD_MIDDLE, y, z::POPUPS + 1.5),
        ));
    }
    commands.spawn((
        Shown::Replaying,
        ReplayBadge,
        Sprite::from_image(assets.load("art/ui/replay.png")),
        at(BOARD_MIDDLE, BADGE_Y, z::POPUPS + 2.0),
    ));
    commands.spawn((
        Shown::Replaying,
        text("Click to skip", 30.0),
        at(REPLAY.x, REPLAY.y, z::POPUPS + 2.0),
    ));
}

fn spawn_menu(mut commands: Commands, assets: Res<AssetServer>) {
    let middle = VIEW_CENTER;
    commands.spawn((
        Shown::Menu,
        // Large enough to dim windows of any shape.
        Sprite::from_color(Color::srgba(0.0, 0.0, 0.0, 0.55), DESIGN * 5.0),
        at(middle.x, middle.y, z::DIALOG),
    ));
    commands.spawn((
        Shown::Menu,
        Sprite::from_image(assets.load("art/ui/dialog/background.png")),
        at(middle.x, middle.y, z::DIALOG + 1.0),
    ));
    commands.spawn((
        Shown::Menu,
        text("Begilded", 34.0),
        at(middle.x, middle.y - 160.0, z::DIALOG + 2.0),
    ));

    let items = [
        ("Resume", Action::Resume),
        ("New Game", Action::NewGame),
        // A web page has nothing to quit to.
        #[cfg(not(target_arch = "wasm32"))]
        ("Quit", Action::Quit),
    ];
    for (i, (label, action)) in items.into_iter().enumerate() {
        let center = RESUME + Vec2::Y * 90.0 * i as f32;
        let place = at(center.x, center.y, z::DIALOG + 2.0);
        let size = Vec2::new(250.0, 81.0);
        spawn_labelled(
            &mut commands,
            &assets,
            Shown::Menu,
            action,
            label,
            place,
            size,
        );
    }
}

/// What debug mode can prepare.
fn spawn_debug(mut commands: Commands, assets: Res<AssetServer>) {
    commands.spawn((
        Shown::Debug,
        text("Debug", 30.0),
        at(DEBUG.x, DEBUG.y - 65.0, z::HUD),
    ));
    let items = [
        ("1 Flame", Setup::Flame),
        ("2 Lightning", Setup::Lightning),
        ("3 Five", Setup::Five),
    ];
    for (i, (label, setup)) in items.into_iter().enumerate() {
        let place = at(DEBUG.x, DEBUG.y + DEBUG_SPACING * i as f32, z::HUD);
        let size = Vec2::new(200.0, 56.0);
        let action = Action::Prepare(setup);
        spawn_labelled(
            &mut commands,
            &assets,
            Shown::Debug,
            action,
            label,
            place,
            size,
        );
    }
}

/// A button with a label, which grows with the button.
fn spawn_labelled(
    commands: &mut Commands,
    assets: &AssetServer,
    shown: Shown,
    action: Action,
    label: &str,
    place: Transform,
    size: Vec2,
) {
    let (hover, sprite) = picture(assets, "dialog/button_frames", "00", "02");
    commands.spawn((
        shown,
        Button {
            action,
            center: to_design(place.translation.xy()),
            half_size: size / 2.0,
            round: false,
            over: false,
        },
        hover,
        Sprite {
            custom_size: Some(size),
            ..sprite
        },
        place,
    ));
    commands.spawn((
        shown,
        text(label, size.y * 0.4),
        place.with_translation(place.translation + Vec3::Z),
    ));
}

/// Finds the button under the pointer, and claims the press if there is one.
fn press_buttons(
    game: Res<Game>,
    mut pointer: ResMut<Pointer>,
    mut buttons: Query<(&mut Button, &Shown, Option<(&Hover, &mut Sprite)>)>,
    mut actions: MessageWriter<Action>,
) {
    for (mut button, shown, image) in &mut buttons {
        let over = shown.usable(&game) && pointer.position.is_some_and(|p| button.contains(p));
        button.over = over;
        if let Some((hover, mut sprite)) = image {
            let image = if over { &hover.over } else { &hover.normal };
            if sprite.image != *image {
                sprite.image = image.clone();
            }
        }
        if over && pointer.just_pressed {
            pointer.just_pressed = false;
            actions.write(button.action);
        }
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

fn blink_badge(time: Res<Time>, mut badge: Single<&mut Sprite, With<ReplayBadge>>) {
    let alpha = 0.8 + 0.2 * (time.elapsed_secs() * 5.0).sin();
    badge.color.set_alpha(alpha);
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
