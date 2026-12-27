//! The gems themselves: solids described by their facets, and the material that draws
//! them. `gem.wesl` does the turning, refraction and lighting.
//!
//! `cuts` lists the shapes, `looks` the colours and lamps. `solid` does the geometry, and
//! `mesh` turns it into meshes. `flame` and `lightning` are what
//! surrounds a special gem, both of them for a supernova gem, and `aura` is what those two share. `hypercube` is drawn in place of a
//! gem.
//!
//! Space: 1 unit is half a cell, x right, y up, z towards the player.

pub mod aura;
mod cuts;
pub mod flame;
pub mod hypercube;
#[cfg(test)]
mod icon;
pub mod lightning;
mod looks;
mod mesh;
mod solid;

pub use cuts::NEUTRAL_TURNS;
pub use looks::GEM_COLORS;
pub use solid::silhouette;

use crate::{graphics::material::shader_path, sim::COLORS, window::layout::CELL};
use bevy::{
    asset::embedded_asset,
    mesh::{MeshTag, MeshVertexBufferLayoutRef},
    prelude::*,
    render::render_resource::{
        AsBindGroup, Face, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
    },
    shader::ShaderRef,
    sprite_render::{AlphaMode2d, Material2d, Material2dKey, Material2dPipeline, Material2dPlugin},
};
use cuts::solids;
use looks::{LOOKS, Lamp, Look, shard_look};
use mesh::{BACKING, SHARD_BACKING, mesh};
use solid::{Facet, shatter};
use std::f32::consts::TAU;

/// The most facets a solid can have. Must match the constant in `gem.wesl`.
const MAX_FACETS: usize = 32;
/// The most gems of each special kind that give light at a time. Must match the constant in
/// `gem.wesl`.
const MAX_LIGHTS: usize = 16;

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "gem.wesl");
    app.add_plugins((
        Material2dPlugin::<GemMaterial>::default(),
        aura::plugin,
        flame::plugin,
        hypercube::plugin,
        lightning::plugin,
    ));
}

