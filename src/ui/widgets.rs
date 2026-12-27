//! What the interface is made of: text, rules, headings, and rows and buttons that can be pressed.

use super::{Shown, intro, panel, places::Grid};
use crate::{
    Frame,
    game::{Action, Game, SavedGame, is_not_closing},
    settings::Settings,
    window::{
        input::{Pointer, is_shift_held},
        layout::{MainCamera, Orientation, at, to_design, z},
    },
};
use bevy::{
    prelude::*,
    sprite::{Anchor, Text2dShadow},
    text::LetterSpacing,
};

/// The colour of text and of the row under the pointer.
pub const INK: Color = Color::srgb(0.906, 0.898, 0.894);
/// Text on such a row.
const INVERSE: Color = Color::BLACK;
/// Less important text.
pub const MUTED: Color = Color::srgb(0.659, 0.635, 0.620);
/// The lines between rows.
const RULE: Color = Color::srgba(0.906, 0.898, 0.894, 0.18);
pub const ACCENT: Color = Color::srgb(0.0, 0.66, 0.71);

pub const LINE: f32 = 2.0;
/// Between the ends of a strip and what is on it, before scaling.
pub const INSET: f32 = 24.0;
/// The size of the square before a title.
const SQUARE: f32 = 11.0;
/// How far the light of an inverted row sticks out on both sides of its text.
const BLEED: f32 = 14.0;

/// The size of a large number, before scaling.
pub const NUMBER: f32 = 60.0;
pub const NUMBER_SPACING: f32 = 0.02;
/// The width of a letter of the built-in font, relative to its size.
pub const LETTER: f32 = 0.6;

/// How quickly a button lights up and goes out, as a part of the way per second.
const LIGHT_HASTE: f32 = 16.0;

/// An area around its place that can be clicked.
#[derive(Component)]
pub struct Button {
    action: Action,
    half_size: Vec2,
    /// Whether the pointer is over it, and it can be used.
    over: bool,
    /// How far it is lit, from 0 to 1. Follows `over`.
    light: f32,
}

impl Button {
    pub fn action(&self) -> Action {
        self.action
    }

    /// `place` is where the button is now, as those of a dialog move.
    fn contains(&self, place: &Transform, p: Vec2) -> bool {
        let center = to_design(place.translation.xy());
        ((p - center) / self.half_size).abs().max_element() <= 1.0
    }
}

/// The less important text at the right end of a row.
#[derive(Component)]
pub struct Note;

/// The colour of a text or a square on a button while the pointer is elsewhere.
#[derive(Component)]
pub struct Ink(pub Color);

