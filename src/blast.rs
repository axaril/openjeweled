//! The explosion of a flame gem, drawn by `blast.wesl`.

use crate::layout::CELL;
use bevy::{
    asset::{embedded_asset, embedded_path},
    mesh::{MeshTag, MeshVertexBufferLayoutRef},
    prelude::*,
    render::render_resource::{
        AsBindGroup, BlendState, RenderPipelineDescriptor, SpecializedMeshPipelineError,
    },
    shader::ShaderRef,
    sprite_render::{AlphaMode2d, Material2d, Material2dKey, Material2dPipeline, Material2dPlugin},
};

/// From the middle to the side of the square it is drawn on, in cells. The shader stays
/// inside it.
const HALF_SIZE: f32 = 2.5;

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "blast.wesl");
    app.add_plugins(Material2dPlugin::<BlastMaterial>::default());
}

/// All explosions share one. What differs between them is in the tag, see [`pack`].
#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct BlastMaterial {}

impl Material2d for BlastMaterial {
    fn vertex_shader() -> ShaderRef {
        ShaderRef::Path(
            bevy::asset::AssetPath::from_path_buf(embedded_path!("blast.wesl"))
                .with_source("embedded"),
        )
    }

    fn fragment_shader() -> ShaderRef {
        Self::vertex_shader()
    }

    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }

    fn specialize(
        _: &Material2dPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        _: Material2dKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        // Lets one quad both cover and add light.
        if let Some(fragment) = &mut descriptor.fragment {
            for target in fragment.targets.iter_mut().flatten() {
                target.blend = Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING);
            }
        }
        Ok(())
    }
}

/// What every explosion is drawn on. 1 unit is a cell; see [`SCALE`].
pub fn quad() -> Mesh {
    Rectangle::new(2.0 * HALF_SIZE, 2.0 * HALF_SIZE).into()
}

pub const SCALE: Vec3 = Vec3::new(CELL, CELL, 1.0);

/// `progress` runs from 0 to 1. Each `seed` gives a different explosion.
pub fn pack(progress: f32, seed: u16) -> MeshTag {
    let progress = (progress.clamp(0.0, 1.0) * 65535.0).round() as u32;
    MeshTag::new(progress | u32::from(seed) << 16)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packing_keeps_progress_and_seed_apart() {
        assert_eq!(pack(0.0, 3).value, 0x0003_0000);
        assert_eq!(pack(2.0, 0xabcd).value, 0xabcd_ffff);
    }
}
