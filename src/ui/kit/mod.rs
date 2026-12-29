//! What every screen is made of. Nothing here knows what is on them, only that all wait for the intro and
//! that there is a board, whose panel is here too. A screen says what it has with
//! [`Row`]s, where with a [`Grid`](super::places::Grid) or a [`Dialog`](super::places::Dialog), and when with
//! [`Shown`](super::shown::Shown), and a [`Painter`] spawns it.
//!
//! `style` has the colours and sizes, `text`, `button` and `panel` the basic parts, and `paint` puts them
//! together. `accordion` unfolds the sections of a dialog, `motion` has the curves that things move
//! along, and `format` turns numbers into words.

pub mod accordion;
mod button;
mod format;
mod motion;
mod paint;
pub mod panel;
mod style;
mod text;

pub use button::{Button, Notes, Row};
pub use format::{clock, with_commas};
pub use motion::{LONGEST_FRAME, approach, ease_out, overshoot};
pub use paint::{Filling, Painter, filling, spawn_dialog};
pub use style::*;
pub use text::{fitting_size, set_text, shadow, text};

use bevy::prelude::*;

pub fn plugin(app: &mut App) {
    app.add_plugins((
        accordion::plugin,
        button::plugin,
        paint::plugin,
        panel::plugin,
        text::plugin,
    ));
}
