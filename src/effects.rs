//! Short-lived decoration: shards, score popups, compliments and explosions. This spawns
//! them in answer to [`SimEvent`]s; `motion` moves them and takes them away. `blast` draws
//! an explosion, and `warp` bends the picture around it. `ignite` draws the making of a flame
//! gem, `charge` that of a lightning gem, and `strike` a lightning gem going off.
//! `tape` makes a replay look like an old video tape.

mod blast;
mod burst;
mod charge;
mod ignite;
mod motion;
mod strike;
mod tape;
mod warp;

use crate::{
    Frame,
    game::{Action, Game, SimEvent},
    gem::{self, GEM_COLORS, GemMaterial, Shard},
    layout::{BOARD, BOARD_SIZE, CELL, at, cell_center, z},
    replay::AWESOME_POINTS,
    sim::{
        Blasted, COLORS, Event, Explosion, Match, Pos, SIZE, STRIKE_DELAY, STRIKE_SPREAD,
        SpecialKind, TICK_HZ, strike_reach,
    },
};
use bevy::{prelude::*, sprite::Text2dShadow, sprite_render::Material2d};
use blast::BlastMaterial;
use charge::ChargeMaterial;
use ignite::IgniteMaterial;
use motion::{Bursting, Fading, Tumbling};
use std::f32::consts::FRAC_PI_2;
use strike::StrikeMaterial;
use warp::Warp;

/// Points a move needs for each compliment, best first. `sound.rs` has a choir for each.
pub const COMPLIMENTS: [(u32, &str); 5] = [
    (1200, "Unbelievable!"),
    (900, "Extraordinary!"),
    (650, "Spectacular!"),
    (450, "Awesome!"),
    (AWESOME_POINTS, "Excellent!"),
];

/// Size of a shard, compared with the piece of the gem it is cut from.
const SHARD_SCALE: f32 = 0.3;

/// How long an explosion lasts, in seconds.
const BLAST_LIFE: f32 = 0.6;

/// How long the making of a flame gem is shown, in seconds.
const IGNITE_LIFE: f32 = 0.7;

/// The same for a lightning gem.
const CHARGE_LIFE: f32 = 0.7;

/// How long the flash at a gem that lightning destroys lasts, in seconds.
const ZAP_FLASH: f32 = 0.32;

/// How long the lightning is drawn, in seconds: until the last flash is over.
const STRIKE_LIFE: f32 = (STRIKE_DELAY + STRIKE_SPREAD) as f32 / TICK_HZ as f32 + ZAP_FLASH;

/// How long the picture is bent around each gem that lightning destroys, in seconds.
const ZAP_LIFE: f32 = 0.6;

/// Size of that bend, compared with the one around a flame gem. It is smaller as there are many.
const ZAP_SIZE: f32 = 0.6;

/// An explosion, which bends the picture.
#[derive(Component)]
struct Exploding {
    /// 1 for that of a flame gem.
    size: f32,
}

#[derive(Resource)]
struct EffectArt {
    /// By colour.
    shards: [Vec<Shard>; COLORS],
    blast: (Handle<Mesh>, Handle<BlastMaterial>),
    ignite: (Handle<Mesh>, Handle<IgniteMaterial>),
    charge: (Handle<Mesh>, Handle<ChargeMaterial>),
    /// By how many cells the lightning goes, see [`strike_reach`].
    strikes: [(Handle<Mesh>, Handle<StrikeMaterial>); SIZE],
}

pub fn plugin(app: &mut App) {
    app.add_plugins((
        burst::plugin,
        blast::plugin,
        ignite::plugin,
        charge::plugin,
        strike::plugin,
        warp::plugin,
        tape::plugin,
    ))
    .add_systems(Startup, load)
    .add_systems(
        Update,
        (
            (
                spawn,
                clear,
                motion::systems().run_if(|game: Res<Game>| !game.is_paused()),
                bend,
            )
                .chain(),
            tape::play,
        )
            .in_set(Frame::Draw),
    );
}

fn load(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<GemMaterial>>,
    mut blasts: ResMut<Assets<BlastMaterial>>,
    mut ignitions: ResMut<Assets<IgniteMaterial>>,
    mut charges: ResMut<Assets<ChargeMaterial>>,
    mut strikes: ResMut<Assets<StrikeMaterial>>,
) {
    let strip = meshes.add(strike::quad());
    commands.insert_resource(EffectArt {
        shards: gem::build_shards(&mut meshes, &mut materials),
        blast: (meshes.add(blast::quad()), blasts.add(BlastMaterial {})),
        ignite: (meshes.add(ignite::quad()), ignitions.add(IgniteMaterial {})),
        charge: (meshes.add(charge::quad()), charges.add(ChargeMaterial {})),
        strikes: std::array::from_fn(|reach| {
            let material = StrikeMaterial::new(reach, STRIKE_LIFE, ZAP_FLASH);
            (strip.clone(), strikes.add(material))
        }),
    });
}

/// Scatter that needs no RNG: `n` picks a well-spread value from 0 to 1.
fn spread(n: u32) -> f32 {
    (n as f32 * 0.618_034).fract()
}

