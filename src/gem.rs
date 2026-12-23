//! The gems themselves: solids described by their facets, and the material that draws
//! them. `gem.wesl` does the turning, refraction and lighting.
//!
//! Space: 1 unit is half a cell, x right, y up, z towards the player.

use crate::{layout::CELL, sim::COLORS};
use bevy::{
    asset::{RenderAssetUsages, embedded_asset, embedded_path},
    mesh::{Indices, MeshTag, MeshVertexBufferLayoutRef, PrimitiveTopology},
    prelude::*,
    render::render_resource::{
        AsBindGroup, Face, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
    },
    shader::ShaderRef,
    sprite_render::{AlphaMode2d, Material2d, Material2dKey, Material2dPipeline, Material2dPlugin},
};
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI, TAU};

/// Must match the constant in `gem.wesl`.
const MAX_FACETS: usize = 32;
/// The most flame gems that give light at a time. Must match the constant in `gem.wesl`.
pub const MAX_FIRES: usize = 16;
/// Must match the constant in `gem.wesl`.
const EYE: f32 = 5.0;

/// How far each layer behind the gem sticks out, back to front: a soft shadow, then the
/// outline. The number is the layer as `gem.wesl` knows it.
const BACKING: [(f32, f32); 4] = [(2.0, 0.075), (2.0, 0.045), (2.0, 0.015), (1.0, 0.028)];
/// The same for a shard, which only has an outline.
const SHARD_BACKING: [(f32, f32); 1] = [(1.0, 0.02)];

/// The layer of the sparkle on a shard. Its strength is the glow given to [`pack`].
const SPARKLE_LAYER: f32 = 3.0;

/// Where the pieces of a broken gem are centred, roughly. Each point of the gem goes to the
/// nearest of these. Uneven, so that the pieces differ. The flat cuts are thin in z.
const SHARD_SEEDS: [Vec3; 7] = [
    Vec3::new(0.06, -0.04, 0.05),
    Vec3::new(0.46, 0.14, -0.10),
    Vec3::new(0.16, 0.50, 0.12),
    Vec3::new(-0.36, 0.34, -0.08),
    Vec3::new(-0.44, -0.16, 0.10),
    Vec3::new(-0.12, -0.52, -0.12),
    Vec3::new(0.38, -0.40, 0.08),
];

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "gem.wesl");
    app.add_plugins(Material2dPlugin::<GemMaterial>::default());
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
    /// See [`fire`].
    fires: [Vec4; MAX_FIRES],
    rim_start: f32,
    rim_width: f32,
    refraction: f32,
    bend: f32,
    base: f32,
    facet_count: u32,
    top: f32,
    fire_count: u32,
    /// WebGL wants a multiple of 16 bytes.
    padding_0: u32,
    padding_1: u32,
    padding_2: u32,
    padding_3: u32,
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct GemMaterial {
    #[uniform(0)]
    uniform: GemUniform,
}

impl GemMaterial {
    /// Set the flame gems that shine on gems of this colour. Any beyond [`MAX_FIRES`] give
    /// no light.
    pub fn set_fires(&mut self, fires: &[Vec4]) {
        self.uniform.fire_count = fires.len().min(MAX_FIRES) as u32;
        for (slot, fire) in self.uniform.fires.iter_mut().zip(fires) {
            *slot = *fire;
        }
    }
}

/// A flame gem as the shader wants it. `brightness` is 0 to 1.
pub fn fire(gem: u32, middle: Vec2, brightness: f32) -> Vec4 {
    // The same phase as `flame.wesl` gets from the tag.
    let phase = (gem as f32 * 7.31) % TAU;
    (middle / (CELL / 2.0)).extend(brightness).extend(phase)
}

