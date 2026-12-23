//! The plate and the jewel behind the score and the level, drawn by `score.wesl`.

use super::SCORE;
use crate::{
    layout::{at, z},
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

const SIZE: Vec2 = Vec2::new(340.0, 260.0);
/// How far the middle of the picture is below the score.
const BELOW: f32 = 50.0;

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "score.wesl");
    app.add_plugins(Material2dPlugin::<ScoreMaterial>::default())
        .add_systems(Startup, setup);
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
struct ScoreMaterial {
    /// The middle of the picture in the world.
    #[uniform(0)]
    place: Vec4,
}

impl Material2d for ScoreMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://jewels/ui/score.wesl".into()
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
    mut materials: ResMut<Assets<ScoreMaterial>>,
) {
    let place = at(SCORE.x, SCORE.y + BELOW, z::HUD);
    commands.spawn((
        Mesh2d(meshes.add(Rectangle::from_size(SIZE))),
        MeshMaterial2d(materials.add(ScoreMaterial {
            place: place.translation.extend(0.0),
        })),
        place,
    ));
}
