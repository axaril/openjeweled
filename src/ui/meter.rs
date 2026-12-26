//! The bars along the board. Each is in a strip like the others.
//!
//! Above it is the ignition meter of blitz, filled with cut amber by `meter.wesl`. During blazing speed it
//! burns as a flame gem does, and shows how much of that is left. Below it is the progress: it grows towards
//! the next level, or shrinks during the last minute and turns red for the last seconds.

use super::{
    When, panel,
    status::HURRY,
    widgets::{ACCENT, ALERT, Filling, filling},
};
use crate::{
    Frame,
    game::Game,
    graphics::{material::premultiplied_material, rehearsal},
    window::layout::{BOARD, BOARD_SIZE, CELL, Orientation, PANEL_GAP, at, z},
};
use bevy::{
    asset::embedded_asset,
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderType},
    sprite_render::Material2dPlugin,
};

/// It fits between the board and the strips above and below it in portrait.
const HEIGHT: f32 = 16.0;
/// Between the frame and the filling.
const GAP: f32 = 2.0;
/// Room around the amber for its fire. Must be at least `GLOW_REACH` in `meter.wesl`.
const MARGIN: f32 = CELL / 2.0;
/// How quickly what is shown follows the game, as a part of the way per second.
const HASTE: f32 = 9.0;

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "meter.wesl");
    app.add_plugins(Material2dPlugin::<MeterMaterial>::default())
        .add_systems(Startup, setup)
        .add_systems(Update, (fill_ignition, fill_progress).in_set(Frame::Draw));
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

#[derive(Clone, Copy)]
enum Bar {
    Ignition,
    Progress,
}

impl Bar {
    const ALL: [Self; 2] = [Self::Ignition, Self::Progress];

    fn when(self) -> When {
        match self {
            Self::Ignition => When::Igniting,
            Self::Progress => When::InGame,
        }
    }

    /// Inside its frame.
    fn area(self) -> Rect {
        let y = match self {
            Self::Ignition => -PANEL_GAP / 2.0,
            Self::Progress => BOARD_SIZE + PANEL_GAP / 2.0,
        };
        let middle = BOARD + Vec2::new(BOARD_SIZE / 2.0, y);
        Rect::from_center_size(middle, Vec2::new(BOARD_SIZE, HEIGHT))
    }

    /// What is filled when it is full.
    fn room(self) -> Rect {
        self.area().inflate(-GAP)
    }
}

/// The amber, which is the same in both orientations.
#[derive(Resource)]
struct Amber(Handle<MeterMaterial>);

/// The filling of the progress.
#[derive(Component)]
struct Progress;

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<MeterMaterial>>,
) {
    // Over the gems and the panels, but behind the text on those.
    let z = z::HUD - 1.0;
    let room = Bar::Ignition.room();
    let place = at(room.center(), z);
    let look = Look {
        middle: place.translation.xy(),
        half_size: room.half_size(),
        level: 0.0,
        heat: 0.0,
        padding: Vec2::ZERO,
    };
    let mesh = meshes.add(Rectangle::from_size(room.size() + 2.0 * MARGIN));
    let material = materials.add(MeterMaterial { look });
    commands.spawn(rehearsal(&mesh, &material, 1.0));
    for on in Orientation::ALL {
        for bar in Bar::ALL {
            commands.spawn((bar.when().on(on), panel::strip(bar.area())));
        }
        commands.spawn((
            Bar::Ignition.when().on(on),
            Mesh2d(mesh.clone()),
            MeshMaterial2d(material.clone()),
            place,
        ));
        commands.spawn((
            Bar::Progress.when().on(on),
            Progress,
            filling(Bar::Progress.room(), z),
        ));
    }
    commands.insert_resource(Amber(material));
}

/// The next value on the way from one to another.
fn approach(from: f32, to: f32, time: &Time) -> f32 {
    // There at last.
    if (to - from).abs() < 0.001 {
        to
    } else {
        from + (to - from) * (1.0 - (-HASTE * time.delta_secs()).exp())
    }
}

fn fill_ignition(
    game: Res<Game>,
    time: Res<Time>,
    amber: Res<Amber>,
    mut materials: ResMut<Assets<MeterMaterial>>,
) {
    let sim = game.visible_sim();
    let level = sim.ignition().unwrap_or(0.0);
    let heat = if sim.is_blazing() { 1.0 } else { 0.0 };
    let Some(look) = materials.get(&amber.0).map(|material| material.look) else {
        return;
    };
    if look.level == level && look.heat == heat {
        return;
    }
    // At once if nobody sees it.
    let is_shown = When::Igniting.holds(&game);
    let next = |from, to| {
        if is_shown {
            approach(from, to, &time)
        } else {
            to
        }
    };
    if let Some(mut material) = materials.get_mut(&amber.0) {
        material.look.level = next(look.level, level);
        material.look.heat = next(look.heat, heat);
    }
}

fn fill_progress(
    game: Res<Game>,
    time: Res<Time>,
    mut level: Local<f32>,
    mut fillings: Query<(&Filling, &mut Sprite), With<Progress>>,
) {
    let target = game.level_progress().or(game.last_minute()).unwrap_or(0.0);
    *level = if game.is_at_title() {
        target
    } else {
        approach(*level, target, &time)
    };
    let is_urgent = game.seconds_left().is_some_and(|left| left <= HURRY);
    let color = if is_urgent { ALERT } else { ACCENT };
    for (filling, mut sprite) in &mut fillings {
        filling.fill(&mut sprite, *level, color);
    }
}