impl Material2d for GemMaterial {
    fn vertex_shader() -> ShaderRef {
        ShaderRef::Path(
            bevy::asset::AssetPath::from_path_buf(embedded_path!("gem.wesl"))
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
        // A convex solid needs no depth test if its far side is left out.
        descriptor.primitive.cull_mode = Some(Face::Back);
        Ok(())
    }
}

/// Light on the facets that face a certain way.
#[derive(Clone, Copy)]
struct Lamp {
    /// Angles in radians: to the right, and up.
    right: f32,
    up: f32,
    /// How far around that direction it reaches.
    spread: f32,
    /// Negative casts a shadow.
    power: f32,
}

const fn lamp(right: f32, up: f32, spread: f32, power: f32) -> Lamp {
    Lamp {
        right,
        up,
        spread,
        power,
    }
}

impl Lamp {
    /// The direction, longer for a smaller spread, and the power.
    fn packed(self) -> Vec4 {
        let (sin, cos) = self.right.sin_cos();
        let direction = Vec3::new(sin * self.up.cos(), self.up.sin(), cos * self.up.cos());
        (direction / self.spread).extend(self.power)
    }
}

/// How a gem is lit and coloured.
struct Look {
    /// The gem at brightness 0, 1 and 2, and where it is seen edge-on.
    colors: [&'static str; 4],
    /// The rim starts where the cosine to the viewer is below the first number, and is
    /// full once it is lower by the second.
    rim: (f32, f32),
    /// Ratio of refractive indices, air to gem. 1 does not bend light.
    refraction: f32,
    /// How far the facets bulge, which gives them gradients.
    bend: f32,
    /// Brightness without any lamp.
    base: f32,
    /// Lamps on the far facets, seen through the gem, and on the near ones.
    behind: [Lamp; 3],
    front: [Lamp; 4],
}

/// These numbers were fitted by least squares to the original frames in
/// `assets/gems/128px`, so they are not meaningful one by one.
#[rustfmt::skip]
const LOOKS: [Look; COLORS] = [
    // Red.
    Look {
        colors: ["#aa000a", "#fe1e3b", "#fd9dff", "#ff0135"],
        rim: (0.469, 0.245),
        refraction: 0.65,
        bend: 0.299,
        base: -0.853,
        behind: [
            lamp(2.953, -0.162, 0.609, 1.018),
            lamp(2.663, 0.038, 0.041, -0.235),
            lamp(-2.101, 0.406, 0.128, 0.68),
        ],
        front: [
            lamp(0.103, 0.292, 0.027, 1.932),
            lamp(0.79, 0.254, 0.02, 2.0),
            lamp(-0.478, 0.745, 0.029, 2.0),
            lamp(-0.226, -0.13, 0.029, 1.263),
        ],
    },
    // White.
    Look {
        colors: ["#898989", "#fbfbfb", "#ffffff", "#4d4d4d"],
        rim: (0.269, 0.6),
        refraction: 0.85,
        bend: 0.4,
        base: -1.0,
        behind: [
            lamp(3.46, 0.303, 0.053, 1.103),
            lamp(2.964, -0.18, 0.04, 0.568),
            lamp(1.932, -0.722, 0.237, 1.892),
        ],
        front: [
            lamp(-0.418, 0.401, 0.254, 1.966),
            lamp(4.011, 0.713, 0.326, -2.0),
            lamp(2.134, -0.777, 0.908, 1.922),
            lamp(1.052, 0.514, 0.04, 0.345),
        ],
    },
    // Green.
    Look {
        colors: ["#005900", "#12eb2d", "#76ffb1", "#00ff35"],
        rim: (0.519, 0.421),
        refraction: 0.65,
        bend: 0.268,
        base: 0.09,
        behind: [
            lamp(3.205, -0.547, 0.043, 1.177),
            lamp(2.881, 0.161, 0.041, 0.056),
            lamp(-2.514, -0.414, 0.068, 0.356),
        ],
        front: [
            lamp(0.111, 0.259, 0.02, 1.994),
            lamp(0.869, 0.264, 0.02, 1.65),
            lamp(1.168, -0.465, 0.02, -1.987),
            lamp(-0.212, -0.153, 0.023, 0.812),
        ],
    },
    // Yellow.
    Look {
        colors: ["#af0000", "#fff014", "#fdff5f", "#ffea02"],
        rim: (0.517, 0.432),
        refraction: 0.65,
        bend: 0.4,
        base: 0.13,
        behind: [
            lamp(3.361, -0.322, 0.041, 0.709),
            lamp(2.779, -0.733, 0.126, 0.637),
            lamp(-2.428, -0.226, 0.044, 0.737),
        ],
        front: [
            lamp(0.147, 0.295, 0.043, 2.0),
            lamp(0.851, 0.349, 0.03, 2.0),
            lamp(-0.475, 0.812, 0.034, 2.0),
            lamp(-0.263, -0.193, 0.029, 1.105),
        ],
    },
    // Purple.
    Look {
        colors: ["#980098", "#ff18ff", "#fef2fe", "#fa03fa"],
        rim: (0.484, 0.247),
        refraction: 0.8,
        bend: 0.23,
        base: -0.471,
        behind: [
            lamp(2.882, -0.528, 0.358, 0.616),
            lamp(1.847, 1.096, 0.32, 1.095),
            lamp(-1.076, 0.156, 0.474, 1.992),
        ],
        front: [
            lamp(-0.334, 0.654, 0.02, 1.979),
            lamp(0.767, 0.344, 0.02, 1.563),
            lamp(0.137, 0.347, 0.024, 2.0),
            lamp(-0.176, -0.039, 0.026, 1.127),
        ],
    },
    // Orange.
    Look {
        colors: ["#8d0000", "#ff6614", "#feff85", "#ff8b02"],
        rim: (0.369, 0.174),
        refraction: 0.65,
        bend: 0.319,
        base: 0.123,
        behind: [
            lamp(2.836, -0.283, 0.087, 2.0),
            lamp(2.777, -0.24, 0.066, -1.85),
            lamp(-2.254, -0.366, 0.109, 0.488),
        ],
        front: [
            lamp(0.111, 0.345, 0.028, 2.0),
            lamp(0.831, 0.348, 0.02, 2.0),
            lamp(-0.459, 0.768, 0.028, 2.0),
            lamp(-0.217, -0.222, 0.026, 1.189),
        ],
    },
    // Blue.
    Look {
        colors: ["#01007d", "#0a7fff", "#33f2fe", "#0090ff"],
        rim: (0.547, 0.6),
        refraction: 0.65,
        bend: 0.4,
        base: 0.383,
        behind: [
            lamp(2.964, -1.002, 0.075, 2.0),
            lamp(0.194, 1.299, 0.248, -1.99),
            lamp(-2.123, -0.319, 0.041, -2.0),
        ],
        front: [
            lamp(-0.225, -0.163, 0.02, 1.934),
            lamp(1.118, 0.604, 0.021, 1.615),
            lamp(-0.553, 0.48, 0.124, 2.0),
            lamp(-0.815, -0.572, 0.03, -0.478),
        ],
    },
];

/// Shards are lit by wide lamps, as they are seen from all sides and are too small and quick
/// for the finer ones of a gem. Only the colours are those of the gem.
fn shard_look(gem: &Look) -> Look {
    Look {
        colors: gem.colors,
        rim: (0.3, 0.4),
        refraction: 0.75,
        bend: 0.5,
        base: 0.05,
        behind: [
            lamp(2.6, -0.4, 0.25, 0.55),
            lamp(-2.2, 0.5, 0.2, 0.5),
            lamp(3.3, 0.7, 0.15, 0.45),
        ],
        front: [
            lamp(-0.4, 0.6, 0.06, 1.1),
            lamp(0.8, 0.3, 0.05, 0.9),
            lamp(0.2, -0.7, 0.2, 0.3),
            lamp(1.2, -0.6, 0.3, -0.5),
        ],
    }
}

/// The smallest turn after which each cut looks the same again.
pub const NEUTRAL_TURNS: [f32; COLORS] = [PI, PI, TAU / 6.0, PI, PI, PI, TAU / 8.0];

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
            .map(|(facets, offset)| Shard {
                mesh: meshes.add(mesh(&facets, &SHARD_BACKING, true)),
                // Shards may fly out over the top of the board.
                material: materials.add(material(&facets, &look, 1e6)),
                offset,
            })
            .collect()
    })
}

