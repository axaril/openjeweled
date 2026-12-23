//! The markers on the board, drawn by `marker.wesl`: the corners around the selected gem, and the
//! arrow of the hint.

use crate::{
    Frame,
    game::Game,
    layout::{at, cell_center, z},
    material::blend_premultiplied,
    sim::Pos,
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

/// Both include room for the shadow or the glow.
const SELECTOR_SIZE: f32 = 164.0;
const ARROW_SIZE: f32 = 84.0;

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "marker.wesl");
    app.add_plugins(Material2dPlugin::<MarkerMaterial>::default())
        .add_systems(Startup, setup)
        .add_systems(Update, place.in_set(Frame::Draw));
}

#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum Marker {
    /// Marks the selected gem.
    Selector,
    /// Points at the gem that the hint says to move.
    HintArrow,
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
struct MarkerMaterial {
    /// The size of the quad, and in z whether it is the arrow.
    #[uniform(0)]
    marker: Vec4,
}

impl Material2d for MarkerMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://jewels/marker.wesl".into()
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
    mut materials: ResMut<Assets<MarkerMaterial>>,
) {
    for (marker, size) in [
        (Marker::Selector, SELECTOR_SIZE),
        (Marker::HintArrow, ARROW_SIZE),
    ] {
        let is_arrow = f32::from(marker == Marker::HintArrow);
        commands.spawn((
            marker,
            Mesh2d(meshes.add(Rectangle::from_length(size))),
            MeshMaterial2d(materials.add(MarkerMaterial {
                marker: Vec4::new(size, size, is_arrow, 0.0),
            })),
            at(0.0, 0.0, z::MARKERS),
            Visibility::Hidden,
        ));
    }
}

fn place(
    game: Res<Game>,
    time: Res<Time>,
    mut markers: Query<(&Marker, &mut Transform, &mut Visibility)>,
) {
    for (marker, mut transform, mut visibility) in &mut markers {
        let (cell, lift): (Option<Pos>, f32) = match marker {
            Marker::Selector => (game.selected, 0.0),
            Marker::HintArrow => (
                game.hint.as_ref().map(|hint| hint.swap.from),
                66.0 + 10.0 * (time.elapsed_secs() * 6.0).sin(),
            ),
        };
        visibility.set_if_neq(if cell.is_some() {
            Visibility::Visible
        } else {
            Visibility::Hidden
        });
        if let Some(p) = cell {
            let center = cell_center(p.row as f32, p.col as f32);
            *transform = at(center.x, center.y - lift, z::MARKERS);
        }
    }
}
