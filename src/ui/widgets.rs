//! What the interface is made of: text, rules, headings, and rows and buttons that can be pressed.

use super::{Shown, intro, places::Grid};
use crate::{
    Frame,
    game::{Action, Game, is_not_closing},
    window::{
        input::{Pointer, is_shift_held},
        layout::{Orientation, at, to_design},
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
pub const RULE: Color = Color::srgba(0.906, 0.898, 0.894, 0.18);
pub const ACCENT: Color = Color::srgb(0.0, 0.66, 0.71);
/// For what is urgent.
pub const ALERT: Color = Color::srgb(1.0, 0.42, 0.32);

pub const LINE: f32 = 2.0;
/// How far the light of an inverted row sticks out on both sides of its text.
const BLEED: f32 = 14.0;

/// The size of a large number, before scaling.
pub const NUMBER: f32 = 60.0;
const NUMBER_SPACING: f32 = 0.02;
/// The width of a letter of the built-in font, relative to its size.
const LETTER: f32 = 0.6;

/// An area around its place that can be clicked.
#[derive(Component)]
pub struct Button {
    action: Action,
    half_size: Vec2,
    /// Whether the pointer is over it, and it can be used.
    over: bool,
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

/// The colour of a text on a button while the pointer is elsewhere.
#[derive(Component)]
pub struct Ink(pub Color);

pub fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        press_buttons
            .run_if(is_not_closing.and_then(intro::is_over))
            .in_set(Frame::Buttons),
    )
    .add_systems(Update, light_buttons.in_set(Frame::Draw))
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

/// Avoids laying out text that has not changed.
pub fn set_text(text: &mut Mut<Text2d>, value: String) {
    if text.0 != value {
        text.0 = value;
    }
}

/// A horizontal line around `middle`.
fn rule(middle: Vec2, width: f32, z: f32) -> impl Bundle {
    (
        Sprite::from_color(RULE, Vec2::new(width, LINE)),
        at(middle, z),
    )
}

/// A small square, a title and a line that fills the rest of the width. `scale` makes all but the
/// width larger.
pub fn spawn_heading(
    commands: &mut Commands,
    shown: Shown,
    title: &str,
    left: Vec2,
    width: f32,
    scale: f32,
    z: f32,
) {
    let square = 11.0 * scale;
    let size = 20.0 * scale;
    const SPACING: f32 = 0.2;
    commands.spawn((
        shown,
        Sprite::from_color(MUTED, Vec2::splat(square)),
        at(left + Vec2::X * square / 2.0, z),
    ));
    let start = 2.0 * square;
    commands.spawn((
        shown,
        text(title, size, SPACING, MUTED),
        Anchor::CENTER_LEFT,
        at(left + Vec2::X * start, z),
    ));
    let end = start + title.len() as f32 * size * (LETTER + SPACING) + square;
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
    let (size, scale) = (grid.size, grid.scale);
    let above = Vec2::Y * size.y / 2.0;
    for (i, &(label, note, action)) in rows.iter().enumerate() {
        let middle = grid.middle(i);
        if i % grid.per_column == 0 {
            commands.spawn((shown, rule(middle - above, size.x, z)));
        }
        commands.spawn((shown, rule(middle + above, size.x, z)));
        let half = size.x / 2.0;
        // Over the rules.
        let place = at(middle, z + 1.0);
        let area = size + Vec2::new(2.0 * BLEED * scale, LINE);
        commands
            .spawn((shown, button(action, place, area)))
            .with_children(|row| {
                row.spawn((
                    Ink(INK),
                    text(label, 28.0 * scale, 0.08, INK),
                    Anchor::CENTER_LEFT,
                    Transform::from_xyz(-half, 0.0, 1.0),
                ));
                row.spawn((
                    Note,
                    Ink(MUTED),
                    text(note, 22.0 * scale, 0.02, MUTED),
                    Anchor::CENTER_RIGHT,
                    Transform::from_xyz(half, 0.0, 1.0),
                ));
            });
    }
}

/// A button that is invisible until the pointer is over it.
pub fn button(action: Action, place: Transform, size: Vec2) -> impl Bundle {
    (
        Button {
            action,
            half_size: size / 2.0,
            over: false,
        },
        Sprite::from_color(Color::NONE, size),
        place,
    )
}

/// Finds the button under the pointer, and claims the press if there is one.
fn press_buttons(
    game: Res<Game>,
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
                action => action,
            });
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
