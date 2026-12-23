//! A hypercube going off, drawn by `prism.wesl`: a beam of light from it to each gem that it
//! destroys.

use crate::{layout::CELL, material::premultiplied_material};
use bevy::{
    asset::embedded_asset, prelude::*, render::render_resource::AsBindGroup,
    sprite_render::Material2dPlugin,
};

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "prism.wesl");
    app.add_plugins(Material2dPlugin::<PrismMaterial>::default());
}

/// The beams to gems of one colour share one. What differs between them is in the tag, see [`seed`],
/// and in the length, which is the scale.
#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct PrismMaterial {
    /// The colour of the gems, linear, and how bright the beams are.
    #[uniform(0)]
    tint: Vec4,
    /// How long the flash at the gem lasts, as a part of the whole. The rest is unused.
    #[uniform(1)]
    timing: Vec4,
}

impl PrismMaterial {
    /// `flash` is a part of the time that the beam is drawn.
    pub fn new(color: Color, brightness: f32, flash: f32) -> Self {
        Self {
            tint: color.to_linear().to_vec3().extend(brightness),
            timing: Vec4::new(flash, 0.0, 0.0, 0.0),
        }
    }
}

premultiplied_material!(PrismMaterial, vertex + fragment "effects/prism.wesl");

/// What a beam is drawn on. The shader makes it as long as needed.
pub fn quad() -> Mesh {
    Rectangle::new(1.0, 1.0).into()
}

/// What the shader needs to know of one beam: `hit` is the progress at which the gem is destroyed,
/// and `n` makes beams differ.
pub fn seed(hit: f32, n: u32) -> u16 {
    (hit.clamp(0.0, 1.0) * 255.0).round() as u16 | ((n % 256) as u16) << 8
}

/// The place of a beam from `from`, already in the world, along `way`.
pub fn place(from: Transform, way: Vec2) -> Transform {
    from.with_rotation(Quat::from_rotation_z(way.to_angle()))
        .with_scale(Vec3::new(way.length().max(1.0), CELL, 1.0))
}
