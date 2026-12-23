//! Short-lived decoration: shards, score popups and compliments and explosions.

use crate::{
    Frame,
    blast::{self, BlastMaterial},
    board::GEM_COLORS,
    game::SimEvent,
    gem::{self, GemMaterial, Shard},
    layout::{BOARD, BOARD_SIZE, CELL, at, cell_center, z},
    replay::AWESOME_POINTS,
    sim::{COLORS, Event, SpecialKind},
    warp::Warp,
};
use bevy::{
    asset::RenderAssetUsages,
    mesh::MeshTag,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
    sprite::Text2dShadow,
};
use std::f32::consts::TAU;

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

/// How often a shard sparkles, in flashes per second.
const SPARKLE_RATE: f32 = 3.0;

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

/// Fades out and despawns.
#[derive(Component)]
struct Fading {
    age: f32,
    life: f32,
    velocity: Vec2,
    gravity: f32,
    /// Grow into place at the start.
    pop: bool,
}

/// Turns in all three dimensions and sparkles, as a shard does.
#[derive(Component)]
struct Tumbling {
    axis: Dir3,
    /// Radians per second.
    speed: f32,
    /// From 0 to 1. Keeps the shards from sparkling in step.
    phase: f32,
}

/// Changes size over its life, quickly at first, and turns.
#[derive(Component)]
struct Growing {
    from: f32,
    to: f32,
    /// Radians per second.
    turn: f32,
}

/// An explosion, which `blast.wesl` plays once over its life.
#[derive(Component)]
struct Exploding {
    seed: u16,
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, load)
        .add_systems(Update, (spawn, animate, bend).chain().in_set(Frame::Draw));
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

fn spawn(
    mut commands: Commands,
    mut events: MessageReader<SimEvent>,
    art: Res<EffectArt>,
    mut count: Local<u32>,
) {
    for SimEvent(event) in events.read() {
        match event {
            Event::Matched(m) => {
                let color = GEM_COLORS[m.color];
                // Matched gems only shrink away, in `draw_gems`. Shards are for explosions.
                if m.special == Some(SpecialKind::Flame) {
                    let center = cell_center(m.origin.row as f32, m.origin.col as f32);
                    ignite(&mut commands, &art, center);
                }
                let middle = m
                    .cells
                    .iter()
                    .map(|p| cell_center(p.row as f32, p.col as f32))
                    .sum::<Vec2>()
                    / m.cells.len() as f32;
                show_points(&mut commands, m.points, m.cause.depth, middle, color);
            }
            Event::Exploded(e) => {
                for gem in &e.gems {
                    let from = cell_center(gem.y, gem.col as f32);
                    scatter_shards(&mut commands, &art.shards[gem.color], &mut count, from);
                }
                let center = cell_center(e.y, e.col as f32);
                explode(&mut commands, &art, &mut count, center);
                if e.points > 0 {
                    // Lower, to keep clear of the points for the match.
                    let below = center + Vec2::Y * CELL * 0.8;
                    show_points(&mut commands, e.points, e.cause.depth, below, Color::WHITE);
                }
            }
            Event::MoveFinished { points, .. } => {
                if let Some((_, image)) = art.compliments.iter().find(|(least, _)| points >= least)
                {
                    let middle = BOARD + BOARD_SIZE / 2.0;
                    commands.spawn((
                        Sprite::from_image(image.clone()),
                        at(middle.x, middle.y, z::POPUPS + 1.0),
                        Fading {
                            age: 0.0,
                            life: 1.8,
                            velocity: Vec2::ZERO,
                            gravity: 0.0,
                            pop: true,
                        },
                    ));
                }
            }
            Event::Shuffled => {
                let middle = BOARD + BOARD_SIZE / 2.0;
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
                    at(middle.x, middle.y, z::POPUPS + 1.0),
                    Fading {
                        age: 0.0,
                        life: 2.5,
                        velocity: Vec2::ZERO,
                        gravity: 0.0,
                        pop: true,
                    },
                ));
            }
            Event::SwapRejected => {}
        }
    }
}

