//! What is behind the board, drawn by `background.wesl`.

use crate::{
    layout::{VIEW_CENTER, at, z},
    material::shader_path,
};
use bevy::{
    asset::embedded_asset,
    prelude::*,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
    sprite_render::{Material2d, Material2dPlugin},
};

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "background.wesl");
    app.add_plugins(Material2dPlugin::<BackgroundMaterial>::default())
        .add_systems(Startup, setup)
        .add_systems(Update, cover_window);
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
struct BackgroundMaterial {}

impl Material2d for BackgroundMaterial {
    fn fragment_shader() -> ShaderRef {
        shader_path!("background.wesl").into()
    }
}

#[derive(Component)]
struct Background;

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<BackgroundMaterial>>,
) {
    commands.spawn((
        Background,
        Mesh2d(meshes.add(Rectangle::new(1.0, 1.0))),
        MeshMaterial2d(materials.add(BackgroundMaterial {})),
        at(VIEW_CENTER, z::BACKGROUND),
    ));
}

/// The shader goes by position in the world, so stretching the quad does not stretch the
/// pattern.
fn cover_window(
    projection: Single<&Projection, Changed<Projection>>,
    mut background: Single<&mut Transform, With<Background>>,
) {
    if let Projection::Orthographic(projection) = *projection {
        background.scale = projection.area.size().extend(1.0);
    }
}
