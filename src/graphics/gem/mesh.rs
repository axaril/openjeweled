//! Turns a solid into the mesh that `gem.wesl` draws.

use super::solid::{Facet, outline};
use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};

// The layers of a mesh, stored in the x of its UVs. The y is the number of the facet.
// Must match the constants in `gem.wesl`.
const SOLID: f32 = 0.0;
const OUTLINE: f32 = 1.0;
const SHADOW: f32 = 2.0;
/// The star on a shard. Its strength is the glow given to [`super::pack`].
const SPARKLE: f32 = 3.0;

/// How far each layer behind the gem sticks out, back to front: a soft shadow, then the
/// outline.
pub const BACKING: [(f32, f32); 4] = [
    (SHADOW, 0.075),
    (SHADOW, 0.045),
    (SHADOW, 0.015),
    (OUTLINE, 0.028),
];
/// The same for a shard, which only has an outline.
pub const SHARD_BACKING: [(f32, f32); 1] = [(OUTLINE, 0.02)];

/// How to move a corner so that every facet meeting there moves out by about 1.
fn outwards(facets: &[Facet], corner: Vec3) -> Vec3 {
    let meeting = || {
        facets
            .iter()
            .filter(|f| (f.normal.dot(corner) - f.distance).abs() < 1e-3)
            .map(|f| f.normal)
    };
    let direction = meeting().sum::<Vec3>().normalize();
    let least = meeting().map(|n| n.dot(direction)).fold(1.0, f32::min);
    // Sharp points would stick out too far.
    direction / least.max(0.65)
}

/// The `backing` layers first, then the solid, so that they are painted in that order.
/// A square for the sparkle, if any, goes on top.
pub fn mesh(facets: &[Facet], backing: &[(f32, f32)], sparkle: bool) -> Mesh {
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut uvs = Vec::new();
    let mut indices = Vec::new();
    for (layer, growth) in backing.iter().copied().chain([(SOLID, 0.0)]) {
        for (index, facet) in facets.iter().enumerate() {
            let corners = outline(facets, index);
            let first = positions.len() as u32;
            for corner in &corners {
                positions.push(*corner + outwards(facets, *corner) * growth);
                normals.push(facet.normal);
                uvs.push(Vec2::new(layer, index as f32));
            }
            for i in 2..corners.len() as u32 {
                indices.extend([first, first + i - 1, first + i]);
            }
        }
    }
    if sparkle {
        let first = positions.len() as u32;
        for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            positions.push(Vec3::new(x, y, 0.0));
            normals.push(Vec3::Z);
            uvs.push(Vec2::new(SPARKLE, 0.0));
        }
        indices.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_indices(Indices::U32(indices))
}
