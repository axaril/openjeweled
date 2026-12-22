//! Short-lived decoration: shards, score popups and compliments.

use crate::{
    Frame,
    board::GEM_COLORS,
    game::SimEvent,
    layout::{BOARD, BOARD_SIZE, at, cell_center, z},
    replay::AWESOME_POINTS,
    sim::Event,
};
use bevy::{prelude::*, sprite::Text2dShadow};

/// Points a move needs for each compliment, best first.
const COMPLIMENTS: [(u32, &str); 5] = [
    (1200, "unbelievable"),
    (900, "extraordinary"),
    (650, "spectacular"),
    (450, "awesome"),
    (AWESOME_POINTS, "excellent"),
];

const SHARDS_PER_GEM: u32 = 6;
const SHARD_FRAMES: f32 = 40.0;
const SHARD_SIZE: f32 = 30.0;

#[derive(Resource)]
struct EffectArt {
    shards: Handle<Image>,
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

#[derive(Component)]
struct Spinning {
    frame: f32,
    speed: f32,
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, load)
        .add_systems(Update, (spawn, animate).chain().in_set(Frame::Draw));
}

fn load(mut commands: Commands, assets: Res<AssetServer>) {
    commands.insert_resource(EffectArt {
        shards: assets.load("gems/special/sheets/gem_shards.png"),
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
                for p in &m.cells {
                    let center = cell_center(p.row as f32, p.col as f32);
                    for _ in 0..SHARDS_PER_GEM {
                        *count = count.wrapping_add(1) % 10_000;
                        let angle = spread(*count) * std::f32::consts::TAU;
                        let speed = 120.0 + 260.0 * spread(*count * 7 + 3);
                        commands.spawn((
                            Sprite {
                                image: art.shards.clone(),
                                color,
                                rect: Some(shard_frame(0.0)),
                                ..default()
                            },
                            at(center.x, center.y, z::SHARDS),
                            Fading {
                                age: 0.0,
                                life: 0.7,
                                velocity: Vec2::from_angle(angle) * speed + Vec2::Y * 120.0,
                                gravity: 900.0,
                                pop: false,
                            },
                            Spinning {
                                frame: spread(*count * 3) * SHARD_FRAMES,
                                speed: 40.0,
                            },
                        ));
                    }
                }
                let middle = m
                    .cells
                    .iter()
                    .map(|p| cell_center(p.row as f32, p.col as f32))
                    .sum::<Vec2>()
                    / m.cells.len() as f32;
                commands.spawn((
                    Text2d::new(m.points.to_string()),
                    TextFont {
                        font_size: FontSize::Px(52.0 + 6.0 * m.cause.depth.min(6) as f32),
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

fn shard_frame(frame: f32) -> Rect {
    let left = (frame % SHARD_FRAMES).floor() * SHARD_SIZE;
    Rect::new(left, 0.0, left + SHARD_SIZE, SHARD_SIZE)
}

type Effect<'a> = (
    Entity,
    &'a mut Fading,
    &'a mut Transform,
    Option<&'a mut Spinning>,
    Option<&'a mut Sprite>,
    Option<&'a mut TextColor>,
    Option<&'a mut Text2dShadow>,
);

fn animate(mut commands: Commands, time: Res<Time>, mut effects: Query<Effect>) {
    let dt = time.delta_secs();
    for (entity, mut fading, mut transform, spinning, sprite, text, shadow) in &mut effects {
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
        // Hold, then fade over the last 40%.
        let alpha = ((1.0 - fading.age / fading.life) / 0.4).min(1.0);
        if let Some(mut sprite) = sprite {
            sprite.color.set_alpha(alpha);
            if let Some(mut spinning) = spinning {
                spinning.frame += spinning.speed * dt;
                sprite.rect = Some(shard_frame(spinning.frame));
            }
        }
        if let Some(mut text) = text {
            text.0.set_alpha(alpha);
        }
        if let Some(mut shadow) = shadow {
            shadow.color.set_alpha(alpha);
        }
    }
}
