//! The lightning of a hypercube, drawn by `chain.wesl`: one bolt for each leap from there, or from a
//! gem that it has struck, to the next. `leaps.rs` of the simulation plans when and where it strikes.

use crate::{graphics::material::premultiplied_material, window::layout::CELL};
use bevy::{
    asset::embedded_asset, prelude::*, render::render_resource::AsBindGroup,
    sprite_render::Material2dPlugin,
};

/// How much deeper the lightning is in colour than the gem: 1 is the same.
const DEEPEN: f32 = 1.6;
/// How long a bolt takes to fade, in seconds.
const FADE: f32 = 0.83;

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "chain.wesl");
    app.add_plugins(Material2dPlugin::<ChainMaterial>::default());
}

/// The bolts to gems of one colour share one. What differs between them is in the tag, see [`seed`],
/// and in the length, which is the scale.
#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct ChainMaterial {
    /// The colour of the lightning, linear, see [`DEEPEN`], and how bright it is.
    #[uniform(0)]
    tint: Vec4,
    /// In seconds: how long the gem charges, how long it flashes as it breaks, and [`FADE`]. The rest
    /// is unused.
    #[uniform(1)]
    timing: Vec4,
}

impl ChainMaterial {
    /// `charge` and `flash` are in seconds. It is drawn for as long as both together.
    pub fn new(color: Color, brightness: f32, charge: f32, flash: f32) -> Self {
        Self {
            tint: color.to_linear().to_vec3().powf(DEEPEN).extend(brightness),
            timing: Vec4::new(charge, flash, FADE, 0.0),
        }
    }
}

premultiplied_material!(ChainMaterial, vertex + fragment "graphics/effects/specials/chain.wesl");

/// What a bolt is drawn on. The shader makes it as long as needed.
pub fn quad() -> Mesh {
    Rectangle::new(1.0, 1.0).into()
}

/// What the shader needs to know of one bolt: `n`, which makes bolts differ, and whether it only
/// touches the gem, which then does not charge. `chain.wesl` unpacks it.
pub fn seed(n: u32, is_idle: bool) -> u16 {
    (n % 1024) as u16 | u16::from(is_idle) << 15
}

/// The place of a bolt from `from`, already in the world, along `way`.
pub fn place(from: Transform, way: Vec2) -> Transform {
    from.with_rotation(Quat::from_rotation_z(way.to_angle()))
        .with_scale(Vec3::new(way.length().max(1.0), CELL, 1.0))
}
