//! The fire around a flame gem, drawn by `flame.wesl`.

use crate::material::blend_premultiplied;
use bevy::{
    asset::embedded_asset,
    mesh::{MeshTag, MeshVertexBufferLayoutRef},
    prelude::*,
    render::render_resource::{
        AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
    },
    shader::ShaderRef,
    sprite_render::{AlphaMode2d, Material2d, Material2dKey, Material2dPipeline, Material2dPlugin},
};

/// The most corners the edge of a gem can have. Must match the constant in `flame.wesl`.
pub const MAX_CORNERS: usize = 24;

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "flame.wesl");
    app.add_plugins(Material2dPlugin::<FlameMaterial>::default());
}

#[derive(Clone, ShaderType)]
struct FlameUniform {
    /// The edge of the gem, anticlockwise. Only x and y are used.
    corners: [Vec4; MAX_CORNERS],
    corner_count: u32,
    top: f32,
    /// WebGL wants a multiple of 16 bytes.
    padding: Vec2,
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct FlameMaterial {
    #[uniform(0)]
    uniform: FlameUniform,
}

impl Material2d for FlameMaterial {
    fn vertex_shader() -> ShaderRef {
        "embedded://jewels/gem/flame.wesl".into()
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

impl FlameMaterial {
    /// Fire around `edge`, the silhouette of a gem. Nothing is drawn above `top`, a height
    /// in the world.
    pub fn new(edge: &[Vec2], top: f32) -> Self {
        let mut corners = [Vec4::ZERO; MAX_CORNERS];
        for (slot, corner) in corners.iter_mut().zip(edge) {
            *slot = corner.extend(0.0).extend(0.0);
        }
        Self {
            uniform: FlameUniform {
                corners,
                corner_count: edge.len().min(MAX_CORNERS) as u32,
                top,
                padding: Vec2::ZERO,
            },
        }
    }
}

/// What every fire is drawn on. The shader fades out before its edge.
pub fn quad() -> Mesh {
    Rectangle::new(2.8, 2.8).into()
}

/// Fire to be made a child of a gem, behind it. It takes the gem's size and position.
pub fn bundle(
    gem: u32,
    quad: &Handle<Mesh>,
    material: Handle<FlameMaterial>,
) -> impl Bundle + use<> {
    (
        Mesh2d(quad.clone()),
        MeshMaterial2d(material),
        MeshTag::new(gem),
        Transform::from_xyz(0.0, 0.0, -0.1),
    )
}