fn material(facets: &[Facet], look: &Look, top: f32) -> GemMaterial {
    let [dark, mid, pale, rim] = look.colors.map(|hex| Srgba::hex(hex).unwrap().into());
    let mut uniform = GemUniform {
        facets: [Vec4::ZERO; MAX_FACETS],
        dark,
        mid,
        pale,
        rim,
        behind: look.behind.map(Lamp::packed),
        front: look.front.map(Lamp::packed),
        rim_start: look.rim.0,
        rim_width: look.rim.1,
        refraction: look.refraction,
        bend: look.bend,
        base: look.base,
        facet_count: facets.len() as u32,
        top,
        fires: [Vec4::ZERO; MAX_FIRES],
        fire_count: 0,
        padding_0: 0,
        padding_1: 0,
        padding_2: 0,
        padding_3: 0,
    };
    for (slot, facet) in uniform.facets.iter_mut().zip(facets) {
        *slot = facet.normal.extend(facet.distance);
    }
    GemMaterial { uniform }
}

/// A plane. The solid is whatever lies behind all of its facets.
#[derive(Clone, Copy, Debug)]
struct Facet {
    normal: Vec3,
    distance: f32,
}

impl Facet {
    fn new(normal: Vec3, through: Vec3) -> Self {
        let normal = normal.normalize();
        Self {
            normal,
            distance: normal.dot(through),
        }
    }

