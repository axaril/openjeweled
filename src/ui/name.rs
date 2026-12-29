//! The name of the game in the main menu. The letters are cut like gems, and `name.wesl` draws only
//! their outlines.

use crate::graphics::material::premultiplied_material;
use bevy::{
    asset::embedded_asset,
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderType},
    sprite_render::Material2dPlugin,
};

/// How wide the name is. It must fit in portrait.
pub(super) const WIDTH: f32 = 940.0;
/// Room around it for the thickness of the lines.
const MARGIN: f32 = 8.0;

// Must match the constants in `name.wesl`.
const LETTERS: usize = 8;
const EDGES: usize = 100;

/// A letter is some closed outlines. Its left end is at 0, and it is [`HEIGHT`] high, with y up.
type Letter = &'static [&'static [(f32, f32)]];

const HEIGHT: f32 = 100.0;
/// Between two letters.
const GAP: f32 = 16.0;

// One line per corner would hide their shapes.
#[rustfmt::skip]
const B: Letter = &[
    &[
        (0., 0.), (62., 0.), (78., 16.), (78., 42.), (70., 50.), (78., 58.), (78., 84.), (62., 100.),
        (0., 100.),
    ],
    &[(26., 20.), (46., 20.), (52., 26.), (52., 34.), (46., 40.), (26., 40.)],
    &[(26., 60.), (46., 60.), (52., 66.), (52., 74.), (46., 80.), (26., 80.)],
];
#[rustfmt::skip]
const E: Letter = &[&[
    (0., 0.), (66., 0.), (66., 22.), (26., 22.), (26., 39.), (58., 39.), (58., 61.), (26., 61.),
    (26., 78.), (66., 78.), (66., 100.), (0., 100.),
]];
#[rustfmt::skip]
const G: Letter = &[&[
    (78., 72.), (78., 80.), (58., 100.), (20., 100.), (0., 80.), (0., 20.), (20., 0.), (58., 0.),
    (78., 20.), (78., 56.), (42., 56.), (42., 36.), (52., 36.), (52., 28.), (46., 22.), (32., 22.),
    (26., 28.), (26., 72.), (32., 78.), (46., 78.), (52., 72.),
]];
const I: Letter = &[&[(0., 0.), (26., 0.), (26., 100.), (0., 100.)]];
#[rustfmt::skip]
const L: Letter = &[&[(0., 0.), (64., 0.), (64., 22.), (26., 22.), (26., 100.), (0., 100.)]];
#[rustfmt::skip]
const D: Letter = &[
    &[(0., 0.), (56., 0.), (78., 22.), (78., 78.), (56., 100.), (0., 100.)],
    &[(26., 22.), (44., 22.), (52., 30.), (52., 70.), (44., 78.), (26., 78.)],
];

const NAME: [Letter; LETTERS] = [B, E, G, I, L, D, E, D];

/// The name of the game.
#[derive(Component)]
pub(super) struct Name;

#[derive(Clone, ShaderType)]
struct Lettering {
    /// The ends of every edge.
    edges: [Vec4; EDGES],
    /// For each letter, where the next one begins, its first edge and the one after its last.
    letters: [Vec4; LETTERS],
    /// The size of the quad, and in z how opaque the name is.
    look: Vec4,
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub(super) struct NameMaterial {
    #[uniform(0)]
    lettering: Lettering,
}

premultiplied_material!(NameMaterial, fragment "ui/name.wesl");

impl NameMaterial {
    pub fn set_alpha(&mut self, alpha: f32) {
        self.lettering.look.z = alpha;
    }
}

pub(super) fn plugin(app: &mut App) {
    embedded_asset!(app, "name.wesl");
    app.add_plugins(Material2dPlugin::<NameMaterial>::default());
}

/// What draws the name, around its middle.
pub(super) fn build(
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<NameMaterial>,
) -> (Mesh2d, MeshMaterial2d<NameMaterial>) {
    let lettering = lettering();
    let mesh = Rectangle::from_size(lettering.look.xy());
    (
        Mesh2d(meshes.add(mesh)),
        MeshMaterial2d(materials.add(NameMaterial { lettering })),
    )
}

fn width(letter: Letter) -> f32 {
    let corners = letter.iter().copied().flatten();
    corners.fold(0.0, |width, &(x, _)| width.max(x))
}

/// Put the letters next to each other.
fn lettering() -> Lettering {
    let total = NAME.iter().map(|letter| width(letter)).sum::<f32>() + GAP * (LETTERS - 1) as f32;
    let scale = WIDTH / total;
    let middle = Vec2::new(total, HEIGHT) / 2.0;
    let mut edges = [Vec4::ZERO; EDGES];
    let mut letters = [Vec4::ZERO; LETTERS];
    let (mut left, mut count) = (0.0, 0);
    for (letter, range) in NAME.iter().zip(&mut letters) {
        let first = count;
        let place = |(x, y): (f32, f32)| (Vec2::new(left + x, y) - middle) * scale;
        for outline in *letter {
            for (i, &from) in outline.iter().enumerate() {
                let to = outline[(i + 1) % outline.len()];
                let (a, b) = (place(from), place(to));
                edges[count] = Vec4::new(a.x, a.y, b.x, b.y);
                count += 1;
            }
        }
        left += width(letter) + GAP;
        let next = (left - GAP / 2.0 - middle.x) * scale;
        *range = Vec4::new(next, first as f32, count as f32, 0.0);
    }
    debug_assert_eq!(count, EDGES);
    let size = Vec2::new(total, HEIGHT) * scale + 2.0 * MARGIN;
    Lettering {
        edges,
        letters,
        look: size.extend(1.0).extend(0.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shader_has_room_for_every_edge() {
        let edges: usize = NAME.iter().copied().flatten().map(|line| line.len()).sum();
        assert_eq!(edges, EDGES);
        let shader = include_str!("name.wesl");
        assert!(shader.contains(&format!("const EDGES: u32 = {EDGES}u;")));
        assert!(shader.contains(&format!("const LETTERS: u32 = {LETTERS}u;")));
    }
}
