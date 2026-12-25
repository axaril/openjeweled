//! The explosion of a flame gem, drawn by `blast.wesl`.

use crate::graphics::material::premultiplied_material;
use bevy::{
    asset::embedded_asset, prelude::*, render::render_resource::AsBindGroup,
    sprite_render::Material2dPlugin,
};

/// From the middle to the side of the square it is drawn on, in cells. The shader stays
/// inside it.
const HALF_SIZE: f32 = 3.0;

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "blast.wesl");
    app.add_plugins(Material2dPlugin::<BlastMaterial>::default());
}

/// All explosions share one. What differs between them is in the tag, see [`pack`](super::burst::pack).
#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct BlastMaterial {}

premultiplied_material!(BlastMaterial, vertex + fragment "graphics/effects/specials/blast.wesl");

/// What every explosion is drawn on. 1 unit is a cell; see [`SCALE`](super::burst::SCALE).
pub fn quad() -> Mesh {
    Rectangle::new(2.0 * HALF_SIZE, 2.0 * HALF_SIZE).into()
}
