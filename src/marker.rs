//! The markers on the board, drawn by `marker.wesl`: the corners around the selected gem or
//! the four that a click would twist, and the arrow of the hint.

use crate::{
    Frame,
    game::Game,
    layout::{CELL, at, block_center, pos_center, visible_if, z},
    material::premultiplied_material,
    sim::Move,
};
use bevy::{
    asset::embedded_asset, prelude::*, render::render_resource::AsBindGroup,
    sprite_render::Material2dPlugin,
};

/// These include room for the outline.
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
    /// Marks the four gems that a click would twist.
    Block,
    /// Points at the gem that the hint says to move, or the middle of the four to twist.
    HintArrow,
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
struct MarkerMaterial {
    /// The size of the quad, in z whether it is the arrow, and in w how much further out than around a
    /// single gem the corners are.
    #[uniform(0)]
    marker: Vec4,
}

premultiplied_material!(MarkerMaterial, fragment "marker.wesl");

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<MarkerMaterial>>,
) {
    for (marker, size, further) in [
        (Marker::Selector, SELECTOR_SIZE, 0.0),
        (Marker::Block, SELECTOR_SIZE + CELL, CELL / 2.0),
        (Marker::HintArrow, ARROW_SIZE, 0.0),
    ] {
        let is_arrow = f32::from(marker == Marker::HintArrow);
        commands.spawn((
            marker,
            Mesh2d(meshes.add(Rectangle::from_length(size))),
            MeshMaterial2d(materials.add(MarkerMaterial {
                marker: Vec4::new(size, size, is_arrow, further),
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
        let (place, lift): (Option<Vec2>, f32) = match marker {
            Marker::Selector => (game.selected.map(pos_center), 0.0),
            Marker::Block => (game.aimed.map(block_center), 0.0),
            Marker::HintArrow => (
                game.hint.as_ref().map(|hint| match hint.play {
                    Move::Swap(swap) => pos_center(swap.from),
                    Move::Twist(twist) => block_center(twist.corner),
                }),
                66.0 + 10.0 * (time.elapsed_secs() * 6.0).sin(),
            ),
        };
        visibility.set_if_neq(visible_if(place.is_some()));
        if let Some(place) = place {
            transform.set_if_neq(at(place - Vec2::Y * lift, z::MARKERS));
        }
    }
}
