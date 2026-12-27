//! Bends the finished picture around explosions. `warp.wesl` does the bending.

use crate::{
    graphics::{effects::motion::Fading, material::shader_path},
    settings::Settings,
    window::layout::{CELL, MainCamera},
};
use bevy::{
    asset::embedded_asset,
    core_pipeline::{
        Core2d, Core2dSystems,
        fullscreen_material::{FullscreenMaterial, FullscreenMaterialPlugin},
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

/// The most explosions that bend the picture at a time. Must match the constant in
/// `warp.wesl`.
const MAX_WAVES: usize = 24;

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "warp.wesl");
    app.add_plugins(FullscreenMaterialPlugin::<Warp>::default());
}

/// Goes on the camera, but only while there is something to bend, as it redraws the whole
/// picture.
#[derive(Component, ExtractComponent, Clone, Copy, ShaderType, Default, PartialEq, Debug)]
#[extract_app(RenderApp)]
pub struct Warp {
    /// The middle in the picture (from 0 to 1, y down), the progress from 0 to 1, and the size.
    waves: [Vec4; MAX_WAVES],
    /// Size of the picture in cells.
    size: Vec2,
    count: u32,
    /// WebGL wants a multiple of 16 bytes.
    padding: u32,
}

impl Warp {
    /// `view` is the part of the world that is seen. The explosions are given as a place in
    /// the world, a progress and a size, which is 1 for a flame gem. Any beyond [`MAX_WAVES`] are left out.
    pub fn new(view: Rect, explosions: impl Iterator<Item = (Vec2, f32, f32)>) -> Self {
        let mut warp = Self {
            size: view.size() / CELL,
            ..default()
        };
        for (slot, (middle, progress, size)) in warp.waves.iter_mut().zip(explosions) {
            let p = (middle - view.min) / view.size();
            *slot = Vec4::new(p.x, 1.0 - p.y, progress, size);
            warp.count += 1;
        }
        warp
    }

    pub fn is_idle(&self) -> bool {
        self.count == 0
    }
}

/// An explosion, which bends the picture.
#[derive(Component)]
pub struct Exploding {
    /// 1 for that of a flame gem.
    pub size: f32,
}

/// Bend the picture around the explosions.
pub fn bend(
    mut commands: Commands,
    time: Res<Time>,
    settings: Res<Settings>,
    explosions: Query<(&Transform, &Fading, &Exploding)>,
    camera: Single<(Entity, &Transform, &Projection, Option<&mut Warp>), With<MainCamera>>,
) {
    let (camera, place, projection, old) = camera.into_inner();
    let Projection::Orthographic(projection) = projection else {
        return;
    };
    let shown = explosions.iter().filter(|_| settings.distortion);
    let middle = place.translation.xy();
    let view = Rect {
        min: projection.area.min + middle,
        max: projection.area.max + middle,
    };
    let warp = Warp::new(
        view,
        shown.map(|(place, fading, exploding)| {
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

impl FullscreenMaterial for Warp {
    fn fragment_shader() -> ShaderRef {
        shader_path!("graphics/effects/screen/warp.wesl").into()
    }

    fn schedule() -> impl ScheduleLabel + Clone {
        Core2d
    }

    fn schedule_configs(system: ScheduleConfigs<BoxedSystem>) -> ScheduleConfigs<BoxedSystem> {
        system
            .in_set(Core2dSystems::PostProcess)
            .before(tonemapping)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waves_are_placed_in_the_picture() {
        let view = Rect::new(-CELL, -CELL, CELL * 3.0, CELL);
        let warp = Warp::new(view, [(Vec2::new(0.0, CELL / 2.0), 0.3, 0.6)].into_iter());
        assert_eq!(warp.size, Vec2::new(4.0, 2.0));
        assert_eq!(warp.waves[0], Vec4::new(0.25, 0.25, 0.3, 0.6));
        assert!(!warp.is_idle() && Warp::new(view, std::iter::empty()).is_idle());
        // Too many must do no harm.
        let many = Warp::new(
            view,
            std::iter::repeat_n((Vec2::ZERO, 0.5, 1.0), MAX_WAVES + 1),
        );
        assert_eq!(many.count as usize, MAX_WAVES);
    }
}
