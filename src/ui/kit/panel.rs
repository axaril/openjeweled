//! The panels that everything else is on, drawn by `panel.wesl`: those of the board and the dialogs, and
//! strips for the score, the buttons and the bars. Whatever is on a panel spawns it too, with [`strip`],
//! [`button`] or [`dialog`]. Those that can be used light up faintly around the pointer as it comes near.

use super::{accordion::Unfolds, motion::approach};
use crate::{
    Frame,
    game::{Game, is_not_closing},
    graphics::material::premultiplied_material,
    ui::{
        intro,
        shown::{Shown, When},
    },
    window::{
        input::Pointer,
        layout::{BOARD, BOARD_SIZE, Orientation, at, to_design, z},
    },
};
use bevy::{
    asset::embedded_asset,
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderType},
    sprite_render::Material2dPlugin,
};

/// Room around a panel for its border.
const MARGIN: f32 = 8.0;
/// How far the light around the pointer reaches. Must match `GLOW_REACH` in `panel.wesl`.
const GLOW_REACH: f32 = 260.0;
/// How quickly that light comes and goes, as a part of the way per second.
const GLOW_HASTE: f32 = 9.0;

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "panel.wesl");
    app.add_plugins(Material2dPlugin::<PanelMaterial>::default())
        .add_systems(Startup, spawn_board)
        // After everything else has spawned its panels.
        .add_systems(PostStartup, draw)
        .add_systems(Update, refit.after(Unfolds).in_set(Frame::Draw))
        .add_systems(
            Update,
            glow.run_if(is_not_closing.and_then(intro::is_over))
                .in_set(Frame::Draw),
        );
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
struct PanelMaterial {
    #[uniform(0)]
    look: Look,
}

/// Must match `Look` in `panel.wesl`, which explains it.
#[derive(Clone, Copy, ShaderType)]
struct Look {
    half_size: Vec2,
    pointer: Vec2,
    margin: f32,
    opacity: f32,
    brackets: f32,
    // WebGL wants the size to be a multiple of 16 bytes, which it is.
    glow: f32,
}

premultiplied_material!(PanelMaterial, fragment "ui/kit/panel.wesl");

#[derive(Clone, Copy, PartialEq)]
enum Style {
    Board,
    /// Only shows something.
    Strip,
    /// Can be pressed.
    Button,
    /// Hides what is behind it, and has brackets on two of its corners.
    Dialog,
}

impl Style {
    /// Whether there is anything to press on it.
    fn is_usable(self) -> bool {
        self != Style::Strip
    }
}

/// A panel around its place.
#[derive(Component)]
#[require(Visibility)]
pub struct Panel {
    size: Vec2,
    /// How much higher it is at the moment, see [`Panel::stretch`].
    more: f32,
    style: Style,
}

fn panel(area: Rect, style: Style, z: f32) -> (Panel, Transform) {
    let size = area.size();
    (
        Panel {
            size,
            more: 0.0,
            style,
        },
        at(area.center(), z),
    )
}

/// A strip behind the board and everything on it.
pub fn strip(area: Rect) -> (Panel, Transform) {
    strip_at(area, z::PANEL)
}

/// The same for a strip that is a button.
pub fn button(area: Rect) -> (Panel, Transform) {
    panel(area, Style::Button, z::PANEL)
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
        commands.spawn((When::InGame.on(on), panel(area, Style::Board, z::PANEL)));
    }
}

impl Panel {
    /// Make it so much higher than it was spawned, around the same middle.
    pub fn stretch(&mut self, more: f32) {
        self.more = more;
    }
}

/// Redraw the panels that have been stretched.
fn refit(
    mut materials: ResMut<Assets<PanelMaterial>>,
    mut panels: Query<(&Panel, &mut Transform, &MeshMaterial2d<PanelMaterial>), Changed<Panel>>,
) {
    for (panel, mut place, material) in &mut panels {
        let height = panel.size.y + panel.more;
        // The mesh stays as it is. The border does not get thicker, as the shader knows the size.
        place.scale.y = (height + 2.0 * MARGIN) / (panel.size.y + 2.0 * MARGIN);
        if let Some(mut material) = materials.get_mut(&material.0) {
            material.look.half_size.y = height / 2.0;
        }
    }
}

fn draw(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<PanelMaterial>>,
    panels: Query<(Entity, &Panel)>,
) {
    for (entity, &Panel { size, style, .. }) in &panels {
        let look = Look {
            half_size: size / 2.0,
            pointer: Vec2::ZERO,
            margin: MARGIN,
            opacity: if style == Style::Dialog { 1.0 } else { 0.78 },
            brackets: if style == Style::Dialog { 1.0 } else { 0.0 },
            glow: 0.0,
        };
        commands.entity(entity).insert((
            Mesh2d(meshes.add(Rectangle::from_size(size + 2.0 * MARGIN))),
            MeshMaterial2d(materials.add(PanelMaterial { look })),
        ));
    }
}

/// Moves the light of each panel with the pointer, if that is near and the panel can be used now.
/// Otherwise it fades where it was.
fn glow(
    game: Res<Game>,
    orientation: Res<Orientation>,
    pointer: Res<Pointer>,
    time: Res<Time<Real>>,
    mut materials: ResMut<Assets<PanelMaterial>>,
    panels: Query<(&Panel, &Shown, &Transform, &MeshMaterial2d<PanelMaterial>)>,
) {
    for (panel, shown, place, material) in &panels {
        if !panel.style.is_usable() {
            continue;
        }
        let Some(look) = materials.get(&material.0).map(|material| material.look) else {
            continue;
        };
        let near = pointer
            .position
            .filter(|_| shown.usable(&game, *orientation))
            // From the middle of the panel, which moves if it is that of a dialog, with y up.
            .map(|p| (p - to_design(place.translation.xy())) * Vec2::new(1.0, -1.0))
            .filter(|&p| distance(p, look.half_size) < GLOW_REACH);
        let target = if near.is_some() { 1.0 } else { 0.0 };
        let glow = approach(look.glow, target, GLOW_HASTE * time.delta_secs());
        let pointer = near.unwrap_or(look.pointer);
        // Most panels, most of the time.
        if glow == look.glow && pointer == look.pointer {
            continue;
        }
        if let Some(mut material) = materials.get_mut(&material.0) {
            material.look.glow = glow;
            material.look.pointer = pointer;
        }
    }
}

/// How far a point is outside a rectangle around the origin.
fn distance(p: Vec2, half_size: Vec2) -> f32 {
    (p.abs() - half_size).max(Vec2::ZERO).length()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_distance_to_a_panel() {
        let half = Vec2::new(200.0, 30.0);
        assert_eq!(distance(Vec2::new(-150.0, 20.0), half), 0.0);
        assert_eq!(distance(Vec2::new(0.0, -80.0), half), 50.0);
        assert_eq!(distance(Vec2::new(203.0, 34.0), half), 5.0);
    }
}