/// Break the gem centred on `from`. The pieces start out in their places in the gem.
fn scatter_shards(commands: &mut Commands, shards: &[Shard], count: &mut u32, from: Vec2) {
    for shard in shards {
        *count = count.wrapping_add(1) % 10_000;
        let outwards = shard.offset.xy().to_angle();
        let angle = outwards + (spread(*count) - 0.5) * 1.5;
        let speed = 120.0 + 260.0 * spread(*count * 7 + 3);
        let place = shard.offset * CELL / 2.0;
        let axis = Vec3::new(
            spread(*count * 3) - 0.5,
            spread(*count * 5 + 1) - 0.5,
            spread(*count * 11) - 0.5,
        );
        commands.spawn((
            Mesh2d(shard.mesh.clone()),
            MeshMaterial2d(shard.material.clone()),
            gem::pack(0.0, 1.0, 0.0),
            // Design space has y down.
            at(from.x + place.x, from.y - place.y, z::SHARDS)
                .with_scale(Vec3::splat(CELL / 2.0 * SHARD_SCALE)),
            Fading {
                age: 0.0,
                life: 0.7,
                velocity: Vec2::from_angle(angle) * speed + Vec2::Y * 120.0,
                gravity: 900.0,
                pop: false,
            },
            Tumbling {
                axis: Dir3::new(axis).unwrap_or(Dir3::X),
                speed: 5.0 + 7.0 * spread(*count * 13),
                phase: spread(*count * 17),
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
        Fading {
            age: 0.0,
            life: 1.1,
            velocity: Vec2::Y * 55.0,
            gravity: 0.0,
            pop: true,
        },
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
        Fading {
            age: 0.0,
            life,
            velocity: Vec2::ZERO,
            gravity: 0.0,
            pop: false,
        },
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
fn explode(commands: &mut Commands, art: &EffectArt, count: &mut u32, center: Vec2) {
    *count = count.wrapping_add(1) % 10_000;
    let seed = *count as u16;
    let (mesh, material) = &art.blast;
    commands.spawn((
        Mesh2d(mesh.clone()),
        MeshMaterial2d(material.clone()),
        blast::pack(0.0, seed),
        // Behind the shards, which fly out of it.
        at(center.x, center.y, z::SHARDS - 1.0).with_scale(blast::SCALE),
        Fading {
            age: 0.0,
            life: BLAST_LIFE,
            velocity: Vec2::ZERO,
            gravity: 0.0,
            pop: false,
        },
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
            .map(|(place, fading)| (place.translation.xy(), fading.age / fading.life)),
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

type Effect<'a> = (
    Entity,
    &'a mut Fading,
    &'a mut Transform,
    Option<&'a Tumbling>,
    Option<&'a Exploding>,
    Option<&'a mut MeshTag>,
    Option<&'a Growing>,
    Option<&'a mut Sprite>,
    Option<&'a mut TextColor>,
    Option<&'a mut Text2dShadow>,
);

fn animate(mut commands: Commands, time: Res<Time>, mut effects: Query<Effect>) {
    let dt = time.delta_secs();
    for (
        entity,
        mut fading,
        mut transform,
        tumbling,
        exploding,
        mut tag,
        growing,
        sprite,
        text,
        shadow,
    ) in &mut effects
    {
        fading.age += dt;
        if fading.age >= fading.life {
            commands.entity(entity).despawn();
            continue;
        }
        let fall = fading.gravity * dt;
        fading.velocity.y -= fall;
        transform.translation += (fading.velocity * dt).extend(0.0);
        if fading.pop {
            let t = (fading.age / 0.18).min(1.0);
            // Overshoot slightly, then settle.
            let scale = t * (1.0 + 0.6 * (1.0 - t));
            transform.scale = Vec3::new(scale, scale, 1.0);
        }
        let t = fading.age / fading.life;
        if let Some(growing) = growing {
            let eased = 1.0 - (1.0 - t) * (1.0 - t);
            let scale = growing.from + (growing.to - growing.from) * eased;
            transform.scale = Vec3::new(scale, scale, 1.0);
            transform.rotate_z(growing.turn * dt);
        }
        // Hold, then fade over the last 40%.
        let alpha = ((1.0 - t) / 0.4).min(1.0);
        if let (Some(exploding), Some(tag)) = (exploding, &mut tag) {
            tag.set_if_neq(blast::pack(t, exploding.seed));
        }
        if let (Some(tumbling), Some(tag)) = (tumbling, &mut tag) {
            transform.rotate(Quat::from_axis_angle(*tumbling.axis, tumbling.speed * dt));
            // Short flashes, dark in between.
            let beat = (fading.age * SPARKLE_RATE + tumbling.phase) * TAU;
            let sparkle = beat.sin().max(0.0).powi(3);
            tag.set_if_neq(gem::pack(0.0, alpha, sparkle));
        }
        if let Some(mut sprite) = sprite {
            sprite.color.set_alpha(alpha);
        }
        if let Some(mut text) = text {
            text.0.set_alpha(alpha);
        }
        if let Some(mut shadow) = shadow {
            shadow.color.set_alpha(alpha);
        }
    }
}