/// Numbers the effects of a game, to vary them with [`spread`].
#[derive(Default)]
struct Counter(u32);

impl Counter {
    fn next(&mut self) -> u32 {
        self.0 = self.0.wrapping_add(1) % 10_000;
        self.0
    }
}

fn spawn(
    mut commands: Commands,
    mut events: MessageReader<SimEvent>,
    art: Res<EffectArt>,
    mut counter: Local<Counter>,
) {
    for SimEvent(event) in events.read() {
        match event {
            Event::Matched(m) => show_match(&mut commands, &art, &mut counter, m),
            Event::Exploded(e) => show_explosion(&mut commands, &art, &mut counter, e),
            Event::Struck(gem) => zap(&mut commands, &art, &mut counter, gem),
            Event::MoveFinished { points, .. } => show_compliment(&mut commands, *points),
            Event::Shuffled => announce_shuffle(&mut commands),
            Event::Landed | Event::SwapRejected => {}
        }
    }
}

/// Take the effects away when another board is shown, where they would be out of place.
fn clear(
    mut commands: Commands,
    game: Res<Game>,
    mut actions: MessageReader<Action>,
    mut was_replaying: Local<bool>,
    effects: Query<Entity, With<Fading>>,
) {
    let is_new = actions
        .read()
        .any(|action| matches!(action, Action::NewGame));
    let is_replaying = game.is_replaying();
    if is_new || is_replaying != *was_replaying {
        for effect in &effects {
            commands.entity(effect).despawn();
        }
    }
    *was_replaying = is_replaying;
}

/// Matched gems only shrink away, in `draw_gems`. Shards are for explosions.
fn show_match(commands: &mut Commands, art: &EffectArt, counter: &mut Counter, m: &Match) {
    let center = |p: &Pos| cell_center(p.row as f32, p.col as f32);
    match m.special {
        Some(SpecialKind::Flame) => ignite(commands, art, counter, center(&m.origin)),
        Some(SpecialKind::Lightning) => charge(commands, art, counter, center(&m.origin)),
        Some(SpecialKind::Hypercube) | None => {}
    }
    let middle = m.cells.iter().map(center).sum::<Vec2>() / m.cells.len() as f32;
    show_points(
        commands,
        m.points,
        m.cause.depth,
        middle,
        GEM_COLORS[m.color],
    );
}

fn show_explosion(
    commands: &mut Commands,
    art: &EffectArt,
    counter: &mut Counter,
    explosion: &Explosion,
) {
    for gem in &explosion.gems {
        let from = cell_center(gem.y, gem.col as f32);
        scatter_shards(commands, &art.shards[gem.color], counter, from);
    }
    let center = cell_center(explosion.y, explosion.col as f32);
    if explosion.kind == SpecialKind::Lightning {
        let reach = strike_reach(explosion.y, explosion.col);
        strike(commands, art, counter, center, reach);
    } else {
        explode(commands, art, counter, center);
    }
    if explosion.points > 0 {
        // Lower, to keep clear of the points for the match.
        let below = center + Vec2::Y * CELL * 0.8;
        show_points(
            commands,
            explosion.points,
            explosion.cause.depth,
            below,
            Color::WHITE,
        );
    }
}

fn show_compliment(commands: &mut Commands, points: u32) {
    let earned = COMPLIMENTS.iter().find(|(least, _)| points >= *least);
    if let Some((_, compliment)) = earned {
        announce(commands, compliment, 1.8);
    }
}

fn announce_shuffle(commands: &mut Commands) {
    announce(commands, "No more moves\nNew gems!", 2.5);
}

/// Show text over the middle of the board. `life` is in seconds.
fn announce(commands: &mut Commands, text: &str, life: f32) {
    commands.spawn((
        Text2d::new(text),
        TextFont {
            font_size: FontSize::Px(80.0),
            ..default()
        },
        TextLayout::justify(Justify::Center),
        Text2dShadow {
            offset: Vec2::new(4.0, -4.0),
            color: Color::BLACK,
        },
        announcement_place(),
        Fading::new(life).popping(),
    ));
}

/// The middle of the board, in front of the points.
fn announcement_place() -> Transform {
    let middle = BOARD + BOARD_SIZE / 2.0;
    at(middle.x, middle.y, z::POPUPS + 1.0)
}

