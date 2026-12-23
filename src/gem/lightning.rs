//! The lightning that leaps out of a lightning gem, drawn by `lightning.wesl`.

use super::aura::{Aura, Edge};
use crate::material::blend_premultiplied;
use bevy::{
    asset::embedded_asset,
    mesh::MeshVertexBufferLayoutRef,
    prelude::*,
    render::render_resource::{
        AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError,
    },
    shader::ShaderRef,
    sprite_render::{AlphaMode2d, Material2d, Material2dKey, Material2dPipeline, Material2dPlugin},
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

impl Material2d for LightningMaterial {
    fn vertex_shader() -> ShaderRef {
        "embedded://openjeweled/gem/lightning.wesl".into()
    }

    fn fragment_shader() -> ShaderRef {
        Self::vertex_shader()
    }

    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }

    fn specialize(
        _: &Material2dPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        _: Material2dKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        blend_premultiplied(descriptor);
        Ok(())
    }
}
