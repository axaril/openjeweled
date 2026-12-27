//! Makes the finished picture look like an old video tape during a replay. `tape.wesl` does
//! the drawing.

use super::warp::Warp;
use crate::{game::Game, graphics::material::shader_path, window::layout::MainCamera};
use bevy::{
    asset::embedded_asset,
    core_pipeline::{
        Core2d, Core2dSystems,
        fullscreen_material::{
            FullscreenMaterial, FullscreenMaterialPlugin, fullscreen_material_system,
        },
        tonemapping::tonemapping,
    },
    ecs::{
        schedule::{ScheduleConfigs, ScheduleLabel},
        system::BoxedSystem,
    },
    prelude::*,
    render::{RenderApp, extract_component::ExtractComponent, render_resource::ShaderType},
    shader::ShaderRef,
};

/// How long the effect takes to come, in seconds of the slowed clock. It goes at once.
const EASE: f32 = 0.35;

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "tape.wesl");
    app.add_plugins(FullscreenMaterialPlugin::<Tape>::default());
}

/// Goes on the camera, but only while it shows, as it redraws the whole picture.
#[derive(Component, ExtractComponent, Clone, Copy, ShaderType, Default)]
#[extract_app(RenderApp)]
pub struct Tape {
    /// In seconds.
    time: f32,
    /// From 0, for an untouched picture, to 1.
    amount: f32,
    /// WebGL wants a multiple of 16 bytes.
    padding: Vec2,
}

impl FullscreenMaterial for Tape {
    fn fragment_shader() -> ShaderRef {
        shader_path!("graphics/effects/screen/tape.wesl").into()
    }

    fn schedule() -> impl ScheduleLabel + Clone {
        Core2d
    }

    fn schedule_configs(system: ScheduleConfigs<BoxedSystem>) -> ScheduleConfigs<BoxedSystem> {
        // The explosions are on the tape, so they are bent first.
        system
            .in_set(Core2dSystems::PostProcess)
            .after(fullscreen_material_system::<Warp>)
            .before(tonemapping)
    }
}

/// Bring the effect in when a replay starts, and cut it off when it ends.
pub fn play(
    mut commands: Commands,
    time: Res<Time>,
    game: Res<Game>,
    camera: Single<(Entity, Option<&mut Tape>), With<MainCamera>>,
) {
    let (camera, old) = camera.into_inner();
    let amount = ease(
        old.as_ref().map_or(0.0, |tape| tape.amount),
        game.is_replaying(),
        time.delta_secs(),
    );
    // It also runs for a moment at the start, so that the shader is ready when it is needed.
    if amount > 0.0 || time.elapsed_secs() <= 1.0 {
        let tape = Tape {
            time: time.elapsed_secs_wrapped(),
            amount,
            padding: Vec2::ZERO,
        };
        if let Some(mut old) = old {
            *old = tape;
        } else {
            commands.entity(camera).insert(tape);
        }
    } else if old.is_some() {
        commands.entity(camera).remove::<Tape>();
    }
}

fn ease(amount: f32, replaying: bool, seconds: f32) -> f32 {
    if replaying {
        (amount + seconds / EASE).min(1.0)
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comes_gradually_and_goes_at_once() {
        let halfway = ease(0.0, true, EASE / 2.0);
        assert!(halfway > 0.4 && halfway < 0.6);
        assert_eq!(ease(halfway, true, EASE), 1.0);
        assert_eq!(ease(1.0, false, 0.001), 0.0);
    }
}
