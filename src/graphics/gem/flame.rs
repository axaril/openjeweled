//! The fire around a flame gem, drawn by `flame.wesl`.

use super::aura::{Aura, Edge};
use crate::graphics::material::premultiplied_material;
use bevy::{
    asset::embedded_asset, prelude::*, render::render_resource::AsBindGroup,
    sprite_render::Material2dPlugin,
};

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "flame.wesl");
    app.add_plugins(Material2dPlugin::<FlameMaterial>::default());
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct FlameMaterial {
    #[uniform(0)]
    edge: Edge,
}

impl Aura for FlameMaterial {
    /// In front of the gem, to hide its outline and shadow.
    const DEPTH: f32 = 0.1;

    fn around(edge: Edge, _color: usize) -> Self {
        Self { edge }
    }
}

premultiplied_material!(FlameMaterial, vertex + fragment "graphics/gem/flame.wesl");
