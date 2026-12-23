//! The lightning that leaps out of a lightning gem, drawn by `lightning.wesl`.

use super::aura::{Aura, Edge};
use crate::material::premultiplied_material;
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
}

impl Aura for LightningMaterial {
    /// In front, as it comes out of the face of the gem.
    const DEPTH: f32 = 0.1;

    fn around(edge: Edge) -> Self {
        Self { edge }
    }
}

premultiplied_material!(LightningMaterial, vertex + fragment "gem/lightning.wesl");
