//! The bars along the board, drawn by `meter.wesl`.
//!
//! Above it is the ignition meter of blitz, of cut amber. During blazing speed it burns as a flame gem does,
//! and shows how much of that is left. Below it is the progress, in plain teal: it grows towards the next level,
//! or shrinks during the last minute and turns red for the last seconds.

use super::status::HURRY;
use crate::{
    Frame,
    game::Game,
    graphics::{material::premultiplied_material, rehearsal},
    window::layout::{BOARD, BOARD_SIZE, CELL, PANEL_GAP, at, visible_if, z},
};
use bevy::{
    asset::embedded_asset,
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderType},
    sprite_render::Material2dPlugin,
};

/// Half the size of a bar. It fits between the board and the panels above and below it in portrait.
const HALF_SIZE: Vec2 = Vec2::new(BOARD_SIZE / 2.0, 10.0);
/// Room around the bar for its fire. Must be at least `GLOW_REACH` in `meter.wesl`.
const MARGIN: f32 = CELL / 2.0;
/// How quickly what is shown follows the game, as a part of the way per second.
const HASTE: f32 = 9.0;

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "meter.wesl");
    app.add_plugins(Material2dPlugin::<MeterMaterial>::default())
        .add_systems(Startup, setup)
        .add_systems(Update, show.in_set(Frame::Draw));
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
struct MeterMaterial {
    #[uniform(0)]
    look: Look,
}

/// Must match `Look` in `meter.wesl`, which explains it.
#[derive(Clone, Copy, ShaderType)]
struct Look {
    middle: Vec2,
    half_size: Vec2,
    level: f32,
    heat: f32,
    // WebGL wants the size to be a multiple of 16 bytes, which it is with these two.
    teal: f32,
    red: f32,
}

premultiplied_material!(MeterMaterial, fragment "ui/meter.wesl");

#[derive(Component, Clone, Copy, PartialEq)]
enum Meter {
    Ignition,
    Progress,
}

impl Meter {
    /// How full it is, if it is there.
    fn level(self, game: &Game) -> Option<f32> {
        if game.is_at_title() {
            return None;
        }
        match self {
            Self::Ignition => game.visible_sim().ignition(),
            Self::Progress => game.level_progress().or(game.last_minute()),
        }
    }

    /// The middle, in design space.
    fn middle(self) -> Vec2 {
        let y = match self {
            Self::Ignition => -PANEL_GAP / 2.0,
            Self::Progress => BOARD_SIZE + PANEL_GAP / 2.0,
        };
        BOARD + Vec2::new(BOARD_SIZE / 2.0, y)
    }
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<MeterMaterial>>,
) {
    let mesh = meshes.add(Rectangle::from_size(2.0 * (HALF_SIZE + MARGIN)));
    for meter in [Meter::Ignition, Meter::Progress] {
        // Over the gems and the panels, but behind the text on those.
        let place = at(meter.middle(), z::HUD - 1.0);
        let look = Look {
            middle: place.translation.xy(),
            half_size: HALF_SIZE,
            level: 0.0,
            heat: 0.0,
            teal: if meter == Meter::Progress { 1.0 } else { 0.0 },
            red: 0.0,
        };
        let material = materials.add(MeterMaterial { look });
        // Both have the same shader.
        if meter == Meter::Ignition {
            commands.spawn(rehearsal(&mesh, &material, 1.0));
        }
        commands.spawn((
            meter,
            Mesh2d(mesh.clone()),
            MeshMaterial2d(material),
            place,
            Visibility::Hidden,
        ));
    }
}

fn show(
    game: Res<Game>,
    time: Res<Time>,
    mut materials: ResMut<Assets<MeterMaterial>>,
    mut meters: Query<(&Meter, &MeshMaterial2d<MeterMaterial>, &mut Visibility)>,
) {
    let way = 1.0 - (-HASTE * time.delta_secs()).exp();
    for (&meter, material, mut visibility) in &mut meters {
        let shown = meter.level(&game);
        visibility.set_if_neq(visible_if(shown.is_some()));
        let level = shown.unwrap_or(0.0);
        let is_ignition = meter == Meter::Ignition;
        let is_hot = is_ignition && game.visible_sim().is_blazing();
        let is_urgent = !is_ignition && game.seconds_left().is_some_and(|left| left <= HURRY);
        let heat = if is_hot { 1.0 } else { 0.0 };
        let red = if is_urgent { 1.0 } else { 0.0 };
        let Some(look) = materials.get(&material.0).map(|material| material.look) else {
            continue;
        };
        if look.level == level && look.heat == heat && look.red == red {
            continue;
        }
        let approach = |from: f32, to: f32| {
            // There at last, and at once if nobody sees it.
            if (to - from).abs() < 0.001 || shown.is_none() {
                to
            } else {
                from + (to - from) * way
            }
        };
        if let Some(mut material) = materials.get_mut(&material.0) {
            material.look.level = approach(look.level, level);
            material.look.heat = approach(look.heat, heat);
            material.look.red = approach(look.red, red);
        }
    }
}
