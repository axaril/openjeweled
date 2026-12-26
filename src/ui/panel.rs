//! The panels that everything else is on, drawn by `panel.wesl`: those of the board and the dialogs, and
//! strips for the score, the buttons and the bars. Whatever is on a panel spawns it too, with [`strip`] or
//! [`dialog`].

use super::When;
use crate::{
    graphics::material::premultiplied_material,
    window::layout::{BOARD, BOARD_SIZE, DESIGN, Orientation, at, z},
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
        .add_systems(Startup, spawn_board)
        // After everything else has spawned its panels.
        .add_systems(PostStartup, draw);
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
    opacity: f32,
    brackets: f32,
    // WebGL wants the size to be a multiple of 16 bytes.
    padding: Vec2,
}

premultiplied_material!(PanelMaterial, fragment "ui/panel.wesl");

#[derive(Clone, Copy, PartialEq)]
enum Style {
    Board,
    /// Without brackets.
    Strip,
    /// Hides what is behind it.
    Dialog,
}

/// A panel around its place.
#[derive(Component)]
#[require(Visibility)]
pub struct Panel {
    size: Vec2,
    style: Style,
}

fn panel(area: Rect, style: Style, z: f32) -> (Panel, Transform) {
    let size = area.size();
    (Panel { size, style }, at(area.center(), z))
}

/// Whatever is lower down is over the shadows of what is above it.
fn layer(area: Rect) -> f32 {
    z::PANEL + 0.05 * area.min.y / DESIGN.y
}

/// A strip behind the board and everything on it.
pub fn strip(area: Rect) -> (Panel, Transform) {
    strip_at(area, layer(area))
}

pub fn strip_at(area: Rect, z: f32) -> (Panel, Transform) {
    panel(area, Style::Strip, z)
}

pub fn dialog(area: Rect) -> (Panel, Transform) {
    panel(area, Style::Dialog, z::DIALOG + 1.0)
}

fn spawn_board(mut commands: Commands) {
    let area = Rect::from_corners(BOARD, BOARD + BOARD_SIZE);
    for on in Orientation::ALL {
        commands.spawn((When::InGame.on(on), panel(area, Style::Board, layer(area))));
    }
}

fn draw(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<PanelMaterial>>,
    panels: Query<(Entity, &Panel)>,
) {
    for (entity, &Panel { size, style }) in &panels {
        let look = Look {
            quad_half_size: size / 2.0 + MARGIN,
            half_size: size / 2.0,
            opacity: if style == Style::Dialog { 1.0 } else { 0.78 },
            brackets: if style == Style::Strip { 0.0 } else { 1.0 },
            padding: Vec2::ZERO,
        };
        commands.entity(entity).insert((
            Mesh2d(meshes.add(Rectangle::from_size(size + 2.0 * MARGIN))),
            MeshMaterial2d(materials.add(PanelMaterial { look })),
        ));
    }
}
