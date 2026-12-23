//! Short-lived decoration: shards, score popups, compliments and explosions. This spawns
//! them in answer to [`SimEvent`]s; `motion` moves them and takes them away. `blast` draws
//! an explosion, and `warp` bends the picture around it.

mod blast;
mod motion;
mod warp;

use crate::{
    Frame,
    game::SimEvent,
    gem::{self, GEM_COLORS, GemMaterial, Shard},
    layout::{BOARD, BOARD_SIZE, CELL, at, cell_center, z},
    replay::AWESOME_POINTS,
    sim::{COLORS, Event, Explosion, Match, Pos, SpecialKind},
};
use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
    sprite::Text2dShadow,
};
use blast::BlastMaterial;
use motion::{Exploding, Fading, Growing, Tumbling};
use warp::Warp;

/// Points a move needs for each compliment, best first.
const COMPLIMENTS: [(u32, &str); 5] = [
    (1200, "unbelievable"),
    (900, "extraordinary"),
    (650, "spectacular"),
    (450, "awesome"),
    (AWESOME_POINTS, "excellent"),
];

/// Size of a shard, compared with the piece of the gem it is cut from.
const SHARD_SCALE: f32 = 0.3;

/// How long an explosion lasts, in seconds.
const BLAST_LIFE: f32 = 0.8;

#[derive(Resource)]
struct EffectArt {
    /// By colour.
    shards: [Vec<Shard>; COLORS],
    flash: Handle<Image>,
    glow_ring: Handle<Image>,
    fire_ring: Handle<Image>,
    blast: (Handle<Mesh>, Handle<BlastMaterial>),
    compliments: Vec<(u32, Handle<Image>)>,
}

pub fn plugin(app: &mut App) {
    app.add_plugins((blast::plugin, warp::plugin))
        .add_systems(Startup, load)
        .add_systems(
            Update,
            (spawn, motion::systems(), bend).chain().in_set(Frame::Draw),
        );
}

/// A soft ball of light, white in the middle and orange at the edge.
fn flash() -> Image {
    const SIZE: u32 = 128;
    let middle = (SIZE - 1) as f32 / 2.0;
    let pixels = (0..SIZE * SIZE).flat_map(|i| {
        let offset = Vec2::new((i % SIZE) as f32, (i / SIZE) as f32) - middle;
        let light = (1.0 - offset.length() / middle).max(0.0);
        let byte = |x: f32| (x.min(1.0) * 255.0) as u8;
        [
            255,
            byte(0.45 + light * 0.9),
            byte(0.05 + light * light * 1.6),
            byte(light * light * (3.0 - 2.0 * light) * 1.15),
        ]
    });
    Image::new(
        Extent3d {
            width: SIZE,
            height: SIZE,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels.collect(),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

fn load(
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<GemMaterial>>,
    mut blasts: ResMut<Assets<BlastMaterial>>,
) {
    commands.insert_resource(EffectArt {
        shards: gem::build_shards(&mut meshes, &mut materials),
        flash: images.add(flash()),
        glow_ring: assets.load("art/effects/flame_gem_creation/flame_gem/large_ring.png"),
        fire_ring: assets.load("art/effects/flame_gem_creation/flame_gem/ring_of_flame.png"),
        blast: (meshes.add(blast::quad()), blasts.add(BlastMaterial {})),
        compliments: COMPLIMENTS
            .iter()
            .map(|(points, name)| {
                (
                    *points,
                    assets.load(format!("art/ui/compliments/{name}.png")),
                )
            })
            .collect(),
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
            Event::Matched(m) => show_match(&mut commands, &art, m),
            Event::Exploded(e) => show_explosion(&mut commands, &art, &mut counter, e),
            Event::MoveFinished { points, .. } => show_compliment(&mut commands, &art, *points),
            Event::Shuffled => announce_shuffle(&mut commands),
            Event::SwapRejected => {}
        }
    }
}

/// Matched gems only shrink away, in `draw_gems`. Shards are for explosions.
fn show_match(commands: &mut Commands, art: &EffectArt, m: &Match) {
    let center = |p: &Pos| cell_center(p.row as f32, p.col as f32);
    if m.special == Some(SpecialKind::Flame) {
        ignite(commands, art, center(&m.origin));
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
    explode(commands, art, counter, center);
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

fn show_compliment(commands: &mut Commands, art: &EffectArt, points: u32) {
    let earned = art.compliments.iter().find(|(least, _)| points >= *least);
    if let Some((_, image)) = earned {
        commands.spawn((
            Sprite::from_image(image.clone()),
            announcement_place(),
            Fading::new(1.8).popping(),
        ));
    }
}

fn announce_shuffle(commands: &mut Commands) {
    commands.spawn((
        Text2d::new("No more moves\nNew gems!"),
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
        Fading::new(2.5).popping(),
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

/// A picture that grows in place and fades.
fn swell(
    commands: &mut Commands,
    image: &Handle<Image>,
    transform: Transform,
    life: f32,
    growing: Growing,
) {
    commands.spawn((
        Sprite::from_image(image.clone()),
        transform.with_scale(Vec3::new(growing.from, growing.from, 1.0)),
        Fading::new(life),
        growing,
    ));
}

/// A flame gem is made.
fn ignite(commands: &mut Commands, art: &EffectArt, center: Vec2) {
    for (image, life, from, to, turn, lift) in [
        (&art.flash, 0.35, 0.5, 2.0, 0.0, 0.0),
        (&art.glow_ring, 0.45, 1.5, 0.6, 0.0, 0.1),
        (&art.fire_ring, 0.55, 0.4, 1.2, 4.0, 0.2),
    ] {
        let transform = at(center.x, center.y, z::SHARDS + 1.0 + lift);
        swell(commands, image, transform, life, Growing { from, to, turn });
    }
}

/// A flame gem goes off.
fn explode(commands: &mut Commands, art: &EffectArt, counter: &mut Counter, center: Vec2) {
    let seed = counter.next() as u16;
    let (mesh, material) = &art.blast;
    commands.spawn((
        Mesh2d(mesh.clone()),
        MeshMaterial2d(material.clone()),
        blast::pack(0.0, seed),
        // Behind the shards, which fly out of it.
        at(center.x, center.y, z::SHARDS - 1.0).with_scale(blast::SCALE),
        Fading::new(BLAST_LIFE),
        Exploding { seed },
    ));
}

/// Bend the picture around the explosions.
fn bend(
    mut commands: Commands,
    time: Res<Time>,
    explosions: Query<(&Transform, &Fading), With<Exploding>>,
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
        explosions
            .iter()
            .map(|(place, fading)| (place.translation.xy(), fading.progress())),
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
