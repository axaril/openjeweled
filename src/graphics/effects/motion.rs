//! Moves, turns, sparkles and fades the effects, each by its components, until they are over.

use super::specials::burst;
use crate::graphics::gem;
use bevy::{
    ecs::schedule::ScheduleConfigs, ecs::system::ScheduleSystem, mesh::MeshTag, prelude::*,
    sprite::Text2dShadow,
};
use std::f32::consts::TAU;

/// How often a shard sparkles, in flashes per second.
const SPARKLE_RATE: f32 = 3.0;

/// Moves, fades out and despawns.
#[derive(Component)]
pub struct Fading {
    /// In seconds, as is `life`.
    age: f32,
    life: f32,
    /// In world units per second, y up.
    velocity: Vec2,
    gravity: f32,
    /// Grow into place at the start.
    pop: bool,
}

impl Fading {
    /// Stays in place. `life` is in seconds.
    pub fn new(life: f32) -> Self {
        Self {
            age: 0.0,
            life,
            velocity: Vec2::ZERO,
            gravity: 0.0,
            pop: false,
        }
    }

    pub fn moving(self, velocity: Vec2) -> Self {
        Self { velocity, ..self }
    }

    pub fn falling(self, gravity: f32) -> Self {
        Self { gravity, ..self }
    }

    pub fn popping(self) -> Self {
        Self { pop: true, ..self }
    }

    /// From 0 to 1 over its life.
    pub fn progress(&self) -> f32 {
        self.age / self.life
    }

    /// Holds, then fades over the last 40%.
    fn alpha(&self) -> f32 {
        ((1.0 - self.progress()) / 0.4).min(1.0)
    }
}

/// Turns in all three dimensions and sparkles, as a shard does.
#[derive(Component)]
pub struct Tumbling {
    pub axis: Dir3,
    /// Radians per second.
    pub speed: f32,
    /// From 0 to 1. Keeps the shards from sparkling in step.
    pub phase: f32,
}

/// Played once over its life by a shader. See `burst`.
#[derive(Component)]
pub struct Bursting {
    pub seed: u16,
}

pub fn systems() -> ScheduleConfigs<ScheduleSystem> {
    // The others go by the age that the first one sets.
    (age, tumble, play, fade).chain()
}

fn age(
    mut commands: Commands,
    time: Res<Time>,
    mut effects: Query<(Entity, &mut Fading, &mut Transform)>,
) {
    let dt = time.delta_secs();
    for (entity, mut fading, mut transform) in &mut effects {
        fading.age += dt;
        if fading.age >= fading.life {
            commands.entity(entity).despawn();
            continue;
        }
        let fall = fading.gravity * dt;
        fading.velocity.y -= fall;
        // Bevy works out again where everything is whose transform is touched, so spare what rests.
        if fading.velocity != Vec2::ZERO {
            transform.translation += (fading.velocity * dt).extend(0.0);
        }
        if fading.pop {
            let t = (fading.age / 0.18).min(1.0);
            // Overshoot slightly, then settle.
            let scale = t * (1.0 + 0.6 * (1.0 - t));
            let scale = Vec3::new(scale, scale, 1.0);
            if transform.scale != scale {
                transform.scale = scale;
            }
        }
    }
}

fn tumble(time: Res<Time>, mut effects: Query<(&Fading, &Tumbling, &mut Transform, &mut MeshTag)>) {
    for (fading, tumbling, mut transform, mut tag) in &mut effects {
        let angle = tumbling.speed * time.delta_secs();
        transform.rotate(Quat::from_axis_angle(*tumbling.axis, angle));
        // Short flashes, dark in between.
        let beat = (fading.age * SPARKLE_RATE + tumbling.phase) * TAU;
        let sparkle = beat.sin().max(0.0).powi(3);
        tag.set_if_neq(gem::pack(0.0, fading.alpha(), sparkle));
    }
}

fn play(mut effects: Query<(&Fading, &Bursting, &mut MeshTag)>) {
    for (fading, bursting, mut tag) in &mut effects {
        tag.set_if_neq(burst::pack(fading.progress(), bursting.seed));
    }
}

/// Fades text. The shaders fade the rest by its tag.
fn fade(
    mut texts: Query<(&Fading, &mut TextColor)>,
    mut shadows: Query<(&Fading, &mut Text2dShadow)>,
) {
    for (fading, mut text) in &mut texts {
        let faded = text.0.with_alpha(fading.alpha());
        text.set_if_neq(TextColor(faded));
    }
    for (fading, mut shadow) in &mut shadows {
        let faded = shadow.color.with_alpha(fading.alpha());
        if shadow.color != faded {
            shadow.color = faded;
        }
    }
}
