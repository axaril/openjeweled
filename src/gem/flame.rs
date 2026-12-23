//! The fire around a flame gem, drawn by `flame.wesl`.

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
    embedded_asset!(app, "flame.wesl");
    app.add_plugins(Material2dPlugin::<FlameMaterial>::default());
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct FlameMaterial {
    #[uniform(0)]
    edge: Edge,
}

impl Aura for FlameMaterial {
    /// Behind the gem.
    const DEPTH: f32 = -0.1;

    fn around(edge: Edge) -> Self {
        Self { edge }
    }
}

impl Material2d for FlameMaterial {
    fn vertex_shader() -> ShaderRef {
        "embedded://openjeweled/gem/flame.wesl".into()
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
