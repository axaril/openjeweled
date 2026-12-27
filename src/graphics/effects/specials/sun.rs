//! The sun that swallows the gems around a supernova gem as it goes off, drawn by `sun.wesl`.

use crate::{
    graphics::material::premultiplied_material,
    sim::{STRIKE_CHARGE, STRIKE_STEP},
};
use bevy::{
    asset::embedded_asset, prelude::*, render::render_resource::AsBindGroup,
    sprite_render::Material2dPlugin,
};

/// From the middle to the side of the square it is drawn on, in cells. The shader stays
/// inside it.
const HALF_SIZE: f32 = 3.6;

/// When it bursts, in seconds: as the gems right beside the supernova gem break.
const BURSTS: f32 = STRIKE_CHARGE + STRIKE_STEP;

/// How long all of it lasts, in seconds.
pub const LIFE: f32 = BURSTS + 0.45;

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "sun.wesl");
    app.add_plugins(Material2dPlugin::<SunMaterial>::default());
}

/// All of them share one. What differs between them is in the tag, see [`pack`](super::burst::pack).
#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct SunMaterial {
    /// In seconds: [`LIFE`] and [`BURSTS`]. WebGL wants a multiple of 16 bytes.
    #[uniform(0)]
    timing: Vec4,
}

impl SunMaterial {
    pub fn new() -> Self {
        Self {
            timing: Vec4::new(LIFE, BURSTS, 0.0, 0.0),
        }
    }
}

premultiplied_material!(SunMaterial, vertex + fragment "graphics/effects/specials/sun.wesl");

/// What it is drawn on. 1 unit is a cell; see [`SCALE`](super::burst::SCALE).
pub fn quad() -> Mesh {
    Rectangle::new(2.0 * HALF_SIZE, 2.0 * HALF_SIZE).into()
}
