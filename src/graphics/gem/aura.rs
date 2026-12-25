//! What surrounds a special gem, following its edge: the fire of a flame gem (`flame`) or the
//! sparks of a lightning gem (`lightning`). `aura.wesl` is the shader side.

use bevy::{
    mesh::MeshTag, prelude::*, render::render_resource::ShaderType, shader::load_shader_library,
    sprite_render::Material2d,
};

/// The most corners the edge of a gem can have. Must match the constant in `aura.wesl`.
pub const MAX_CORNERS: usize = 24;

pub fn plugin(app: &mut App) {
    load_shader_library!(app, "aura.wesl");
}

/// The edge of a gem, as the shaders want it.
#[derive(Clone, ShaderType)]
pub struct Edge {
    /// Anticlockwise. Only x and y are used.
    corners: [Vec4; MAX_CORNERS],
    corner_count: u32,
    top: f32,
    /// The middle of the corners.
    middle: Vec2,
}

impl Edge {
    /// `outline` is the silhouette of a gem. Nothing is drawn above `top`, a height in the
    /// world.
    pub fn new(outline: &[Vec2], top: f32) -> Self {
        let mut corners = [Vec4::ZERO; MAX_CORNERS];
        for (slot, corner) in corners.iter_mut().zip(outline) {
            *slot = corner.extend(0.0).extend(0.0);
        }
        Self {
            corners,
            corner_count: outline.len().min(MAX_CORNERS) as u32,
            top,
            middle: outline.iter().sum::<Vec2>() / outline.len().max(1) as f32,
        }
    }
}

/// A material that draws around a gem.
pub trait Aura: Material2d {
    /// Its depth compared with the gem.
    const DEPTH: f32;

    /// `color` is that of the gem.
    fn around(edge: Edge, color: usize) -> Self;
}

/// What every aura is drawn on. The shaders fade out before its edge.
pub fn quad() -> Mesh {
    Rectangle::new(4.4, 4.4).into()
}

/// An aura to be made a child of a gem. It takes the gem's size and position.
pub fn bundle<M: Aura>(gem: u32, quad: &Handle<Mesh>, material: Handle<M>) -> impl Bundle + use<M> {
    (
        Mesh2d(quad.clone()),
        MeshMaterial2d(material),
        MeshTag::new(gem),
        Transform::from_xyz(0.0, 0.0, M::DEPTH),
    )
}
