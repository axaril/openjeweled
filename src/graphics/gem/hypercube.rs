//! The hypercube: a cube with a smaller one inside, drawn by `hypercube.wesl` as if it were cut
//! from glass.
//!
//! It is the shadow in 3D of a tesseract, which has 16 corners and 24 square faces: 6 of the outer
//! cube, 6 of the inner one, and 12 that join their edges. It stands on a corner and turns about
//! the vertical line through it. Each face is flat, so for the shader it is a plane with four sides.

use super::{aura::Edge, solid::silhouette};
use crate::graphics::material::premultiplied_material;
use bevy::{
    asset::embedded_asset, prelude::*, render::render_resource::AsBindGroup,
    render::render_resource::ShaderType, sprite_render::Material2dPlugin,
};

use std::f32::consts::TAU;

const CORNERS: usize = 16;
/// The bits of the number of a corner. See [`corners`].
const X: usize = 1;
const Y: usize = 2;
const Z: usize = 4;
const W: usize = 8;
/// Must match the constant in `hypercube.wesl`.
const FACES: usize = 24;
/// Each face is a plane and four sides. Must match the constant in `hypercube.wesl`.
const PARTS: usize = 5;

/// Half the length of an edge of the outer cube, and of the inner one. A corner of the outer cube is
/// about 0.95 from the middle.
const OUTER: f32 = 0.551;
const INNER: f32 = 0.339;
/// How fast it turns, in radians per second. What is in front moves to the right.
const SPIN: f32 = 0.9;

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "hypercube.wesl");
    app.add_plugins(Material2dPlugin::<HypercubeMaterial>::default());
}

#[derive(Clone, ShaderType)]
struct Cube {
    /// For each face, its normal and distance from the middle, and then for each of its sides
    /// the way inwards and the distance.
    faces: [Vec4; FACES * PARTS],
    /// See [`face_colors`].
    colors: [Vec4; FACES],
    alpha: f32,
    glow: f32,
    charge: f32,
    phase: f32,
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct HypercubeMaterial {
    #[uniform(0)]
    edge: Edge,
    #[uniform(1)]
    cube: Cube,
}

/// A hypercube at one moment.
pub struct Pose {
    /// How long it has been turning, in seconds at its normal speed.
    pub turn: f32,
    pub alpha: f32,
    /// Whether it is selected, 0 to 1.
    pub glow: f32,
    /// How far it is lit up from within, 0 to 1, as when it goes off.
    pub charge: f32,
    /// Keeps them from looking alike. In radians.
    pub phase: f32,
}

impl HypercubeMaterial {
    /// Its depth compared with the gem that it takes the place of.
    pub const DEPTH: f32 = 0.05;

