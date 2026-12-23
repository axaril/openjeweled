//! The panel of the menu, drawn by `dialog.wesl`.

use super::Shown;
use crate::{
    layout::{VIEW_CENTER, at, z},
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

/// Enough for the panel and its shadow.
const SIZE: Vec2 = Vec2::new(460.0, 480.0);

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "dialog.wesl");
    app.add_plugins(Material2dPlugin::<DialogMaterial>::default())
        .add_systems(Startup, setup);
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
struct DialogMaterial {
    /// The middle of the panel in the world.
    #[uniform(0)]
    place: Vec4,
}

impl Material2d for DialogMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://jewels/ui/dialog.wesl".into()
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
    mut materials: ResMut<Assets<DialogMaterial>>,
) {
    let place = at(VIEW_CENTER.x, VIEW_CENTER.y, z::DIALOG + 1.0);
    commands.spawn((
        Shown::Menu,
        Mesh2d(meshes.add(Rectangle::from_size(SIZE))),
        MeshMaterial2d(materials.add(DialogMaterial {
            place: place.translation.extend(0.0),
        })),
        place,
    ));
}
