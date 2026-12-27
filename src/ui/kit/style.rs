//! The colours and sizes that the whole interface shares. Sizes are before scaling.

use bevy::prelude::*;

/// The colour of text and of the row under the pointer.
pub const INK: Color = Color::srgb(0.906, 0.898, 0.894);
/// Text on such a row.
pub const INVERSE: Color = Color::BLACK;
/// Less important text.
pub const MUTED: Color = Color::srgb(0.659, 0.635, 0.620);
/// The lines between rows.
pub const RULE: Color = Color::srgba(0.906, 0.898, 0.894, 0.18);
pub const ACCENT: Color = Color::srgb(0.0, 0.66, 0.71);

/// How thick a line is. The same at every scale.
pub const LINE: f32 = 2.0;
/// Between the ends of a strip and what is on it.
pub const INSET: f32 = 24.0;
/// The size of the square before a title.
pub const SQUARE: f32 = 11.0;
/// How far the light of an inverted row sticks out on both sides of its text.
pub const BLEED: f32 = 14.0;

/// The size of a title, of the label of a button, and of the note at its end.
pub const TITLE: f32 = 20.0;
pub const LABEL: f32 = 28.0;
pub const NOTE: f32 = 22.0;
/// Between their letters, relative to the size.
pub const TITLE_SPACING: f32 = 0.2;
pub const LABEL_SPACING: f32 = 0.08;
pub const NOTE_SPACING: f32 = 0.02;

/// The size of a large number, and how far it is below its heading.
pub const NUMBER: f32 = 60.0;
pub const NUMBER_BELOW: f32 = 58.0;
pub const NUMBER_SPACING: f32 = 0.02;
/// The width of a letter of the built-in font, relative to its size.
pub const LETTER: f32 = 0.6;
