//! What is drawn, apart from the interface: the `background`, the `board`, the `gem`s on it and the
//! `effects`. `material` is what their shaders share, and those of the interface as well.

pub mod background;
mod board;
pub mod effects;
pub mod gem;
pub mod material;
mod resolution;
mod smoothing;

use crate::window::layout::{VIEW_CENTER, at, z};
use bevy::prelude::*;

/// Drawn at the start, while the window is still black, and then taken away by `ui/intro.rs`. The browser
/// compiles a shader when something is first drawn with it, and the game would halt for that
/// in the middle of play.
#[derive(Component)]
pub struct Rehearsing;

/// Something that is not in view in the main menu, to be drawn once in advance. `size` is that of 1 unit.
pub fn rehearsal<M: bevy::sprite_render::Material2d>(
    mesh: &Handle<Mesh>,
    material: &Handle<M>,
    size: f32,
) -> impl Bundle + use<M> {
    (
        Rehearsing,
        Mesh2d(mesh.clone()),
        MeshMaterial2d(material.clone()),
        at(VIEW_CENTER, z::SHARDS).with_scale(Vec3::new(size, size, 1.0)),
    )
}

pub fn plugin(app: &mut App) {
    app.add_plugins((
        background::plugin,
        material::plugin,
        gem::plugin,
        board::plugin,
        effects::plugin,
        resolution::plugin,
        smoothing::plugin,
    ));
}
