//! The bars along the board. Each is in a strip like the others.
//!
//! Above it is that of the speed bonus in blitz, which says how high the bonus is. Once that is at its highest
//! it is the ignition meter, filled with cut amber by `meter.wesl`. During blazing speed it burns as a flame
//! gem does, and shows how much of that is left. Below it is the progress: it grows towards the next level,
//! or has the clock, shrinks from the time at the start, or when some was last added, and turns red for the last seconds. Not every way to play has
//! it: `ModeInfo::progress` says how full it is.

use super::{
    Places,
    kit::{Filling, INK, LETTER, Painter, approach, clock, filling, panel, shadow, text},
    shown::{Shown, When},
    status::{Field, StatusLabel},
};
use crate::{
    Frame,
    game::Game,
    graphics::{material::premultiplied_material, rehearsal},
    window::layout::{CELL, at, z},
};
use bevy::{
    asset::embedded_asset,
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderType},
    sprite_render::Material2dPlugin,
};

/// The progress, and what it turns to for so many seconds at the end. Dark enough to read the clock on.
const CALM: Color = Color::srgb(0.0, 0.42, 0.47);
const URGENT: Color = Color::srgb(0.74, 0.15, 0.10);
const HURRY: u32 = 10;
/// How far the shadow of the text is from it, relative to its size.
const SHADOW: f32 = 0.09;
/// Between its letters, also relative to that.
const SPACING: f32 = 0.08;
/// How many letters the bonus has, when it is at its highest.
const LONGEST: f32 = 17.0;
/// Between the frame and the filling.
const GAP: f32 = 2.0;
/// Room around the amber for its fire. Must be at least `GLOW_REACH` in `meter.wesl`.
const MARGIN: f32 = CELL / 2.0;
/// How quickly what is shown follows the game, as a part of the way per second.
const HASTE: f32 = 9.0;

/// What is written on the bars.
pub const CLOCK: Field = Field::new(|game| game.seconds_left(), clock);
pub const BONUS: Field = Field::new(
    |game| Some(game.visible_sim().speed_bonus()),
    |bonus| match bonus {
        0 => String::new(),
        _ => format!("SPEED BONUS +{bonus}"),
    },
);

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
    text: f32,
    // WebGL wants the size to be a multiple of 16 bytes.
    padding: f32,
}

premultiplied_material!(MeterMaterial, fragment "ui/meter.wesl");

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
    for (on, places) in Places::all() {
        let (speeding, playing) = (When::Speeding.on(on), When::Progressing.on(on));
        let [above, below] = places.bars;
        let size = places.bar_text;
        Painter::new(&mut commands, speeding, places.scale).panel(panel::strip(above));
        Painter::new(&mut commands, playing, places.scale).panel(panel::strip(below));

        let room = above.inflate(-GAP);
        let place = at(room.center(), z);
        let look = Look {
            middle: place.translation.xy(),
            half_size: room.half_size(),
            level: 0.0,
            heat: 0.0,
            text: LONGEST * size * (LETTER + SPACING) / 2.0,
            padding: 0.0,
        };
        let mesh = meshes.add(Rectangle::from_size(room.size() + 2.0 * MARGIN));
        let material = materials.add(MeterMaterial { look });
        commands.spawn(rehearsal(&mesh, &material, 1.0));
        commands.spawn((speeding, Mesh2d(mesh), MeshMaterial2d(material), place));
        commands.spawn((playing, Progress, filling(below.inflate(-GAP), z)));

        spawn_text(&mut commands, speeding, BONUS, above, size);
        spawn_text(&mut commands, When::Timed.on(on), CLOCK, below, size);
    }
}

/// In the middle of a bar, with a shadow to stand out from any filling.
fn spawn_text(commands: &mut Commands, shown: Shown, field: Field, bar: Rect, size: f32) {
    Painter::new(commands, shown, 1.0).spawn(
        bar.center(),
        (
            StatusLabel::new(field),
            text("", size, SPACING, INK),
            shadow(size, SHADOW, 1.0),
        ),
    );
}

fn fill_ignition(
    game: Res<Game>,
    time: Res<Time>,
    mut materials: ResMut<Assets<MeterMaterial>>,
    meters: Query<&MeshMaterial2d<MeterMaterial>, With<Shown>>,
) {
    let sim = game.visible_sim();
    let level = sim.ignition().unwrap_or(0.0);
    let heat = if sim.is_blazing() { 1.0 } else { 0.0 };
    // At once if nobody sees it.
    let is_shown = When::Speeding.holds(&game);
    let next = |from, to| {
        if is_shown {
            approach(from, to, HASTE * time.delta_secs())
        } else {
            to
        }
    };
    // Both orientations have one.
    for material in &meters {
        let Some(look) = materials.get(&material.0).map(|material| material.look) else {
            continue;
        };
        if look.level == level && look.heat == heat {
            continue;
        }
        if let Some(mut material) = materials.get_mut(&material.0) {
            material.look.level = next(look.level, level);
            material.look.heat = next(look.heat, heat);
        }
    }
}

fn fill_progress(
    game: Res<Game>,
    time: Res<Time>,
    mut level: Local<f32>,
    mut fillings: Query<(&Filling, &mut Sprite), With<Progress>>,
) {
    let target = (game.variant().info().progress)
        .and_then(|progress| progress(&game))
        .unwrap_or(0.0);
    *level = if game.is_at_title() {
        target
    } else {
        approach(*level, target, HASTE * time.delta_secs())
    };
    let is_urgent = game.seconds_left().is_some_and(|left| left <= HURRY);
    let color = if is_urgent { URGENT } else { CALM };
    for (filling, mut sprite) in &mut fillings {
        filling.fill(&mut sprite, *level, color);
    }
}
