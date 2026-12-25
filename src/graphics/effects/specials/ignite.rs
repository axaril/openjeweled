//! The making of a flame gem, drawn by `ignite.wesl`.

use crate::graphics::material::premultiplied_material;
use bevy::{
    asset::embedded_asset, prelude::*, render::render_resource::AsBindGroup,
    sprite_render::Material2dPlugin,
};

/// From the middle to the side of the square it is drawn on, in cells. The shader stays
/// inside it.
const HALF_SIZE: f32 = 1.8;

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "ignite.wesl");
    app.add_plugins(Material2dPlugin::<IgniteMaterial>::default());
}

/// All of them share one. What differs between them is in the tag, see [`pack`](super::burst::pack).
#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct IgniteMaterial {}

premultiplied_material!(IgniteMaterial, vertex + fragment "graphics/effects/specials/ignite.wesl");

/// What it is drawn on. 1 unit is a cell; see [`SCALE`](super::burst::SCALE).
pub fn quad() -> Mesh {
    Rectangle::new(2.0 * HALF_SIZE, 2.0 * HALF_SIZE).into()
}
