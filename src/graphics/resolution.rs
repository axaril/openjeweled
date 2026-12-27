//! Draws the picture smaller than the window if the player wants that, and leaves it to Bevy to enlarge it, as
//! it always copies the picture to the window at the end.

use crate::settings::Settings;
use bevy::{
    core_pipeline::blit::{BlitPipeline, init_blit_pipeline},
    prelude::*,
    render::{
        Render, RenderApp, RenderStartup, RenderSystems,
        camera::ExtractedCamera,
        render_resource::{
            BindGroupLayoutDescriptor, BindGroupLayoutEntries, FilterMode, SamplerBindingType,
            SamplerDescriptor, ShaderStages, TextureSampleType,
            binding_types::{sampler, texture_2d},
        },
        renderer::RenderDevice,
        view::ExtractedView,
    },
};

pub fn plugin(app: &mut App) {
    if let Some(render_app) = app.get_sub_app_mut(RenderApp) {
        render_app
            .add_systems(RenderStartup, soften.after(init_blit_pipeline))
            // Before anything goes by the size.
            .add_systems(Render, shrink.in_set(RenderSystems::CreateViews));
    }
}

/// Bevy would take the nearest pixel when it enlarges the picture, which makes it blocky.
fn soften(mut blit: ResMut<BlitPipeline>, device: Res<RenderDevice>) {
    blit.layout = BindGroupLayoutDescriptor::new(
        "soft_blit_bind_group_layout",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::FRAGMENT,
            (
                texture_2d(TextureSampleType::Float { filterable: true }),
                sampler(SamplerBindingType::Filtering),
            ),
        ),
    );
    blit.sampler = device.create_sampler(&SamplerDescriptor {
        mag_filter: FilterMode::Linear,
        min_filter: FilterMode::Linear,
        ..default()
    });
}

/// The cameras come with the size of the window each frame.
fn shrink(settings: Res<Settings>, mut cameras: Query<(&mut ExtractedCamera, &mut ExtractedView)>) {
    let part = settings.resolution.part();
    if part == 1.0 {
        return;
    }
    for (mut camera, mut view) in &mut cameras {
        let Some(window) = camera.physical_target_size else {
            continue;
        };
        let size = shrunk(window, part);
        camera.physical_target_size = Some(size);
        camera.physical_viewport_size = Some(size);
        view.viewport = UVec4::new(0, 0, size.x, size.y);
    }
}

fn shrunk(window: UVec2, part: f32) -> UVec2 {
    (window.as_vec2() * part).round().as_uvec2().max(UVec2::ONE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_is_always_something_to_draw() {
        assert_eq!(shrunk(UVec2::new(1920, 1080), 0.75), UVec2::new(1440, 810));
        assert_eq!(shrunk(UVec2::new(1, 3), 0.5).min_element(), 1);
    }
}
