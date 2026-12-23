//! The markers on the board, drawn by `marker.wesl`: the corners around the selected gem, and the
//! arrow of the hint.

use crate::{
    Frame,
    game::Game,
    layout::{at, pos_center, z},
    material::premultiplied_material,
    sim::Pos,
};
use bevy::{
    asset::embedded_asset, prelude::*, render::render_resource::AsBindGroup,
    sprite_render::Material2dPlugin,
};

/// Both include room for the outline.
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

premultiplied_material!(MarkerMaterial, fragment "marker.wesl");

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
            at(Vec2::ZERO, z::MARKERS),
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
            *transform = at(pos_center(p) - Vec2::Y * lift, z::MARKERS);
        }
    }
}