    /// Stretch and then move.
    fn transformed(self, scale: Vec3, offset: Vec3) -> Self {
        Self::new(
            self.normal / scale,
            self.normal * self.distance * scale + offset,
        )
    }
}

/// Facets in rings of `sides` around an axis. The profile runs along the axis, as pairs
/// of (distance from the axis to the facet, height).
fn rings(axis: Vec3, sides: usize, phase: f32, profile: &[(f32, f32)]) -> Vec<Facet> {
    // Around z, angles run from x to y; around y, from x to z.
    let across = if axis == Vec3::Z { Vec3::Y } else { Vec3::Z };
    let mut facets = Vec::new();
    for pair in profile.windows(2) {
        let [(r0, h0), (r1, h1)] = [pair[0], pair[1]];
        for side in 0..sides {
            let angle = phase + TAU * side as f32 / sides as f32;
            let out = Vec3::X * angle.cos() + across * angle.sin();
            facets.push(Facet::new(
                out * (h1 - h0) - axis * (r1 - r0),
                out * r0 + axis * h0,
            ));
        }
    }
    facets
}

fn cap(normal: Vec3, distance: f32) -> Facet {
    Facet { normal, distance }
}

/// The cut of each colour, in the order of [`crate::sim::Gem::color`].
fn solids() -> [Vec<Facet>; COLORS] {
    let (y, z) = (Vec3::Y, Vec3::Z);
    let golden = (1.0 + 5f32.sqrt()) / 2.0;
    let signs = [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)];
    let cyclic = |v: Vec3| [v, Vec3::new(v.z, v.x, v.y), Vec3::new(v.y, v.z, v.x)];

    // Normals of the 20 triangles and corners of the 12 points of an icosahedron.
    let mut faces = Vec::new();
    let mut corners = Vec::new();
    for (a, b) in signs {
        faces.extend([Vec3::new(1.0, a, b), Vec3::new(-1.0, a, b)]);
        faces.extend(cyclic(Vec3::new(0.0, a / golden, b * golden)));
        corners.extend(cyclic(Vec3::new(a, 0.0, b * golden)));
    }

    // Emerald cut: a square with its corners taken off.
    let mut red = rings(
        z,
        4,
        0.0,
        &[(0.48, -0.46), (0.75, -0.18), (0.75, 0.18), (0.48, 0.46)],
    );
    red.extend(rings(
        z,
        4,
        FRAC_PI_4,
        &[(0.679, -0.46), (0.884, -0.18), (0.884, 0.18), (0.679, 0.46)],
    ));
    red.extend([cap(z, 0.46), cap(-z, 0.46)]);

    // A ball of pentagons and hexagons. An edge between two hexagons faces the player, as
    // in the first frame of `assets/gems/lighting_maps/normal`.
    let white = faces
        .iter()
        .map(|&n| (n, 0.697))
        .chain(corners.iter().map(|&n| (n, 0.703)))
        .map(|(n, distance)| cap(n.normalize(), distance))
        .collect();

    let mut green = rings(
        y,
        6,
        FRAC_PI_2,
        &[
            (0.26, -0.73),
            (0.52, -0.62),
            (0.69, 0.0),
            (0.52, 0.62),
            (0.26, 0.73),
        ],
    );
    green.extend([cap(y, 0.73), cap(-y, 0.73)]);

    let mut yellow = rings(
        z,
        4,
        FRAC_PI_4,
        &[
            (0.27, -0.32),
            (0.40, -0.26),
            (0.57, 0.0),
            (0.40, 0.26),
            (0.27, 0.32),
        ],
    );
    yellow.extend([cap(z, 0.32), cap(-z, 0.32)]);

    let mut purple = rings(
        z,
        3,
        FRAC_PI_2 + PI,
        &[(0.5, -0.32), (1.0, 0.0), (0.5, 0.32)],
    );
    purple.extend([cap(z, 0.32), cap(-z, 0.32)]);
    let purple = purple
        .into_iter()
        .map(|f| f.transformed(Vec3::new(0.46, 0.52, 1.0), y * -0.24))
        .collect();

    // Seen along an edge, which gives a hexagon standing on its point.
    let size = 0.72 / golden;
    let on_face = Vec3::new(1.0, 0.0, golden) * size;
    let face = Vec3::new(golden, 0.0, 1.0 / golden).normalize();
    let orange = faces
        .iter()
        .map(|n| cap(n.normalize(), face.dot(on_face)))
        .collect();

    // Brilliant cut, point down.
    let mut blue = rings(
        y,
        8,
        FRAC_PI_2 + 0.24,
        &[(0.0, -0.81), (0.72, 0.37), (0.40, 0.85)],
    );
    blue.push(cap(y, 0.85));

    [red, white, green, yellow, purple, orange, blue]
}

