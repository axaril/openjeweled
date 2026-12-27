//! The interface. `kit` has what all of it is made of, and [`Places`] says where everything is.
//! `shown` says when, and `dialog` moves the dialogs in and out.
//!
//! Each of the others is a part of the screen. Beside the board, or above and below it, `status` has the
//! score, level and buttons, `counts` what the moves under way add up to, `meter` the bars, `poker` all that a game of that has and `replay`
//! the replay controls. `title` is the main menu, which `intro` opens. Of the dialogs, `menu` pauses the game,
//! `result` has its result, and there are `settings` and `debug`.
//!
//! The style is that of a plain web page: monospaced text, dark strips with thin borders, and
//! dialogs with rows between rules. The button under the pointer is inverted, and what can be used is
//! faintly lit around it.

mod counts;
mod debug;
mod dialog;
mod intro;
mod kit;
mod menu;
mod meter;
mod name;
mod places;
mod poker;
mod replay;
mod result;
mod settings;
mod shown;
mod status;
mod title;

pub use intro::{Cue, Intro, Unready};
pub use places::Places;

use bevy::prelude::*;

pub fn plugin(app: &mut App) {
    app.add_plugins((
        kit::plugin,
        counts::plugin,
        dialog::plugin,
        intro::plugin,
        menu::plugin,
        meter::plugin,
        name::plugin,
        poker::plugin,
        replay::plugin,
        result::plugin,
        settings::plugin,
        status::plugin,
        title::plugin,
    ));
    // Not for players: it is left out of release builds.
    if cfg!(debug_assertions) {
        app.add_plugins(debug::plugin);
    }
}
