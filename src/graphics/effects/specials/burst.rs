//! What the effects that a shader plays once have in common: `blast`, `ignite`, `charge`,
//! `unfold` and `strike`.
//! `burst.wesl` is the shader side.

use crate::window::layout::CELL;
use bevy::{mesh::MeshTag, prelude::*, shader::load_shader_library};

pub fn plugin(app: &mut App) {
    load_shader_library!(app, "burst.wesl");
}

/// Makes 1 unit a cell.
pub const SCALE: Vec3 = Vec3::new(CELL, CELL, 1.0);

/// `progress` runs from 0 to 1. Each `seed` gives a different picture.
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