/// The corners of a facet, anticlockwise from outside.
fn outline(facets: &[Facet], index: usize) -> Vec<Vec3> {
    let Facet { normal, distance } = facets[index];
    // Start with a big square and cut it down.
    let u = normal.any_orthonormal_vector();
    let v = normal.cross(u);
    let mut corners: Vec<Vec3> = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
        .map(|(a, b)| normal * distance + (u * a + v * b) * 4.0)
        .to_vec();
    for (other, cut) in facets.iter().enumerate() {
        if other == index {
            continue;
        }
        let height = |p: Vec3| cut.normal.dot(p) - cut.distance;
        let mut kept: Vec<Vec3> = Vec::new();
        for (i, &from) in corners.iter().enumerate() {
            let to = corners[(i + 1) % corners.len()];
            let (a, b) = (height(from), height(to));
            if a <= 1e-5 {
                kept.push(from);
            }
            if (a < -1e-5 && b > 1e-5) || (a > 1e-5 && b < -1e-5) {
                kept.push(from.lerp(to, a / (a - b)));
            }
        }
        corners = kept;
    }
    // Several facets meeting at a point can leave it in twice.
    corners.dedup_by(|a, b| a.distance(*b) < 1e-3);
    while corners.len() > 1 && corners[0].distance(corners[corners.len() - 1]) < 1e-3 {
        corners.pop();
    }
    corners
}

/// Break a solid into pieces. Each is centred on its own middle, and comes with where that
/// was in the solid.
fn shatter(solid: &[Facet]) -> Vec<(Vec<Facet>, Vec3)> {
    let mut pieces = Vec::new();
    for seed in SHARD_SEEDS {
        let cuts = SHARD_SEEDS
            .iter()
            .filter(|&&other| other != seed)
            .map(|&other| Facet::new(other - seed, (other + seed) / 2.0));
        let all: Vec<Facet> = solid.iter().copied().chain(cuts).collect();
        // Most facets of the solid do not reach this piece.
        let (facets, outlines): (Vec<Facet>, Vec<Vec<Vec3>>) = (0..all.len())
            .map(|index| (all[index], outline(&all, index)))
            .filter(|(_, outline)| outline.len() >= 3)
            .unzip();
        let corners = outlines.concat();
        if corners.is_empty() {
            continue;
        }
        let middle = corners.iter().sum::<Vec3>() / corners.len() as f32;
        let facets = facets
            .into_iter()
            .map(|f| f.transformed(Vec3::ONE, -middle))
            .collect();
        pieces.push((facets, middle));
    }
    pieces
}

/// The corners of each cut. Index with [`crate::sim::Gem::color`].
pub fn corners() -> [Vec<Vec3>; COLORS] {
    solids().map(|facets| {
        let mut corners: Vec<Vec3> = Vec::new();
        for corner in (0..facets.len()).flat_map(|index| outline(&facets, index)) {
            // Each is found once for every facet that meets there.
            if corners.iter().all(|c| c.distance(corner) > 2e-3) {
                corners.push(corner);
            }
        }
        corners
    })
}