#[derive(Clone, ShaderType)]
struct GemUniform {
    /// Normal and distance from the centre.
    facets: [Vec4; MAX_FACETS],
    dark: LinearRgba,
    mid: LinearRgba,
    pale: LinearRgba,
    rim: LinearRgba,
    /// See [`Lamp::packed`].
    behind: [Vec4; 3],
    front: [Vec4; 4],
    /// The lengths of the directions in those.
    behind_lengths: Vec4,
    front_lengths: Vec4,
    /// The flame gems and the lightning gems. See [`light`].
    fires: [Vec4; MAX_LIGHTS],
    storms: [Vec4; MAX_LIGHTS],
    rim_start: f32,
    rim_width: f32,
    refraction: f32,
    bend: f32,
    base: f32,
    facet_count: u32,
    top: f32,
    fire_count: u32,
    storm_count: u32,
    /// WebGL wants a multiple of 16 bytes.
    padding_0: u32,
    padding_1: u32,
    padding_2: u32,
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct GemMaterial {
    #[uniform(0)]
    uniform: GemUniform,
}

impl GemMaterial {
    /// Set the flame gems and lightning gems that shine on gems of this colour. Any beyond
    /// [`MAX_LIGHTS`] of a kind give no light.
    pub fn set_lights(&mut self, lights: &Lights) {
        let uniform = &mut self.uniform;
        uniform.fire_count = fill(&mut uniform.fires, &lights.fires);
        uniform.storm_count = fill(&mut uniform.storms, &lights.storms);
    }
}

/// Returns how many there was room for.
fn fill(slots: &mut [Vec4], lights: &[Vec4]) -> u32 {
    for (slot, light) in slots.iter_mut().zip(lights) {
        *slot = *light;
    }
    lights.len().min(slots.len()) as u32
}

/// The special gems on the board, each made by [`light`].
#[derive(Default, PartialEq)]
pub struct Lights {
    /// Flame gems and supernova gems.
    pub fires: Vec<Vec4>,
    /// Lightning gems and supernova gems.
    pub storms: Vec<Vec4>,
}

/// A special gem as the shader wants it. `brightness` is 0 to 1.
pub fn light(gem: u32, middle: Vec2, brightness: f32) -> Vec4 {
    (middle / (CELL / 2.0))
        .extend(brightness)
        .extend(phase(gem))
}

/// Keeps special gems from moving in step, in radians. The same as `flame.wesl` gets from the tag.
pub fn phase(gem: u32) -> f32 {
    (gem as f32 * 7.31) % TAU
}

impl Material2d for GemMaterial {
    fn vertex_shader() -> ShaderRef {
        shader_path!("graphics/gem/gem.wesl").into()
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
        // A convex solid needs no depth test if its far side is left out.
        descriptor.primitive.cull_mode = Some(Face::Back);
        Ok(())
    }
}

/// What differs between gems of one colour, for the shader to unpack.
pub fn pack(angle: f32, alpha: f32, glow: f32) -> MeshTag {
    let turn = (angle.rem_euclid(TAU) / TAU * 65536.0).round() as u32 & 0xffff;
    let byte = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u32;
    MeshTag::new(turn | byte(alpha) << 16 | byte(glow) << 24)
}

/// The mesh and material for each colour. Index with [`crate::sim::Gem::color`]. Nothing
/// is drawn above `top`, a height in the world.
pub fn build(
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<GemMaterial>,
    top: f32,
) -> [(Handle<Mesh>, Handle<GemMaterial>); COLORS] {
    let solids = solids();
    std::array::from_fn(|color| {
        let facets = &solids[color];
        (
            meshes.add(mesh(facets, &BACKING, false)),
            materials.add(material(facets, &LOOKS[color], top)),
        )
    })
}

/// A piece of a broken gem.
pub struct Shard {
    pub mesh: Handle<Mesh>,
    pub material: Handle<GemMaterial>,
    /// Where its middle was in the gem.
    pub offset: Vec3,
    /// A little depth of its own, less than 0.1, so that Bevy draws all the shards that look like
    /// this one in one go.
    pub depth: f32,
}

/// The pieces each colour breaks into. Index with [`crate::sim::Gem::color`].
pub fn build_shards(
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<GemMaterial>,
) -> [Vec<Shard>; COLORS] {
    let solids = solids();
    std::array::from_fn(|color| {
        let look = shard_look(&LOOKS[color]);
        shatter(&solids[color])
            .into_iter()
            .enumerate()
            .map(|(piece, (facets, offset))| Shard {
                mesh: meshes.add(mesh(&facets, &SHARD_BACKING, true)),
                // Shards may fly out over the top of the board.
                material: materials.add(material(&facets, &look, 1e6)),
                offset,
                depth: 0.001 * (piece * COLORS + color) as f32,
            })
            .collect()
    })
}

/// The corners of each cut, for [`silhouette`]. Index with [`crate::sim::Gem::color`].
pub fn corners() -> [Vec<Vec3>; COLORS] {
    solids().map(|facets| solid::corners(&facets))
}

fn material(facets: &[Facet], look: &Look, top: f32) -> GemMaterial {
    let [dark, mid, pale, rim] = look.colors.map(|hex| Srgba::hex(hex).unwrap().into());
    let behind = look.behind.map(Lamp::packed);
    let front = look.front.map(Lamp::packed);
    let length = |lamp: Vec4| lamp.truncate().length();
    let mut uniform = GemUniform {
        facets: [Vec4::ZERO; MAX_FACETS],
        dark,
        mid,
        pale,
        rim,
        behind,
        front,
        behind_lengths: Vec3::from_array(behind.map(length)).extend(0.0),
        front_lengths: Vec4::from_array(front.map(length)),
        rim_start: look.rim.0,
        rim_width: look.rim.1,
        refraction: look.refraction,
        bend: look.bend,
        base: look.base,
        facet_count: facets.len() as u32,
        top,
        fires: [Vec4::ZERO; MAX_LIGHTS],
        storms: [Vec4::ZERO; MAX_LIGHTS],
        fire_count: 0,
        storm_count: 0,
        padding_0: 0,
        padding_1: 0,
        padding_2: 0,
    };
    for (slot, facet) in uniform.facets.iter_mut().zip(facets) {
        *slot = facet.normal.extend(facet.distance);
    }
    GemMaterial { uniform }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::PI;

    #[test]
    fn packing_wraps_and_clamps() {
        assert_eq!(pack(0.0, 1.0, 0.0).value, 0x00ff_0000);
        assert_eq!(pack(TAU + PI, 0.0, 2.0).value, 0xff00_8000);
        assert_eq!(pack(-PI, 0.0, 0.0).value, 0x0000_8000);
    }
}
