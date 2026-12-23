//! What the materials and their shaders have in common. `common.wesl` is the shader side,
//! `bolt.wesl` draws lightning for several of them, and `gold.wesl` has the gold and jewels.

use bevy::{
    prelude::*,
    render::render_resource::{BlendState, RenderPipelineDescriptor},
    shader::load_shader_library,
};

pub fn plugin(app: &mut App) {
    load_shader_library!(app, "common.wesl");
    load_shader_library!(app, "bolt.wesl");
    load_shader_library!(app, "gold.wesl");
}

/// Blend colours that are premultiplied by their alpha, which lets one quad both cover what
/// is behind it and add light.
pub fn blend_premultiplied(descriptor: &mut RenderPipelineDescriptor) {
    if let Some(fragment) = &mut descriptor.fragment {
        for target in fragment.targets.iter_mut().flatten() {
            target.blend = Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING);
        }
    }
}
