//! The hypercube: a tesseract that turns in four dimensions, drawn by `hypercube.wesl` as if it
//! were cut from glass.
//!
//! A tesseract has 16 corners and 24 square faces. It is turned in 4D, and its shadow in 3D is
//! what the shader traces light through. The shadow of a flat face is flat, so each is a plane
//! with four sides.

use super::{aura::Edge, solid::silhouette};
use crate::material::premultiplied_material;
use bevy::{
    asset::embedded_asset, prelude::*, render::render_resource::AsBindGroup,
    render::render_resource::ShaderType, sprite_render::Material2dPlugin,
};
use std::f32::consts::FRAC_PI_4;

const CORNERS: usize = 16;
/// Must match the constant in `hypercube.wesl`.
const FACES: usize = 24;
/// Each face is a plane and four sides. Must match the constant in `hypercube.wesl`.
const PARTS: usize = 5;

/// Distance of the eye in the fourth dimension. The nearer, the more the inner cube shrinks, but
/// the more lopsided the whole gets as it turns. It has to be farther than a corner, which is at 2.
const EYE_4D: f32 = 4.2;
/// From the size of the tesseract to that of a gem. Its corners stay within about 1.1 of the middle.
const SIZE: f32 = 0.42;

/// How fast it turns inside out, and how fast it rolls, in radians per second. No simple ratio, so
/// that it does not repeat itself.
const INSIDE_OUT: f32 = 0.62;
const ROLL: f32 = 0.3;
/// It is seen with a corner towards the player, turned to the side and leaning by this much, as
/// that is where its outline is roundest: nearly a regular hexagon. It only sways around that.
const ASIDE: f32 = FRAC_PI_4;
const LEAN: f32 = 0.615;
const SWAY_ASIDE: f32 = 0.15;
const SWAY_LEAN: f32 = 0.1;
const SWAY_RATE: f32 = 0.27;

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "hypercube.wesl");
    app.add_plugins(Material2dPlugin::<HypercubeMaterial>::default());
}

#[derive(Clone, ShaderType)]
struct Cube {
    /// For each face, its normal and distance from the middle, and then for each of its sides
    /// the way inwards and the distance. A face that is seen as a line has no normal.
    faces: [Vec4; FACES * PARTS],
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
    /// Nothing is drawn above `top`, a height in the world.
    pub fn new(pose: &Pose, top: f32) -> Self {
        // Each starts at another moment.
        let corners = corners(pose.turn + 5.0 * pose.phase);
        Self {
            edge: Edge::new(&silhouette(&corners, 0.0), top),
            cube: Cube {
                faces: faces(&corners),
                alpha: pose.alpha,
                glow: pose.glow,
                charge: pose.charge,
                phase: pose.phase,
            },
        }
    }
}

impl HypercubeMaterial {
    /// Its depth compared with the gem that it takes the place of.
    pub const DEPTH: f32 = 0.05;
}

premultiplied_material!(HypercubeMaterial, vertex + fragment "gem/hypercube.wesl");

/// Turns two of the coordinates into each other.
fn turn(p: &mut Vec4, a: usize, b: usize, angle: f32) {
    let (sin, cos) = angle.sin_cos();
    (p[a], p[b]) = (cos * p[a] - sin * p[b], sin * p[a] + cos * p[b]);
}

