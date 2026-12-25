//! The ignition meter of blitz: a bar of cut amber that grows above the board, drawn by `meter.wesl`.
//! During blazing speed it burns as a flame gem does, and shows how much of that is left.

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

/// Half the size of the bar. It fits between the board and the panel that is above it in portrait.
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
    // WebGL wants the size to be a multiple of 16 bytes.
    padding: Vec2,
}

premultiplied_material!(MeterMaterial, fragment "ui/meter.wesl");

#[derive(Component)]
struct Meter;

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<MeterMaterial>>,
) {
    let middle = BOARD + Vec2::new(BOARD_SIZE, -PANEL_GAP) / 2.0;
    // Over the gems and the panels, but behind the text on those.
    let place = at(middle, z::HUD - 1.0);
    let look = Look {
        middle: place.translation.xy(),
        half_size: HALF_SIZE,
        level: 0.0,
        heat: 0.0,
        padding: Vec2::ZERO,
    };
    let mesh = meshes.add(Rectangle::from_size(2.0 * (HALF_SIZE + MARGIN)));
    let material = materials.add(MeterMaterial { look });
    commands.spawn(rehearsal(&mesh, &material, 1.0));
    commands.spawn((
        Meter,
        Mesh2d(mesh),
        MeshMaterial2d(material),
        place,
        Visibility::Hidden,
    ));
}

fn show(
    game: Res<Game>,
    time: Res<Time>,
    mut materials: ResMut<Assets<MeterMaterial>>,
    meter: Single<(&MeshMaterial2d<MeterMaterial>, &mut Visibility), With<Meter>>,
) {
    let (material, mut visibility) = meter.into_inner();
    let sim = game.visible_sim();
    let ignition = sim.ignition().filter(|_| !game.is_at_title());
    visibility.set_if_neq(visible_if(ignition.is_some()));
    let level = ignition.unwrap_or(0.0);
    let heat = if sim.is_blazing() { 1.0 } else { 0.0 };
    let Some(look) = materials.get(&material.0).map(|material| material.look) else {
        return;
    };
    if look.level == level && look.heat == heat {
        return;
    }
    let way = 1.0 - (-HASTE * time.delta_secs()).exp();
    let approach = |from: f32, to: f32| {
        // There at last, and at once if nobody sees it.
        if (to - from).abs() < 0.001 || ignition.is_none() {
            to
        } else {
            from + (to - from) * way
        }
    };
    if let Some(mut material) = materials.get_mut(&material.0) {
        material.look.level = approach(look.level, level);
        material.look.heat = approach(look.heat, heat);
    }
}
