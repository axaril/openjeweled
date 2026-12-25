//! The making of a lightning gem, drawn by `charge.wesl`.

use crate::graphics::material::premultiplied_material;
use bevy::{
    asset::embedded_asset, prelude::*, render::render_resource::AsBindGroup,
    sprite_render::Material2dPlugin,
};

/// From the middle to the side of the square it is drawn on, in cells. The shader stays
/// inside it.
const HALF_SIZE: f32 = 1.8;

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "charge.wesl");
    app.add_plugins(Material2dPlugin::<ChargeMaterial>::default());
}

/// Those of one colour share one. What else differs is in the tag, see [`pack`](super::burst::pack).
#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct ChargeMaterial {
    /// The colour of its glow, linear.
    #[uniform(0)]
    tint: Vec4,
}

impl ChargeMaterial {
    /// `color` is that of the gem.
    pub fn new(color: Color) -> Self {
        Self {
            tint: color.to_linear().to_vec4(),
        }
    }
}

premultiplied_material!(ChargeMaterial, vertex + fragment "graphics/effects/specials/charge.wesl");

/// What it is drawn on. 1 unit is a cell; see [`SCALE`](super::burst::SCALE).
pub fn quad() -> Mesh {
    Rectangle::new(2.0 * HALF_SIZE, 2.0 * HALF_SIZE).into()
}