    /// Nothing is drawn above `top`, a height in the world. `time` is that of the shaders, in seconds.
    pub fn new(pose: &Pose, top: f32, time: f32) -> Self {
        // Each starts at another moment.
        let corners = corners(pose.turn + 5.0 * pose.phase);
        Self {
            edge: Edge::new(&silhouette(&corners, 0.0), top),
            cube: Cube {
                faces: faces(&corners),
                colors: face_colors(0.03 * time + 0.16 * pose.phase),
                alpha: pose.alpha,
                glow: pose.glow,
                charge: pose.charge,
                phase: pose.phase,
            },
        }
    }
}

premultiplied_material!(HypercubeMaterial, vertex + fragment "graphics/gem/hypercube.wesl");

/// Where the corners are after turning for `time`. The first three bits of the number of a corner
/// say on which side it is in each dimension, and the last whether it is on the outer cube.
fn corners(time: f32) -> [Vec3; CORNERS] {
    // The last corner of each cube is at the top, and the first at the bottom.
    let upright = Quat::from_rotation_arc(Vec3::ONE.normalize(), Vec3::Y);
    let turned = Quat::from_rotation_y(time * SPIN) * upright;
    std::array::from_fn(|corner| {
        let side = |axis: usize| if corner >> axis & 1 == 1 { 1.0 } else { -1.0 };
        let size = if corner & W == 0 { INNER } else { OUTER };
        turned * Vec3::from_array(std::array::from_fn(side)) * size
    })
}

/// The corners of each face, in order around it. First the outer cube, then the inner one, both with
/// opposite faces next to each other, and then the faces that join them. The shader goes by this
/// order to colour them.
fn face_corners() -> impl Iterator<Item = [usize; 4]> {
    // The two dimensions that a face extends in, and the corner where it starts.
    let face = |a: usize, b: usize, start: usize| [start, start | a, start | a | b, start | b];
    let axes = [(X, Y, Z), (Y, Z, X), (Z, X, Y)];
    let cube = move |size: usize| {
        axes.into_iter()
            .flat_map(move |(a, b, c)| [face(a, b, size), face(a, b, size | c)])
    };
    let joins = axes
        .into_iter()
        .flat_map(move |(a, b, c)| [0, b, c, b | c].map(|start| face(a, W, start)));
    cube(W).chain(cube(0)).chain(joins)
}

/// Where in the rainbow each six faces start, in 24ths: the outer cube, the inner one, and the faces
/// between them. Their remainders by 4 differ, so no two faces are alike. The inner cube is near the
/// outer one, as colours far apart turn grey when seen through each other.
const STARTS: [f32; FACES / 6] = [0.0, 3.0, 13.0, 10.0];

/// Each face has a colour of its own, and neighbours differ: the most alike of a cube are on
/// opposite sides. All move through the rainbow with `drift`. The order is that of [`face_corners`].
fn face_colors(drift: f32) -> [Vec4; FACES] {
    std::array::from_fn(|face| {
        let place = (face % 6) as f32 / 6.0 + STARTS[face / 6] / 24.0;
        // Never quite black, or nothing would shine through it.
        (0.035 + 0.965 * rainbow(place + drift)).extend(1.0)
    })
}

/// The colours of the rainbow, from red over green and blue to red again as `turn` goes from 0
/// to 1. Linear.
fn rainbow(turn: f32) -> Vec3 {
    let wave = Vec3::new(0.0, 0.333, 0.667).map(|start| 0.5 + 0.5 * (TAU * (turn - start)).cos());
    wave * wave
}

fn faces(corners: &[Vec3; CORNERS]) -> [Vec4; FACES * PARTS] {
    let mut parts = [Vec4::ZERO; FACES * PARTS];
    for (slots, face) in parts
        .as_chunks_mut::<PARTS>()
        .0
        .iter_mut()
        .zip(face_corners())
    {
        let face = face.map(|corner| corners[corner]);
        let normal = (face[2] - face[0]).cross(face[3] - face[1]).normalize();
        slots[0] = normal.extend(normal.dot(face[0]));
        for i in 0..4 {
            let (from, to) = (face[i], face[(i + 1) % 4]);
            let inwards = normal.cross(to - from).normalize();
            slots[i + 1] = inwards.extend(inwards.dot(from));
        }
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn moments() -> impl Iterator<Item = f32> {
        (0..4000).map(|i| i as f32 * 0.05)
    }

    #[test]
    fn a_tesseract_has_24_faces_and_each_corner_is_on_6() {
        let faces: Vec<_> = face_corners().collect();
        assert_eq!(faces.len(), FACES);
        let different: HashSet<_> = faces
            .iter()
            .map(|face| face.iter().fold(0u16, |all, corner| all | 1 << corner))
            .collect();
        assert_eq!(different.len(), FACES);
        for corner in 0..CORNERS {
            assert_eq!(faces.iter().filter(|f| f.contains(&corner)).count(), 6);
        }
    }

    #[test]
    fn its_faces_are_flat_and_their_sides_face_inwards() {
        for time in moments() {
            let corners = corners(time);
            let parts = faces(&corners);
            for (parts, face) in parts.as_chunks::<PARTS>().0.iter().zip(face_corners()) {
                for corner in face.map(|corner| corners[corner]) {
                    let height = parts[0].truncate().dot(corner) - parts[0].w;
                    assert!(height.abs() < 2e-3, "{height} at {time}");
                    for side in &parts[1..] {
                        assert!(side.truncate().dot(corner) - side.w > -1e-3);
                    }
                }
            }
        }
    }

    #[test]
    fn it_turns_to_the_right_about_a_vertical_line_through_opposite_corners() {
        for time in moments() {
            let corners = corners(time);
            for (bottom, top) in [(0, X | Y | Z), (W, W | X | Y | Z)] {
                assert!(corners[top].xz().length() < 1e-4, "at {time}");
                assert!(corners[top].y > 0.5);
                assert!(corners[top].distance(-corners[bottom]) < 1e-4);
            }
        }
        let (before, after) = (corners(0.0), corners(0.1));
        for (before, after) in before.into_iter().zip(after) {
            assert!((before.y - after.y).abs() < 1e-4);
            if before.z > 0.1 {
                assert!(after.x > before.x);
            }
        }
    }

    #[test]
    fn it_stays_about_as_large_as_a_gem() {
        for time in moments() {
            let outline = silhouette(&corners(time), 0.0);
            assert!((3..=super::super::aura::MAX_CORNERS).contains(&outline.len()));
            let size = outline.iter().map(|p| p.length()).fold(0.0, f32::max);
            assert!((0.9..1.05).contains(&size), "{size} at {time}");
        }
    }
}
