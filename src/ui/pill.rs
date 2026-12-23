//! The regular buttons, drawn by `pill.wesl`.

use super::Button;
use crate::{Frame, material::blend_premultiplied};
use bevy::{
    asset::embedded_asset,
    mesh::MeshVertexBufferLayoutRef,
    prelude::*,
    render::render_resource::{
        AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
    },
    shader::ShaderRef,
    sprite_render::{AlphaMode2d, Material2d, Material2dKey, Material2dPipeline, Material2dPlugin},
};

/// How much of the area that can be clicked the button fills.
const FILLS: Vec2 = Vec2::new(0.92, 0.8);
/// Room around it for the shadow.
const MARGIN: f32 = 18.0;

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "pill.wesl");
    app.add_plugins(Material2dPlugin::<PillMaterial>::default())
        .add_systems(PostStartup, setup)
        .add_systems(Update, update.in_set(Frame::Draw));
}

/// Marks a [`Button`] that looks like this. All of them are made at startup.
#[derive(Component)]
pub struct Pill;

#[derive(Asset, TypePath, AsBindGroup, Clone)]
struct PillMaterial {
    #[uniform(0)]
    look: Look,
}

/// Must match `Look` in `pill.wesl`, which explains it.
#[derive(Clone, Copy, ShaderType)]
struct Look {
    middle: Vec2,
    half_size: Vec2,
    hover: f32,
    // WebGL wants the size to be a multiple of 16 bytes.
    padding_a: f32,
    padding_b: Vec2,
}

impl Material2d for PillMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://jewels/ui/pill.wesl".into()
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
    buttons: Query<(Entity, &Button, &Transform), With<Pill>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<PillMaterial>>,
) {
    for (entity, button, place) in &buttons {
        let half_size = button.half_size * FILLS;
        let look = Look {
            middle: place.translation.xy(),
            half_size,
            hover: 0.0,
            padding_a: 0.0,
            padding_b: Vec2::ZERO,
        };
        commands.entity(entity).insert((
            Mesh2d(meshes.add(Rectangle::from_size(2.0 * (half_size + MARGIN)))),
            MeshMaterial2d(materials.add(PillMaterial { look })),
        ));
    }
}

/// Lights up the button under the pointer.
fn update(
    buttons: Query<(&Button, &MeshMaterial2d<PillMaterial>)>,
    mut materials: ResMut<Assets<PillMaterial>>,
) {
    for (button, material) in &buttons {
        let hover = f32::from(button.over);
        // Changing a material uploads it again, so only when needed.
        if materials
            .get(&material.0)
            .is_some_and(|m| m.look.hover != hover)
            && let Some(mut material) = materials.get_mut(&material.0)
        {
            material.look.hover = hover;
        }
    }
}
