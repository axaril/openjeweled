//! The framed panels that everything else is on, drawn by `panel.wesl`.

use super::{Places, When, debug};
use crate::{
    layout::{BOARD, BOARD_SIZE, Orientation, at, z},
    material::premultiplied_material,
};
use bevy::{
    asset::embedded_asset,
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderType},
    sprite_render::Material2dPlugin,
};

/// Room around a panel for its brackets and its shadow.
const MARGIN: f32 = 20.0;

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
    quad_half_size: Vec2,
    half_size: Vec2,
    // WebGL wants the size to be a multiple of 16 bytes, which it is with these four.
    opacity: f32,
    tint: f32,
    blobs_above: f32,
    blobs_height: f32,
}

premultiplied_material!(PanelMaterial, fragment "ui/panel.wesl");

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<PanelMaterial>>,
) {
    // A tinted panel says between which heights its blobs wander.
    let mut panel = |area: Rect, blobs: Option<(f32, f32)>, opacity: f32, z: f32| {
        let size = area.size();
        let place = at(area.center(), z);
        let (top, bottom) = blobs.unwrap_or((area.min.y, area.max.y));
        let look = Look {
            quad_half_size: size / 2.0 + MARGIN,
            half_size: size / 2.0,
            opacity,
            tint: if blobs.is_some() { 1.0 } else { 0.0 },
            blobs_above: area.min.y - top,
            blobs_height: bottom - top,
        };
        (
            Mesh2d(meshes.add(Rectangle::from_size(size + 2.0 * MARGIN))),
            MeshMaterial2d(materials.add(PanelMaterial { look })),
            place,
        )
    };
    for on in Orientation::ALL {
        let places = Places::of(on);
        let (status, controls) = (places.status, places.controls);
        let shown = When::InGame.on(on);
        let board = Rect::from_corners(BOARD, BOARD + BOARD_SIZE);
        commands.spawn((shown, panel(board, None, 0.78, z::PANEL)));
        // These two share their blobs, which also pass through what is between them.
        let blobs = Some((status.min.y, controls.max.y));
        for area in [status, controls] {
            commands.spawn((shown, panel(area, blobs, 0.78, z::PANEL)));
        }
        let title = places.title_menu().area;
        let blobs = Some((title.min.y, title.max.y));
        commands.spawn((When::Title.on(on), panel(title, blobs, 0.78, z::PANEL)));
        for (when, dialog) in [
            (When::Menu, places.menu().area),
            (When::Over, places.result().area),
            (
                When::Debug,
                Rect::from_center_size(places.middle, debug::size()),
            ),
        ] {
            commands.spawn((when.on(on), panel(dialog, None, 1.0, z::DIALOG + 1.0)));
        }
    }
}