/// Where the corners are seen in 3D after turning for `time`. The bits of the number of a corner
/// say on which side it is in each dimension.
fn corners(time: f32) -> [Vec3; CORNERS] {
    let (x, w) = (0, 3);
    let aside = ASIDE + SWAY_ASIDE * (time * SWAY_RATE).sin();
    let lean = LEAN + SWAY_LEAN * (time * SWAY_RATE * 1.7).sin();
    let view = Quat::from_rotation_z(time * ROLL)
        * Quat::from_rotation_x(lean)
        * Quat::from_rotation_y(aside);
    let corners: [Vec3; CORNERS] = std::array::from_fn(|corner| {
        let side = |axis: usize| if corner >> axis & 1 == 1 { 1.0 } else { -1.0 };
        let mut p = Vec4::from_array(std::array::from_fn(side));
        turn(&mut p, x, w, time * INSIDE_OUT);
        view * (p.truncate() * EYE_4D / (EYE_4D - p.w)) * SIZE
    });
    // One side is larger than the other for much of the time, so keep it in the middle.
    let outline = silhouette(&corners, 0.0);
    let low = outline.iter().copied().fold(Vec2::MAX, Vec2::min);
    let high = outline.iter().copied().fold(Vec2::MIN, Vec2::max);
    let off = ((low + high) / 2.0).extend(0.0);
    corners.map(|corner| corner - off)
}

/// The corners of each face, in order around it.
fn face_corners() -> impl Iterator<Item = [usize; 4]> {
    // The two dimensions it extends in, and the side it is on in the two others.
    (0..4)
        .flat_map(|a| (a + 1..4).map(move |b| (1 << a, 1 << b)))
        .flat_map(|(a, b)| {
            (0..CORNERS)
                .filter(move |corner| corner & (a | b) == 0)
                .map(move |corner| [corner, corner | a, corner | a | b, corner | b])
        })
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
        let normal = (face[2] - face[0]).cross(face[3] - face[1]);
        // Seen as a line. It has no area for a ray to hit.
        if normal.length() < 1e-4 {
            continue;
        }
        let normal = normal.normalize();
        let middle = face.iter().sum::<Vec3>() / 4.0;
        slots[0] = normal.extend(normal.dot(middle));
        for i in 0..4 {
            let (from, to) = (face[i], face[(i + 1) % 4]);
            let inwards = normal.cross(to - from).normalize_or_zero();
            slots[i + 1] = inwards.extend(inwards.dot(from));
        }
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::PI;

    fn moments() -> impl Iterator<Item = f32> {
        (0..4000).map(|i| i as f32 * 0.05)
    }

    #[test]
    fn a_tesseract_has_24_faces_and_each_corner_is_on_6() {
        let faces: Vec<_> = face_corners().collect();
        assert_eq!(faces.len(), FACES);
        for corner in 0..CORNERS {
            assert_eq!(faces.iter().filter(|f| f.contains(&corner)).count(), 6);
        }
    }

    #[test]
    fn the_shadows_of_its_faces_are_flat_and_their_sides_face_inwards() {
        for time in moments() {
            let corners = corners(time);
            let parts = faces(&corners);
            for (parts, face) in parts.as_chunks::<PARTS>().0.iter().zip(face_corners()) {
                if parts[0] == Vec4::ZERO {
                    continue;
                }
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
    fn it_stays_about_as_large_as_a_gem() {
        let mut largest: f32 = 0.0;
        for time in moments() {
            let outline = silhouette(&corners(time), 0.0);
            assert!((3..=super::super::aura::MAX_CORNERS).contains(&outline.len()));
            let size = outline.iter().map(|p| p.length()).fold(0.0, f32::max);
            assert!(size > 0.6, "{size} at {time}");
            largest = largest.max(size);
        }
        assert!((0.9..1.15).contains(&largest), "{largest}");
    }

    #[test]
    fn its_outline_is_always_round() {
        for time in moments() {
            let outline = silhouette(&corners(time), 0.0);
            let widths: Vec<f32> = (0..36)
                .map(|i| {
                    let way = Vec2::from_angle(i as f32 * PI / 36.0);
                    let along = outline.iter().map(|p| p.dot(way));
                    along.clone().fold(f32::MIN, f32::max) - along.fold(f32::MAX, f32::min)
                })
                .collect();
            let narrow = widths.iter().copied().fold(f32::MAX, f32::min);
            let wide = widths.iter().copied().fold(0.0, f32::max);
            // A regular hexagon has 0.87, and a square 0.71.
            assert!(narrow / wide > 0.75, "{} at {time}", narrow / wide);
        }
    }
}
