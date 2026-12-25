// The tiles below the gems in alchemy blitz: plates of stone, lead or gold, which fade into
// one another. They are darker than the gems, which have to stand out.
//
// Space: 1 unit is a cell, with y down, from the top left corner of the board.

import bevy_sprite_render::mesh2d::{vertex_output::VertexOutput, view_bindings::globals};
import openjeweled::common::{hash, noise, over, to_output};

/// Tiles in a row, as `SIZE` in sim.rs.
const SIZE: i32 = 8;

/// How much a plate hides what is behind it, such as the glow of blazing speed.
const STONE_COVER: f32 = 0.45;
const METAL_COVER: f32 = 0.88;

/// In sRGB, from the dark to the light parts of each.
const STONE: vec3<f32> = vec3<f32>(0.045, 0.045, 0.055);
const STONE_LIGHT: vec3<f32> = vec3<f32>(0.075, 0.075, 0.09);
const LEAD: vec3<f32> = vec3<f32>(0.13, 0.15, 0.185);
const LEAD_LIGHT: vec3<f32> = vec3<f32>(0.27, 0.30, 0.35);
const GOLD: vec3<f32> = vec3<f32>(0.33, 0.205, 0.03);
const GOLD_LIGHT: vec3<f32> = vec3<f32>(0.62, 0.43, 0.10);
const FLARE: vec3<f32> = vec3<f32>(1.0, 0.87, 0.50);

/// A gleam that crosses the gold: how often, in crossings per second, and how wide it is in cells.
const GLEAM_RATE: f32 = 0.2;
const GLEAM_WIDTH: f32 = 0.9;

/// As `Look` in tiles.rs.
struct Look {
    /// Row by row. What it was and what it becomes, 0 for stone, 1 for lead and 2 for
    /// gold; how far it has faded into that; and how brightly it flares.
    tiles: array<vec4<f32>, 64>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> look: Look;

/// A tile of one metal, which is flat and fills its cell. `at` is the place on the board.
fn plate(metal: f32, at: vec2<f32>, cell: vec2<i32>) -> vec4<f32> {
    // Neighbours differ a little, so that the cells can be told apart: every other one is lighter, and
    // each has a shade of its own.
    let checker = f32((cell.x + cell.y) % 2) - 0.5;
    let shade = 0.16 * checker + 0.12 * (hash(cell) - 0.5);

    if metal < 0.5 {
        let grain = noise(at * 9.0) * 0.5 + noise(at * 23.0) * 0.3;
        let light = clamp(grain + shade, 0.0, 1.0);
        return over(vec4<f32>(0.0), mix(STONE, STONE_LIGHT, light), STONE_COVER);
    }
    if metal < 1.5 {
        // Dull and blotched.
        let grain = noise(at * 5.0 + 17.0) * 0.4 + noise(at * 14.0) * 0.2 - 0.3;
        let light = clamp(0.35 + grain + shade, 0.0, 1.0);
        return over(vec4<f32>(0.0), mix(LEAD, LEAD_LIGHT, light), METAL_COVER);
    }
    // Brushed, and polished enough to gleam.
    let brushed = 0.12 * (noise(vec2<f32>(at.x * 3.0, at.y * 60.0)) - 0.5);
    let way = f32(2 * SIZE) + 4.0;
    let gleam_at = fract(globals.time * GLEAM_RATE) * way - 2.0;
    let gleam = exp(-pow((at.x + at.y - gleam_at) / GLEAM_WIDTH, 2.0));
    let light = clamp(0.35 + brushed + shade + 0.5 * gleam, 0.0, 1.0);
    return over(vec4<f32>(0.0), mix(GOLD, GOLD_LIGHT, light), METAL_COVER);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let at = in.uv * f32(SIZE);
    let cell = clamp(vec2<i32>(floor(at)), vec2<i32>(0), vec2<i32>(SIZE - 1));
    let tile = look.tiles[cell.y * SIZE + cell.x];

    var color = plate(tile.x, at, cell);
    if tile.z > 0.0 {
        color = mix(color, plate(tile.y, at, cell), tile.z);
    }
    color = over(color, FLARE, 0.85 * tile.w * tile.w);
    return to_output(color);
}