pub fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        press_buttons
            .run_if(is_not_closing.and_then(intro::is_over))
            .in_set(Frame::Buttons),
    )
    .add_systems(Update, (light_buttons, thicken_rules).in_set(Frame::Draw))
    .add_systems(
        PostUpdate,
        put_shadows_behind.before(TransformSystems::Propagate),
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
pub fn text(content: &str, size: f32, spacing: f32, color: Color) -> impl Bundle {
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

/// A large number, whose left end is at `place`.
pub fn number(content: &str, size: f32, place: Transform) -> impl Bundle {
    (
        text(content, size, NUMBER_SPACING, INK),
        Anchor::CENTER_LEFT,
        place,
    )
}

/// The size of a number of so many characters: `size`, or less if it would be wider than `width`.
pub fn fitting_size(characters: usize, size: f32, width: f32) -> f32 {
    size.min(width / (characters as f32 * (LETTER + NUMBER_SPACING)))
}

/// The next value on the way from one to another. `haste` is about the part of the way that it covers.
pub fn approach(from: f32, to: f32, haste: f32) -> f32 {
    // There at last.
    if (to - from).abs() < 0.001 {
        to
    } else {
        from + (to - from) * (1.0 - (-haste).exp())
    }
}

/// Avoids laying out text that has not changed.
pub fn set_text(text: &mut Mut<Text2d>, value: String) {
    if text.0 != value {
        text.0 = value;
    }
}

/// A line that is as wide as a pixel at least, or else it may fall between two of them.
#[derive(Component)]
struct Rule;

/// The picture may have fewer pixels than the window, see [`Settings::resolution`].
fn thicken_rules(
    settings: Res<Settings>,
    window: Single<&Window>,
    camera: Single<&Projection, With<MainCamera>>,
    mut rules: Query<&mut Transform, With<Rule>>,
) {
    let Projection::Orthographic(projection) = *camera else {
        return;
    };
    let pixels = window.physical_height() as f32 * settings.resolution.part();
    if pixels < 1.0 {
        return;
    }
    // A little more, for rounding.
    let pixel = 1.01 * projection.area.height() / pixels;
    let scale = (pixel / LINE).max(1.0);
    for mut place in &mut rules {
        if place.scale.y != scale {
            place.scale.y = scale;
        }
    }
}

/// A horizontal line around `middle`.
pub fn rule(middle: Vec2, width: f32, z: f32) -> impl Bundle {
    (
        Rule,
        Sprite::from_color(RULE, Vec2::new(width, LINE)),
        at(middle, z),
    )
}

const TITLE: f32 = 20.0;
const TITLE_SPACING: f32 = 0.2;

fn title_text(title: &str, scale: f32) -> impl Bundle {
    text(title, TITLE * scale, TITLE_SPACING, MUTED)
}

/// The small square before a title or a label, which begins twice its width further on.
fn square(scale: f32, left: Transform) -> impl Bundle {
    (
        Ink(MUTED),
        Sprite::from_color(MUTED, Vec2::splat(SQUARE * scale)),
        Anchor::CENTER_LEFT,
        left,
    )
}

/// What fills `area` from the left, see [`Filling::fill`].
#[derive(Component)]
pub struct Filling(Vec2);

pub fn filling(area: Rect, z: f32) -> impl Bundle {
    (
        Filling(area.size()),
        Sprite::from_color(ACCENT, Vec2::new(0.0, area.height())),
        Anchor::CENTER_LEFT,
        at(Vec2::new(area.min.x, area.center().y), z),
    )
}

impl Filling {
    /// `part` of the area, from 0 to 1.
    pub fn fill(&self, sprite: &mut Mut<Sprite>, part: f32, color: Color) {
        let size = Some(self.0 * Vec2::new(part, 1.0));
        if sprite.custom_size != size || sprite.color != color {
            sprite.custom_size = size;
            sprite.color = color;
        }
    }
}

/// A small square and a title. Returns how wide they are. `scale` makes them larger.
pub fn spawn_label(
    commands: &mut Commands,
    shown: Shown,
    title: &str,
    left: Vec2,
    scale: f32,
    z: f32,
) -> f32 {
    commands.spawn((shown, square(scale, at(left, z))));
    let start = 2.0 * SQUARE * scale;
    commands.spawn((
        shown,
        title_text(title, scale),
        Anchor::CENTER_LEFT,
        at(left + Vec2::X * start, z),
    ));
    start + title.len() as f32 * TITLE * scale * (LETTER + TITLE_SPACING)
}

/// The same with a line that fills the rest of the width.
pub fn spawn_heading(
    commands: &mut Commands,
    shown: Shown,
    title: &str,
    left: Vec2,
    width: f32,
    scale: f32,
    z: f32,
) {
    let end = spawn_label(commands, shown, title, left, scale, z) + SQUARE * scale;
    let middle = Vec2::new(left.x + (end + width) / 2.0, left.y);
    commands.spawn((shown, rule(middle, width - end, z)));
}

/// Buttons in one or more columns, each with a label and a note, with rules around them.
pub fn spawn_rows(
    commands: &mut Commands,
    shown: Shown,
    rows: &[(&str, &str, Action)],
    grid: &Grid,
    z: f32,
) {
    let size = grid.size;
    for (i, &row) in rows.iter().enumerate() {
        if i % grid.per_column == 0 {
            let above = grid.middle(i) - Vec2::Y * size.y / 2.0;
            commands.spawn((shown, rule(above, size.x, z)));
        }
        spawn_row(commands, shown, row, grid, i, z);
    }
}

/// One of those, with only the rule below it.
pub fn spawn_row(
    commands: &mut Commands,
    shown: Shown,
    (label, note, action): (&str, &str, Action),
    grid: &Grid,
    i: usize,
    z: f32,
) {
    let (size, scale, middle) = (grid.size, grid.scale, grid.middle(i));
    let below = middle + Vec2::Y * size.y / 2.0;
    commands.spawn((shown, rule(below, size.x, z)));
    let half = size.x / 2.0;
    // Over the rules.
    let place = at(middle, z + 1.0);
    let area = size + Vec2::new(2.0 * BLEED * scale, LINE);
    commands
        .spawn((shown, button(action, place, area)))
        .with_children(|row| {
            spawn_label_and_note(row, label, note, -half, half, scale);
        });
}

/// Buttons that are each a strip, with a square before the label.
pub fn spawn_strips(
    commands: &mut Commands,
    shown: Shown,
    rows: &[(&str, &str, Action)],
    grid: &Grid,
) {
    for (i, &(label, note, action)) in rows.iter().enumerate() {
        commands.spawn((shown, panel::button(grid.area(i))));
        commands
            .spawn((shown, button(action, at(grid.middle(i), z::HUD), grid.size)))
            .with_children(|strip| fill_strip(strip, label, note, grid));
    }
}

/// What looks like the first of those, but cannot be pressed.
pub fn spawn_caption(commands: &mut Commands, shown: Shown, label: &str, grid: &Grid, z: f32) {
    commands
        .spawn((shown, panel::strip_at(grid.area(0), z)))
        .with_children(|strip| fill_strip(strip, label, "", grid));
}

fn fill_strip(strip: &mut ChildSpawnerCommands, label: &str, note: &str, grid: &Grid) {
    let end = grid.size.x / 2.0 - INSET * grid.scale;
    strip.spawn(square(grid.scale, Transform::from_xyz(-end, 0.0, 1.0)));
    let left = 2.0 * SQUARE * grid.scale - end;
    spawn_label_and_note(strip, label, note, left, end, grid.scale);
}

/// What is on a button, from `left` to `right` of its middle.
fn spawn_label_and_note(
    row: &mut ChildSpawnerCommands,
    label: &str,
    note: &str,
    left: f32,
    right: f32,
    scale: f32,
) {
    row.spawn((
        Ink(INK),
        text(label, 28.0 * scale, 0.08, INK),
        Anchor::CENTER_LEFT,
        Transform::from_xyz(left, 0.0, 1.0),
    ));
    row.spawn((
        Note,
        Ink(MUTED),
        text(note, 22.0 * scale, 0.02, MUTED),
        Anchor::CENTER_RIGHT,
        Transform::from_xyz(right, 0.0, 1.0),
    ));
}

/// A button that is invisible until the pointer is over it.
pub fn button(action: Action, place: Transform, size: Vec2) -> impl Bundle {
    (
        Button {
            action,
            half_size: size / 2.0,
            over: false,
            light: 0.0,
        },
        Sprite::from_color(Color::NONE, size),
        place,
    )
}

/// Finds the button under the pointer, and claims the press if there is one.
fn press_buttons(
    game: Res<Game>,
    saved: Res<SavedGame>,
    orientation: Res<Orientation>,
    mut pointer: ResMut<Pointer>,
    keys: Res<ButtonInput<KeyCode>>,
    mut buttons: Query<(&mut Button, &Shown, &Transform)>,
    mut actions: MessageWriter<Action>,
) {
    let shift = is_shift_held(&keys);
    for (mut button, shown, place) in &mut buttons {
        let over = shown.usable(&game, *orientation)
            && pointer.position.is_some_and(|p| button.contains(place, p));
        button.over = over;
        if over && pointer.just_pressed {
            pointer.just_pressed = false;
            actions.write(match button.action {
                Action::Prepare(setup) if shift => Action::Queue(setup),
                Action::Choose(variant) => saved.choose(variant),
                action => action,
            });
        }
    }
}

/// Inverts the button under the pointer, and turns the others back, both smoothly.
fn light_buttons(
    game: Res<Game>,
    time: Res<Time<Real>>,
    mut buttons: Query<(&mut Button, &mut Sprite, &Children)>,
    mut inks: Query<(&Ink, Option<&mut TextColor>, Option<&mut Sprite>), Without<Button>>,
) {
    for (mut button, mut sprite, children) in &mut buttons {
        let target = if button.over { 1.0 } else { 0.0 };
        let light = approach(button.light, target, LIGHT_HASTE * time.delta_secs());
        button.light = light;
        let ground = INK.with_alpha(light);
        if sprite.color != ground {
            sprite.color = ground;
        }
        let is_charging = button.action == Action::Hint && game.hint_charge() < 1.0;
        for &child in children {
            let Ok((ink, text, square)) = inks.get_mut(child) else {
                continue;
            };
            let unlit = if is_charging { MUTED } else { ink.0 };
            let color = unlit.mix(&INVERSE, light);
            if let Some(mut text) = text {
                text.set_if_neq(TextColor(color));
            }
            if let Some(mut square) = square
                && square.color != color
            {
                square.color = color;
            }
        }
    }
}
