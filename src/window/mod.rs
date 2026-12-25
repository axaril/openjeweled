//! The window: its `layout` and camera, the `input` from mouse and touch, and its `icon`.

#[cfg(not(target_arch = "wasm32"))]
mod icon;
pub mod input;
pub mod layout;

use bevy::prelude::*;

pub fn plugin(app: &mut App) {
    app.add_plugins((layout::plugin, input::plugin));
    #[cfg(not(target_arch = "wasm32"))]
    app.add_plugins(icon::plugin);
}
