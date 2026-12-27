//! The lightning around a lightning gem, drawn by `lightning.wesl`.

use super::{
    GEM_COLORS,
    aura::{Aura, Edge},
};
use crate::graphics::material::premultiplied_material;
use bevy::{
    asset::embedded_asset, prelude::*, render::render_resource::AsBindGroup,
    sprite_render::Material2dPlugin,
};

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "lightning.wesl");
    app.add_plugins(Material2dPlugin::<LightningMaterial>::default());
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct LightningMaterial {
    #[uniform(0)]
    edge: Edge,
    /// The colour of its glow, linear.
    #[uniform(1)]
    tint: Vec4,
}

impl Aura for LightningMaterial {
    /// In front, as it comes out of the face of the gem. But behind the fire of a supernova gem,
    /// which has both, as its white-hot band would hide the flames.
    const DEPTH: f32 = 0.05;

    fn around(edge: Edge, color: usize) -> Self {
        Self {
            edge,
            tint: GEM_COLORS[color].to_linear().to_vec4(),
        }
    }
}

premultiplied_material!(LightningMaterial, vertex + fragment "graphics/gem/lightning.wesl");
