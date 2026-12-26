//! The colours and lighting of the gems and their shards.

use crate::sim::COLORS;
use bevy::prelude::*;

/// Tints for effects. Index with [`crate::sim::Gem::color`].
pub const GEM_COLORS: [Color; crate::sim::COLORS] = [
    Color::srgb(1.0, 0.25, 0.3),
    Color::srgb(1.0, 0.65, 0.25),
    Color::srgb(1.0, 0.9, 0.25),
    Color::srgb(0.3, 1.0, 0.45),
    Color::srgb(0.4, 0.75, 1.0),
    Color::srgb(1.0, 0.4, 1.0),
    Color::srgb(1.0, 1.0, 1.0),
];

/// Light on the facets that face a certain way.
#[derive(Clone, Copy)]
pub struct Lamp {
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
    pub fn packed(self) -> Vec4 {
        let (sin, cos) = self.right.sin_cos();
        let direction = Vec3::new(sin * self.up.cos(), self.up.sin(), cos * self.up.cos());
        (direction / self.spread).extend(self.power)
    }
}

/// How a gem is lit and coloured.
pub struct Look {
    /// The gem at brightness 0, 1 and 2, and where it is seen edge-on.
    pub colors: [&'static str; 4],
    /// The rim starts where the cosine to the viewer is below the first number, and is
    /// full once it is lower by the second.
    pub rim: (f32, f32),
    /// Ratio of refractive indices, air to gem. 1 does not bend light.
    pub refraction: f32,
    /// How far the facets bulge, which gives them gradients.
    pub bend: f32,
    /// Brightness without any lamp.
    pub base: f32,
    /// Lamps on the far facets, seen through the gem, and on the near ones.
    pub behind: [Lamp; 3],
    pub front: [Lamp; 4],
}

/// How each gem looks. Index with [`crate::sim::Gem::color`].
///
/// These numbers were fitted by least squares to the original frames in
/// `old_assets/gems/128px`, so they are not meaningful one by one.
#[rustfmt::skip]
pub const LOOKS: [Look; COLORS] = [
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
];

/// Shards are lit by wide lamps, as they are seen from all sides and are too small and quick
/// for the finer ones of a gem. Only the colours are those of the gem.
pub fn shard_look(gem: &Look) -> Look {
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
