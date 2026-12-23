// A lightning gem going off: lightning that shoots from it along its row, and in a second,
// turned copy along its column, to the edges of the board. It keeps taking
// other shapes, and dies away as the gems are destroyed, with a flash at each.
//
// Space: 1 unit is a cell, with the gem at 0 and the row or column along x. Nothing may reach
// the long sides of the strip, HALF_WIDTH in strike.rs.

import bevy_sprite_render::mesh2d::vertex_input::Vertex;
import openjeweled::bolt::{CORE, HALO, bolt, dim, electric, zigzag};
import openjeweled::common::{hash, to_output};
import openjeweled::effects::burst::{Varyings, burst_vertex};

// Must match CELL in layout.rs.
const CELL: f32 = 128.0;
/// How often it takes another shape.
const SHAPES: f32 = 24.0;
/// How long the lightning takes to cross the board, as a part of the whole.
const CROSSING: f32 = 0.07;
const STRANDS: i32 = 3;
/// Width of the thickest strand.
const WIDTH: f32 = 0.06;

/// The corners of the board, in cells.
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> board: vec4<f32>;
/// How many cells the lightning goes, and the progress at which it destroys the first gem and
/// the last. Then how long the flash at each lasts, as a part of the whole.
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var<uniform> timing: vec4<f32>;

@vertex
fn vertex(vertex: Vertex) -> Varyings {
    return burst_vertex(vertex);
}

/// Where a strand is, to the side of the straight line. They all meet in the gem.
fn strand(x: f32, index: i32, shape: i32) -> f32 {
    return (0.55 + 0.35 * f32(index)) * zigzag(x * 1.3, shape + 31 * index) * min(abs(x), 1.0);
}

/// Short branches off the first strand, at most one for each cell.
fn branches(p: vec2<f32>, shape: i32) -> vec4<f32> {
    var light = vec4<f32>(0.0);
    let cell = i32(floor(p.x));
    for (var i = cell - 1; i <= cell + 1; i++) {
        let one = vec2<i32>(i, shape + 500);
        let x = f32(i) + hash(one);
        let root = vec2<f32>(x, strand(x, 0, shape));
        let up = select(-1.0, 1.0, hash(one + vec2<i32>(0, 700)) > 0.5);
        let ahead = select(-1.0, 1.0, x > 0.0);
        let to = root + vec2<f32>(0.5 * ahead, (0.3 + 0.35 * hash(one + vec2<i32>(0, 900))) * up);
        let branch = bolt(p, root, to, 0.25, 0.0, shape + i * 7);
        light = max(light, electric(branch.x, 0.45 * WIDTH * (1.0 - 0.8 * branch.y)));
    }
    return light;
}

/// The flashes at the gems that have just been destroyed. Only adds light.
fn flashes(p: vec2<f32>, t: f32) -> vec3<f32> {
    var light = vec3<f32>(0.0);
    let cell = i32(round(p.x));
    for (var i = cell - 1; i <= cell + 1; i++) {
        let age = (t - mix(timing.y, timing.z, abs(f32(i)) / timing.x)) / timing.w;
        if age < 0.0 || age > 1.0 {
            continue;
        }
        let r = length(p - vec2<f32>(f32(i), 0.0));
        let glow = CORE * 1.2 * exp(-9.0 * r * r) + HALO * exp(-3.5 * r * r);
        // The other copy adds the same again in the middle.
        light += select(1.0, 0.5, i == 0) * glow * (1.0 - age) * (1.0 - age) * (1.0 - smoothstep(0.7, 1.15, r));
    }
    return light;
}

@fragment
fn fragment(in: Varyings) -> @location(0) vec4<f32> {
    let p = in.local;
    let t = in.progress;
    let left = 1.0 - t;
    let shape = i32(in.seed) * 40 + i32(floor(t * SHAPES)) * 1009;

    var light = branches(p, shape) * 0.8;
    for (var i = 0; i < STRANDS; i++) {
        let width = WIDTH * (0.35 + 0.65 * left) / (1.0 + 0.9 * f32(i));
        light = max(light, electric(abs(p.y - strand(p.x, i, shape)), width));
    }
    // The air around it.
    let beam = 0.45 * exp(-7.0 * p.y * p.y) * left;
    light += vec4<f32>(HALO * beam, 0.25 * beam) * (1.0 - light.a);

    // Not yet there, gone again, and less bright just before each new shape.
    let tip = 8.5 * min(t / CROSSING, 1.0);
    let there = 1.0 - smoothstep(tip - 0.3, tip + 0.05, abs(p.x));
    let fading = 1.0 - smoothstep(timing.y, timing.z, t);
    light = dim(light, there * fading * (1.0 - 0.4 * fract(t * SHAPES)));

    // The gem flares up. The other copy adds the same again.
    let r = length(p);
    let burst = (1.0 - smoothstep(0.0, timing.w, t)) * (1.0 - smoothstep(0.7, 1.15, r));
    light += vec4<f32>(CORE * 0.6 * exp(-9.0 * r * r) + HALO * 0.5 * exp(-3.0 * r * r), 0.0) * burst;
    light += vec4<f32>(flashes(p, t), 0.0);

    let world = in.world / CELL;
    let inside = min(world - board.xy, board.zw - world);
    let on_board = smoothstep(-0.2, 0.05, min(inside.x, inside.y));
    let sides = 1.0 - smoothstep(1.0, 1.18, abs(p.y));
    return to_output(light * on_board * sides);
}
