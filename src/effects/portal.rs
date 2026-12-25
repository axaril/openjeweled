//! Bends the whole picture out of shape and back while one scene takes the place of another.
//! `portal.wesl` does the bending, and `game/transition.rs` says when.

use super::tape::Tape;
use crate::{
    game::{Style, Transition},
    material::shader_path,
};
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

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "portal.wesl");
    app.add_plugins(FullscreenMaterialPlugin::<Portal>::default());
}

/// Goes on the camera, but only during a transition, as it redraws the whole picture.
#[derive(Component, ExtractComponent, Clone, Copy, ShaderType, Default, PartialEq)]
#[extract_app(RenderApp)]
pub struct Portal {
    /// The colour of its light, which is linear. The last number is not used.
    light: Vec4,
    /// From 0, for an untouched picture, to 1, when nothing of it is left.
    amount: f32,
    /// 1 while it closes, and -1 while it opens.
    way: f32,
    /// Which way it turns: 1 or -1.
    turn: f32,
    /// 0 for a whirl, 1 for a rush forwards, and 2 for a kaleidoscope.
    kind: u32,
}

impl Portal {
    fn new(transition: &Transition) -> Self {
        let (light, turn, kind) = match transition.style() {
            Style::Kaleidoscope => (Color::srgb(0.75, 0.90, 1.0), 1.0, 2),
            Style::Whirl => (Color::srgb(0.10, 0.80, 0.86), 1.0, 0),
            Style::Rush => (Color::srgb(1.0, 0.58, 0.18), 1.0, 1),
            Style::Unwind => (Color::srgb(0.48, 0.52, 1.0), -1.0, 0),
        };
        Self {
            light: light.to_linear().to_vec4(),
            amount: transition.amount(),
            way: if transition.is_closing() { 1.0 } else { -1.0 },
            turn,
            kind,
        }
    }
}

impl FullscreenMaterial for Portal {
    fn fragment_shader() -> ShaderRef {
        shader_path!("effects/portal.wesl").into()
    }

    fn schedule() -> impl ScheduleLabel + Clone {
        Core2d
    }

    fn schedule_configs(system: ScheduleConfigs<BoxedSystem>) -> ScheduleConfigs<BoxedSystem> {
        // It swallows all the others.
        system
            .in_set(Core2dSystems::PostProcess)
            .after(fullscreen_material_system::<Tape>)
            .before(tonemapping)
    }
}

pub fn show(
    mut commands: Commands,
    time: Res<Time>,
    transition: Res<Transition>,
    camera: Single<(Entity, Option<&mut Portal>), With<Camera2d>>,
) {
    let (camera, old) = camera.into_inner();
    // It also runs for a moment at the start, so that the shader is ready when it is needed.
    if transition.amount() > 0.0 || time.elapsed_secs() <= 1.0 {
        let portal = Portal::new(&transition);
        if let Some(mut old) = old {
            old.set_if_neq(portal);
        } else {
            commands.entity(camera).insert(portal);
        }
    } else if old.is_some() {
        commands.entity(camera).remove::<Portal>();
    }
}
