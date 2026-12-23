//! A lightning gem going off, drawn by `strike.wesl`.

use crate::{
    layout::{BOARD, BOARD_SIZE, CELL, at},
    material::blend_premultiplied,
    sim::{SIZE, STRIKE_DELAY, STRIKE_SPREAD, TICK_HZ},
};
use bevy::{
    asset::embedded_asset,
    mesh::MeshVertexBufferLayoutRef,
    prelude::*,
    render::render_resource::{
        AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError,
    },
    shader::ShaderRef,
    sprite_render::{AlphaMode2d, Material2d, Material2dKey, Material2dPipeline, Material2dPlugin},
};

/// From the middle to the side of the strip it is drawn on, in cells. The shader stays inside
/// it.
const HALF_WIDTH: f32 = 1.2;

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "strike.wesl");
    app.add_plugins(Material2dPlugin::<StrikeMaterial>::default());
}

/// Those that go equally far share one. What else differs between them is in the tag, see [`pack`](super::burst::pack).
#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct StrikeMaterial {
    /// The lower left and the upper right corner of the board, in the world but in
    /// cells. The lightning ends there.
    #[uniform(0)]
    board: Vec4,
    /// How many cells the lightning goes, and the progress at which it destroys the first gem
    /// and the last. Then how long the flash at each lasts, as a part of the whole.
    #[uniform(1)]
    timing: Vec4,
}

impl StrikeMaterial {
    /// `reach` is how many cells the lightning goes. `life` is how long it is drawn and `flash`
    /// how long it flashes at each gem, both in seconds.
    pub fn new(reach: usize, life: f32, flash: f32) -> Self {
        let progress = |ticks| ticks as f32 / TICK_HZ as f32 / life;
        let corner = |x, y| at(BOARD.x + x, BOARD.y + y, 0.0).translation.xy() / CELL;
        let (low, high) = (corner(0.0, BOARD_SIZE), corner(BOARD_SIZE, 0.0));
        Self {
            board: Vec4::new(low.x, low.y, high.x, high.y),
            timing: Vec4::new(
                reach as f32,
                progress(STRIKE_DELAY),
                progress(STRIKE_DELAY + STRIKE_SPREAD),
                flash / life,
            ),
        }
    }
}

impl Material2d for StrikeMaterial {
    fn vertex_shader() -> ShaderRef {
        "embedded://openjeweled/effects/strike.wesl".into()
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
        blend_premultiplied(descriptor);
        Ok(())
    }
}

/// What it is drawn on, once for the row and once, turned, for the column. Long enough to
/// cross the board from any cell. 1 unit is a cell; see [`SCALE`](super::burst::SCALE).
pub fn quad() -> Mesh {
    Rectangle::new(2.0 * SIZE as f32, 2.0 * HALF_WIDTH).into()
}