/// Break the gem centred on `from`. The pieces start out in their places in the gem.
fn scatter_shards(commands: &mut Commands, shards: &[Shard], counter: &mut Counter, from: Vec2) {
    for shard in shards {
        let n = counter.next();
        let outwards = shard.offset.xy().to_angle();
        let angle = outwards + (spread(n) - 0.5) * 1.5;
        let speed = 120.0 + 260.0 * spread(n * 7 + 3);
        let place = shard.offset * CELL / 2.0;
        let axis = Vec3::new(
            spread(n * 3) - 0.5,
            spread(n * 5 + 1) - 0.5,
            spread(n * 11) - 0.5,
        );
        commands.spawn((
            Mesh2d(shard.mesh.clone()),
            MeshMaterial2d(shard.material.clone()),
            gem::pack(0.0, 1.0, 0.0),
            // Design space has y down.
            at(from.x + place.x, from.y - place.y, z::SHARDS)
                .with_scale(Vec3::splat(CELL / 2.0 * SHARD_SCALE)),
            Fading::new(0.7)
                .moving(Vec2::from_angle(angle) * speed + Vec2::Y * 120.0)
                .falling(900.0),
            Tumbling {
                axis: Dir3::new(axis).unwrap_or(Dir3::X),
                speed: 5.0 + 7.0 * spread(n * 13),
                phase: spread(n * 17),
            },
        ));
    }
}

fn show_points(commands: &mut Commands, points: u32, depth: u32, middle: Vec2, color: Color) {
    commands.spawn((
        Text2d::new(points.to_string()),
        TextFont {
            font_size: FontSize::Px(52.0 + 6.0 * depth.min(6) as f32),
            ..default()
        },
        TextColor(color),
        Text2dShadow {
            offset: Vec2::new(3.0, -3.0),
            color: Color::BLACK,
        },
        at(middle.x, middle.y, z::POPUPS),
        Fading::new(1.1).moving(Vec2::Y * 55.0).popping(),
    ));
}

/// A flame gem is made.
fn ignite(commands: &mut Commands, art: &EffectArt, counter: &mut Counter, center: Vec2) {
    // In front of the gem, which it lights up.
    let place = at(center.x, center.y, z::SHARDS + 1.0);
    commands.spawn(play(&art.ignite, counter, place, IGNITE_LIFE));
}

/// A flame gem goes off.
fn explode(commands: &mut Commands, art: &EffectArt, counter: &mut Counter, center: Vec2) {
    // Behind the shards, which fly out of it.
    let place = at(center.x, center.y, z::SHARDS - 1.0);
    commands.spawn((
        play(&art.blast, counter, place, BLAST_LIFE),
        Exploding { size: 1.0 },
    ));
}

/// A lightning gem is made.
fn charge(commands: &mut Commands, art: &EffectArt, counter: &mut Counter, center: Vec2) {
    let place = at(center.x, center.y, z::SHARDS + 1.0);
    commands.spawn(play(&art.charge, counter, place, CHARGE_LIFE));
}

/// A lightning gem goes off, along its row and its column. `reach` is how many cells it goes.
fn strike(
    commands: &mut Commands,
    art: &EffectArt,
    counter: &mut Counter,
    center: Vec2,
    reach: usize,
) {
    for angle in [0.0, FRAC_PI_2] {
        let place =
            at(center.x, center.y, z::SHARDS - 1.0).with_rotation(Quat::from_rotation_z(angle));
        commands.spawn(play(&art.strikes[reach], counter, place, STRIKE_LIFE));
    }
}

/// Lightning destroys a gem, which breaks. `strike.wesl` draws the flash.
fn zap(commands: &mut Commands, art: &EffectArt, counter: &mut Counter, gem: &Blasted) {
    let center = cell_center(gem.y, gem.col as f32);
    scatter_shards(commands, &art.shards[gem.color], counter, center);
    // Bends the picture without drawing anything.
    commands.spawn((
        at(center.x, center.y, z::SHARDS),
        Fading::new(ZAP_LIFE),
        Exploding { size: ZAP_SIZE },
    ));
}

/// An effect that a shader plays once. `life` is in seconds.
fn play<M: Material2d>(
    (mesh, material): &(Handle<Mesh>, Handle<M>),
    counter: &mut Counter,
    place: Transform,
    life: f32,
) -> impl Bundle + use<M> {
    let seed = counter.next() as u16;
    (
        Mesh2d(mesh.clone()),
        MeshMaterial2d(material.clone()),
        burst::pack(0.0, seed),
        place.with_scale(burst::SCALE),
        Fading::new(life),
        Bursting { seed },
    )
}

/// Bend the picture around the explosions.
fn bend(
    mut commands: Commands,
    time: Res<Time>,
    explosions: Query<(&Transform, &Fading, &Exploding)>,
    camera: Single<(Entity, &Transform, &Projection, Option<&mut Warp>), With<Camera2d>>,
) {
    let (camera, place, projection, old) = camera.into_inner();
    let Projection::Orthographic(projection) = projection else {
        return;
    };
    let middle = place.translation.xy();
    let view = Rect {
        min: projection.area.min + middle,
        max: projection.area.max + middle,
    };
    let warp = Warp::new(
        view,
        explosions.iter().map(|(place, fading, exploding)| {
            (place.translation.xy(), fading.progress(), exploding.size)
        }),
    );
    // It also runs for a moment at the start, so that the shader is ready when it is needed.
    if warp.is_idle() && time.elapsed_secs() > 1.0 {
        if old.is_some() {
            commands.entity(camera).remove::<Warp>();
        }
    } else if let Some(mut old) = old {
        old.set_if_neq(warp);
    } else {
        commands.entity(camera).insert(warp);
    }
}
