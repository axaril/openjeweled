//! Monospaced text.

use super::style::{LETTER, NUMBER_SPACING};
use bevy::{prelude::*, sprite::Text2dShadow, text::LetterSpacing};

pub fn plugin(app: &mut App) {
    app.add_systems(
        PostUpdate,
        put_shadows_behind.before(TransformSystems::Propagate),
    );
}

/// `spacing` between the letters is relative to the size.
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

/// A black shadow for text of this size, `distance` away to the right and down, relative to the size.
pub fn shadow(size: f32, distance: f32, alpha: f32) -> Text2dShadow {
    Text2dShadow {
        offset: Vec2::new(distance, -distance) * size,
        color: Color::BLACK.with_alpha(alpha),
    }
}

/// Bevy draws a text and its shadow at the same depth, in any order. Leaning the text a little,
/// too little to see, puts the shadow behind it, as that is lower down.
fn put_shadows_behind(mut texts: Query<&mut Transform, Added<Text2dShadow>>) {
    for mut transform in &mut texts {
        transform.rotate_local_x(0.01);
    }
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
