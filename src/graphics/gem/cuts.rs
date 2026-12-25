//! The cut of each colour of gem.

use super::solid::Facet;
use crate::sim::COLORS;
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI, TAU};

/// The smallest turn after which each cut looks the same again.
pub const NEUTRAL_TURNS: [f32; COLORS] = [PI, PI, TAU / 6.0, PI, PI, PI, TAU / 8.0];

/// The cut of each colour. Index with [`crate::sim::Gem::color`].
pub fn solids() -> [Vec<Facet>; COLORS] {
    [
        emerald_cut(),
        football(),
        barrel(),
        cushion(),
        triangle(),
        icosahedron(),
        brilliant_cut(),
    ]
}

/// Red: a square with its corners taken off.
fn emerald_cut() -> Vec<Facet> {
    let z = Vec3::Z;
    let sides = [(0.48, -0.46), (0.75, -0.18), (0.75, 0.18), (0.48, 0.46)];
    let corners = [(0.679, -0.46), (0.884, -0.18), (0.884, 0.18), (0.679, 0.46)];
    let mut facets = rings(z, 4, 0.0, &sides);
    facets.extend(rings(z, 4, FRAC_PI_4, &corners));
    facets.extend([cap(z, 0.46), cap(-z, 0.46)]);
    facets
}

/// White: a ball of pentagons and hexagons. An edge between two hexagons faces the player,
/// as in the first frame of `old_assets/gems/lighting_maps/normal`.
fn football() -> Vec<Facet> {
    let hexagons = icosahedron_faces().into_iter().map(|n| (n, 0.697));
    let pentagons = icosahedron_corners().into_iter().map(|n| (n, 0.703));
    hexagons
        .chain(pentagons)
        .map(|(normal, distance)| cap(normal.normalize(), distance))
        .collect()
}

/// Green: six sides around an upright axis.
fn barrel() -> Vec<Facet> {
    let y = Vec3::Y;
    let profile = [
        (0.26, -0.73),
        (0.52, -0.62),
        (0.69, 0.0),
        (0.52, 0.62),
        (0.26, 0.73),
    ];
    let mut facets = rings(y, 6, FRAC_PI_2, &profile);
    facets.extend([cap(y, 0.73), cap(-y, 0.73)]);
    facets
}

/// Yellow: a square standing on its corner.
fn cushion() -> Vec<Facet> {
    let z = Vec3::Z;
    let profile = [
        (0.27, -0.32),
        (0.40, -0.26),
        (0.57, 0.0),
        (0.40, 0.26),
        (0.27, 0.32),
    ];
    let mut facets = rings(z, 4, FRAC_PI_4, &profile);
    facets.extend([cap(z, 0.32), cap(-z, 0.32)]);
    facets
}

/// Purple: a triangle, stretched to fill the cell.
fn triangle() -> Vec<Facet> {
    let z = Vec3::Z;
    let profile = [(0.5, -0.32), (1.0, 0.0), (0.5, 0.32)];
    let mut facets = rings(z, 3, FRAC_PI_2 + PI, &profile);
    facets.extend([cap(z, 0.32), cap(-z, 0.32)]);
    facets
        .into_iter()
        .map(|f| f.transformed(Vec3::new(0.46, 0.52, 1.0), Vec3::Y * -0.24))
        .collect()
}

/// Orange: seen along an edge, which gives a hexagon standing on its point.
fn icosahedron() -> Vec<Facet> {
    let size = 0.72 / GOLDEN;
    let on_face = Vec3::new(1.0, 0.0, GOLDEN) * size;
    let face = Vec3::new(GOLDEN, 0.0, 1.0 / GOLDEN).normalize();
    icosahedron_faces()
        .into_iter()
        .map(|n| cap(n.normalize(), face.dot(on_face)))
        .collect()
}

/// Blue: point down.
fn brilliant_cut() -> Vec<Facet> {
    let y = Vec3::Y;
    let profile = [(0.0, -0.81), (0.72, 0.37), (0.40, 0.85)];
    let mut facets = rings(y, 8, FRAC_PI_2 + 0.24, &profile);
    facets.push(cap(y, 0.85));
    facets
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

/// The golden ratio.
const GOLDEN: f32 = std::f32::consts::GOLDEN_RATIO;

/// The ways to give two numbers a sign.
const SIGNS: [(f32, f32); 4] = [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)];

/// A vector and the same with its parts moved along, once and twice.
fn cyclic(v: Vec3) -> [Vec3; 3] {
    [v, Vec3::new(v.z, v.x, v.y), Vec3::new(v.y, v.z, v.x)]
}

/// The directions of the 20 triangles of an icosahedron. Not normalized.
fn icosahedron_faces() -> Vec<Vec3> {
    let mut faces = Vec::new();
    for (a, b) in SIGNS {
        faces.extend([Vec3::new(1.0, a, b), Vec3::new(-1.0, a, b)]);
        faces.extend(cyclic(Vec3::new(0.0, a / GOLDEN, b * GOLDEN)));
    }
    faces
}

/// The directions of its 12 points. Not normalized.
fn icosahedron_corners() -> Vec<Vec3> {
    SIGNS
        .into_iter()
        .flat_map(|(a, b)| cyclic(Vec3::new(a, 0.0, b * GOLDEN)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
