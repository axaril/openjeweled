//! Solids described by their facets: finding corners and outlines, and breaking into pieces.

use bevy::prelude::*;

/// Distance of the eye, for a little perspective. Must match the constant in `gem.wesl`.
pub const EYE: f32 = 5.0;

/// Corners closer together than this are the same corner.
const SAME_CORNER: f32 = 2e-3;

/// Where the pieces of a broken gem are centred, roughly. Each point of the gem goes to the
/// nearest of these. Uneven, so that the pieces differ. The flat cuts are thin in z.
pub const SHARD_SEEDS: [Vec3; 7] = [
    Vec3::new(0.06, -0.04, 0.05),
    Vec3::new(0.46, 0.14, -0.10),
    Vec3::new(0.16, 0.50, 0.12),
    Vec3::new(-0.36, 0.34, -0.08),
    Vec3::new(-0.44, -0.16, 0.10),
    Vec3::new(-0.12, -0.52, -0.12),
    Vec3::new(0.38, -0.40, 0.08),
];

/// A plane. The solid is whatever lies behind all of its facets.
#[derive(Clone, Copy, Debug)]
pub struct Facet {
    /// Outwards.
    pub normal: Vec3,
    /// From the centre of the solid.
    pub distance: f32,
}

impl Facet {
    pub fn new(normal: Vec3, through: Vec3) -> Self {
        let normal = normal.normalize();
        Self {
            normal,
            distance: normal.dot(through),
        }
    }

    /// Stretch and then move.
    pub fn transformed(self, scale: Vec3, offset: Vec3) -> Self {
        Self::new(
            self.normal / scale,
            self.normal * self.distance * scale + offset,
        )
    }
}

/// The corners of a facet, anticlockwise from outside.
pub fn outline(facets: &[Facet], index: usize) -> Vec<Vec3> {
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

/// The corners of a solid, each of them once.
pub fn corners(facets: &[Facet]) -> Vec<Vec3> {
    let mut corners: Vec<Vec3> = Vec::new();
    for corner in (0..facets.len()).flat_map(|index| outline(facets, index)) {
        // Each is found once for every facet that meets there.
        if corners.iter().all(|c| c.distance(corner) > SAME_CORNER) {
            corners.push(corner);
        }
    }
    corners
}

/// Where the player sees a point of a turned solid. As in the vertex shader.
fn project(p: Vec3) -> Vec2 {
    p.xy() / (1.0 - p.z / EYE)
}

/// The edge of a solid as seen by the player after turning by `angle`, anticlockwise.
pub fn silhouette(corners: &[Vec3], angle: f32) -> Vec<Vec2> {
    let turn = Quat::from_rotation_y(angle);
    let mut points: Vec<Vec2> = corners
        .iter()
        .map(|&corner| project(turn * corner))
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

/// Break a solid into pieces. Each is centred on its own middle, and comes with where that
/// was in the solid.
pub fn shatter(solid: &[Facet]) -> Vec<(Vec<Facet>, Vec3)> {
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

#[cfg(test)]
mod tests {
    use super::{
        super::{MAX_FACETS, cuts::solids},
        *,
    };
    use std::f32::consts::TAU;

    #[test]
    fn solids_are_closed_and_fit_their_cell() {
        for (color, facets) in solids().iter().enumerate() {
            assert!(facets.len() <= MAX_FACETS, "colour {color}");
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
                }
            }
            // Euler: corners - edges + facets = 2, and each edge joins two facets.
            assert_eq!(
                corners(facets).len() + facets.len(),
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
        for (color, facets) in solids().iter().enumerate() {
            let corners = &corners(facets);
            for step in 0..64 {
                let angle = TAU * step as f32 / 64.0;
                let edge = silhouette(corners, angle);
                assert!(
                    (3..=crate::graphics::gem::aura::MAX_CORNERS).contains(&edge.len()),
                    "{color}"
                );
                for &corner in corners {
                    let p = project(Quat::from_rotation_y(angle) * corner);
                    for (i, &a) in edge.iter().enumerate() {
                        let side = (edge[(i + 1) % edge.len()] - a).normalize();
                        assert!(side.perp_dot(p - a) > -0.01, "colour {color}, turn {angle}");
                    }
                }
            }
        }
    }
}