/// The edge of a gem as seen by the player after turning by `angle`, anticlockwise.
pub fn silhouette(corners: &[Vec3], angle: f32) -> Vec<Vec2> {
    let turn = Quat::from_rotation_y(angle);
    let mut points: Vec<Vec2> = corners
        .iter()
        .map(|&corner| {
            // As in the vertex shader.
            let p = turn * corner;
            p.xy() / (1.0 - p.z / EYE)
        })
        .collect();
    points.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    // The convex hull: the lower edge from left to right, then the upper one back.
    let mut hull: Vec<Vec2> = Vec::new();
    for backwards in [false, true] {
        let start = hull.len();
        for i in 0..points.len() {
            let p = points[if backwards { points.len() - 1 - i } else { i }];
            while let [.., a, b] = hull[start..]
                && (b - a).perp_dot(p - b) < 1e-6
            {
                hull.pop();
            }
            hull.push(p);
        }
        // The next edge begins with this corner.
        hull.pop();
    }
    hull
}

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
fn mesh(facets: &[Facet], backing: &[(f32, f32)], sparkle: bool) -> Mesh {
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut uvs = Vec::new();
    let mut indices = Vec::new();
    for (layer, growth) in backing.iter().copied().chain([(0.0, 0.0)]) {
        for (index, facet) in facets.iter().enumerate() {
            let corners = outline(facets, index);
            let first = positions.len() as u32;
            for corner in &corners {
                positions.push(*corner + outwards(facets, *corner) * growth);
                normals.push(facet.normal);
                uvs.push(Vec2::new(layer, 0.0));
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
            uvs.push(Vec2::new(SPARKLE_LAYER, 0.0));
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solids_are_closed_and_fit_their_cell() {
        for (color, facets) in solids().iter().enumerate() {
            assert!(facets.len() <= MAX_FACETS, "colour {color}");
            let mut corners: Vec<Vec3> = Vec::new();
            let mut sides = 0;
            for (index, facet) in facets.iter().enumerate() {
                let outline = outline(facets, index);
                assert!(outline.len() >= 3, "colour {color}: facet {index} is lost");
                let turn = (outline[1] - outline[0]).cross(outline[2] - outline[1]);
                assert!(turn.dot(facet.normal) > 0.0, "colour {color}: clockwise");
                sides += outline.len();
                for p in outline {
                    // Turning must not take it out of the cell either.
                    assert!(p.xz().length() < 0.95 && p.y.abs() < 0.9, "{color}: {p}");
                    if corners.iter().all(|c| c.distance(p) > 2e-3) {
                        corners.push(p);
                    }
                }
            }
            // Euler: corners - edges + facets = 2, and each edge joins two facets.
            assert_eq!(
                corners.len() + facets.len(),
                sides / 2 + 2,
                "colour {color}"
            );
        }
    }

    fn volume(facets: &[Facet]) -> f32 {
        (0..facets.len())
            .map(|index| {
                let corners = outline(facets, index);
                (2..corners.len())
                    .map(|i| corners[0].dot(corners[i - 1].cross(corners[i])) / 6.0)
                    .sum::<f32>()
            })
            .sum()
    }

    #[test]
    fn shards_make_up_the_whole_gem() {
        for (color, solid) in solids().iter().enumerate() {
            let pieces = shatter(solid);
            assert_eq!(pieces.len(), SHARD_SEEDS.len(), "colour {color}");
            let mut total = 0.0;
            for (facets, _) in &pieces {
                assert!(facets.len() <= MAX_FACETS, "colour {color}");
                // The shader needs the middle to be inside.
                assert!(facets.iter().all(|f| f.distance > 0.0), "colour {color}");
                let part = volume(facets) / volume(solid);
                assert!(part > 0.01, "colour {color}: a piece is only {part}");
                total += part;
            }
            assert!((total - 1.0).abs() < 0.01, "colour {color}: {total}");
        }
    }

    #[test]
    fn silhouettes_surround_the_gem() {
        for (color, corners) in corners().iter().enumerate() {
            for step in 0..64 {
                let angle = TAU * step as f32 / 64.0;
                let edge = silhouette(corners, angle);
                assert!(
                    (3..=crate::flame::MAX_CORNERS).contains(&edge.len()),
                    "{color}"
                );
                for &corner in corners {
                    let p = Quat::from_rotation_y(angle) * corner;
                    let p = p.xy() / (1.0 - p.z / EYE);
                    for (i, &a) in edge.iter().enumerate() {
                        let side = (edge[(i + 1) % edge.len()] - a).normalize();
                        assert!(side.perp_dot(p - a) > -0.01, "colour {color}, turn {angle}");
                    }
                }
            }
        }
    }

    #[test]
    fn neutral_turns_leave_the_solids_unchanged() {
        for (color, facets) in solids().iter().enumerate() {
            let turn = Quat::from_rotation_y(NEUTRAL_TURNS[color]);
            for facet in facets {
                let normal = turn * facet.normal;
                assert!(
                    facets.iter().any(|other| {
                        other.normal.distance(normal) < 1e-3
                            && (other.distance - facet.distance).abs() < 1e-3
                    }),
                    "colour {color}"
                );
            }
        }
    }

    #[test]
    fn packing_wraps_and_clamps() {
        assert_eq!(pack(0.0, 1.0, 0.0).value, 0x00ff_0000);
        assert_eq!(pack(TAU + PI, 0.0, 2.0).value, 0xff00_8000);
        assert_eq!(pack(-PI, 0.0, 0.0).value, 0x0000_8000);
    }
}
