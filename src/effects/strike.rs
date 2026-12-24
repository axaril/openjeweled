//! A lightning gem going off, drawn by `strike.wesl`.

use crate::{
    layout::{BOARD, BOARD_SIZE, CELL, at},
    material::premultiplied_material,
    sim::{SIZE, STRIKE_CHARGE, STRIKE_STEP, strike_break, strike_end},
};
use bevy::{
    asset::embedded_asset, prelude::*, render::render_resource::AsBindGroup,
    sprite_render::Material2dPlugin,
};

/// From the middle to the side of the strip it is drawn on, in cells. The shader stays inside
/// it.
const HALF_WIDTH: f32 = 1.2;

/// How much deeper the lightning is in colour than the gem: 1 is the same.
const DEEPEN: f32 = 1.6;

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "strike.wesl");
    app.add_plugins(Material2dPlugin::<StrikeMaterial>::default());
}

/// Those of one colour that go equally far share one. What else differs between them is in the tag, see [`pack`](super::burst::pack).
#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct StrikeMaterial {
    /// The lower left and the upper right corner of the board, in the world but in
    /// cells. The lightning ends there.
    #[uniform(0)]
    board: Vec4,
    /// In seconds: how long all of it takes, [`STRIKE_STEP`], [`STRIKE_CHARGE`], and when the
    /// lightning gem itself breaks.
    #[uniform(1)]
    timing: Vec4,
    /// The colour of the lightning, linear. See [`DEEPEN`].
    #[uniform(2)]
    tint: Vec4,
}

impl StrikeMaterial {
    /// `reach` is how many cells the lightning goes. `color` is that of the lightning gem.
    pub fn new(color: Color, reach: usize) -> Self {
        let corner = |x, y| at(BOARD + Vec2::new(x, y), 0.0).translation.xy() / CELL;
        let (low, high) = (corner(0.0, BOARD_SIZE), corner(BOARD_SIZE, 0.0));
        Self {
            board: Vec4::new(low.x, low.y, high.x, high.y),
            timing: Vec4::new(
                strike_end(reach),
                STRIKE_STEP,
                STRIKE_CHARGE,
                strike_break(reach),
            ),
            tint: color.to_linear().to_vec3().powf(DEEPEN).extend(1.0),
        }
    }
}

premultiplied_material!(StrikeMaterial, vertex + fragment "effects/strike.wesl");

/// What it is drawn on, once for the row and once, turned, for the column. Long enough to
/// cross the board from any cell. 1 unit is a cell; see [`SCALE`](super::burst::SCALE).
pub fn quad() -> Mesh {
    Rectangle::new(2.0 * SIZE as f32, 2.0 * HALF_WIDTH).into()
}
