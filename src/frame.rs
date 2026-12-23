//! The golden bars along the top and the bottom of the board, drawn by `frame.wesl`.

use crate::{
    layout::{BOARD, BOARD_SIZE, at, z},
    material::blend_premultiplied,
};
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

/// The area each bar is drawn on: enough for the rounded ends and the shadow.
const AREA: Vec2 = Vec2::new(BOARD_SIZE + 60.0, 70.0);
/// How far the middle of that area is outside the board.
const OUTSIDE: f32 = 13.0;

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "frame.wesl");
    app.add_plugins(Material2dPlugin::<FrameMaterial>::default())
        .add_systems(Startup, setup);
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
struct FrameMaterial {
    /// The middle of the board in the world, and half its size.
    #[uniform(0)]
    board: Vec4,
}

impl Material2d for FrameMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://jewels/frame.wesl".into()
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

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<FrameMaterial>>,
) {
    let half = BOARD_SIZE / 2.0;
    let middle = BOARD + half;
    let world = at(middle.x, middle.y, 0.0).translation;
    let quad = meshes.add(Rectangle::from_size(AREA));
    let material = materials.add(FrameMaterial {
        board: Vec4::new(world.x, world.y, half, 0.0),
    });
    for y in [BOARD.y - OUTSIDE, BOARD.y + BOARD_SIZE + OUTSIDE] {
        commands.spawn((
            Mesh2d(quad.clone()),
            MeshMaterial2d(material.clone()),
            at(middle.x, y, z::FRAME),
        ));
    }
}
