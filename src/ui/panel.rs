//! The framed panels that everything else is on, drawn by `panel.wesl`.

use super::Shown;
use crate::{
    layout::{BOARD, BOARD_SIZE, SIDEBAR, VIEW_CENTER, at, z},
    material::blend_premultiplied,
};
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

/// Room around a panel for its brackets and its shadow.
const MARGIN: f32 = 20.0;
pub const DIALOG_SIZE: Vec2 = Vec2::new(460.0, 390.0);

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "panel.wesl");
    app.add_plugins(Material2dPlugin::<PanelMaterial>::default())
        .add_systems(Startup, setup);
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
struct PanelMaterial {
    #[uniform(0)]
    look: Look,
}

/// Must match `Look` in `panel.wesl`, which explains it.
#[derive(Clone, Copy, ShaderType)]
struct Look {
    middle: Vec2,
    half_size: Vec2,
    sidebar: f32,
    opacity: f32,
    // WebGL wants the size to be a multiple of 16 bytes.
    padding: Vec2,
}

impl Material2d for PanelMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://openjeweled/ui/panel.wesl".into()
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
    mut materials: ResMut<Assets<PanelMaterial>>,
) {
    let mut panel = |middle: Vec2, size: Vec2, sidebar: f32, opacity: f32, z: f32| {
        let place = at(middle.x, middle.y, z);
        let look = Look {
            middle: place.translation.xy(),
            half_size: size / 2.0,
            sidebar,
            opacity,
            padding: Vec2::ZERO,
        };
        (
            Mesh2d(meshes.add(Rectangle::from_size(size + 2.0 * MARGIN))),
            MeshMaterial2d(materials.add(PanelMaterial { look })),
            place,
        )
    };
    // The sidebar and the board share one.
    let size = Vec2::new(SIDEBAR + BOARD_SIZE, BOARD_SIZE);
    let corner = BOARD - Vec2::X * SIDEBAR;
    commands.spawn(panel(corner + size / 2.0, size, SIDEBAR, 0.78, z::PANEL));
    commands.spawn((
        Shown::Menu,
        panel(VIEW_CENTER, DIALOG_SIZE, 0.0, 1.0, z::DIALOG + 1.0),
    ));
}
