// A beam of light from a hypercube to a gem that it destroys. It leaves the hypercube white and
// narrow, widens, and splits into the colours of the rainbow. The gem lights up in its own colour
// until it breaks, with a flash.
//
// Space: 1 unit is a cell, x along the beam, with the middle of the hypercube at 0.

import bevy_sprite_render::mesh2d::{
    functions as mesh_functions,
    vertex_input::{Vertex, decompress_vertex},
    view_bindings::globals,
};
import openjeweled::common::to_output;

// Must match CELL in layout.rs.
const CELL: f32 = 128.0;
/// How far the quad goes beyond the middle of the gem, and to either side of the beam.
const MARGIN: f32 = 1.0;
/// How wide the beam is at its start and at its end.
const NARROW: f32 = 0.035;
const WIDE: f32 = 0.17;
/// The last beam leaves by this progress, and how long each takes to arrive.
const LAST_START: f32 = 0.22;
const TRAVEL: f32 = 0.14;

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> tint: vec4<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var<uniform> timing: vec4<f32>;

struct Varyings {
    @builtin(position) position: vec4<f32>,
    @location(0) at: vec2<f32>,
    @location(1) @interpolate(flat) far: f32,
    @location(2) @interpolate(flat) progress: f32,
    /// The progress at which the gem breaks.
    @location(3) @interpolate(flat) hit: f32,
    @location(4) @interpolate(flat) seed: f32,
}

@vertex
fn vertex(vertex: Vertex) -> Varyings {
    let v = decompress_vertex(vertex, vertex.instance_index);
    let world_from_local = mesh_functions::get_world_from_local(vertex.instance_index);
    let along = normalize(world_from_local[0].xy);
    // Packed by `pack` in burst.rs and `seed` in prism.rs.
    let tag = mesh_functions::get_tag(vertex.instance_index);
    var out: Varyings;
    out.far = length(world_from_local[0].xy) / CELL;
    out.at = vec2<f32>(
        mix(-MARGIN, out.far + MARGIN, v.position.x + 0.5),
        2.0 * MARGIN * v.position.y,
    );
    let place = out.at.x * along + out.at.y * vec2<f32>(-along.y, along.x);
    let middle = world_from_local[3];
    out.position = mesh_functions::mesh2d_position_world_to_clip(
        vec4<f32>(middle.xy + place * CELL, middle.z, 1.0),
    );
    out.progress = f32(tag & 0xffffu) / 65535.0;
    out.hit = f32((tag >> 16u) & 0xffu) / 255.0;
    out.seed = f32(tag >> 24u) / 255.0;
    return out;
}

@fragment
fn fragment(in: Varyings) -> @location(0) vec4<f32> {
    let p = in.at;
    let start = 0.03 + LAST_START * in.seed;
    let arrived = saturate((in.progress - start) / TRAVEL);
    let head = in.far * arrived * arrived * (3.0 - 2.0 * arrived);
    // Rises to 1 when the gem breaks.
    let power = saturate((in.progress - start) / max(in.hit - start, 0.01));
    let after = saturate((in.progress - in.hit) / timing.x);
    let left = (1.0 - after) * (1.0 - after);

    // The beam.
    let part = saturate(p.x / in.far);
    let width = mix(NARROW, WIDE, part) * (0.75 + 0.5 * power);
    let across = p.y / width;
    let split = vec3<f32>(across) - vec3<f32>(-0.75, 0.0, 0.75) * smoothstep(0.0, 0.5, part);
    let colors = exp(-1.6 * split * split);
    let ripple = 0.85 + 0.15 * sin(9.0 * p.x - 22.0 * globals.time + 40.0 * in.seed);
    let core = exp(-across * across * 14.0) * (1.0 - 0.7 * part);
    var light = (mix(vec3<f32>(1.0), 0.35 + tint.rgb, 0.45 * part) * colors * ripple + core)
        * mix(0.28, 0.95, power * power);
    // It starts inside the hypercube and ends in the gem.
    light *= smoothstep(0.12, 0.42, p.x) * (1.0 - smoothstep(head - 0.25, head, p.x));

    // The gem.
    let to_gem = vec2<f32>(p.x - in.far, p.y);
    let r = length(to_gem);
    let lit = smoothstep(0.8, 1.0, arrived) * power * power;
    light += (0.25 + tint.rgb) * lit * 0.75 * exp(-7.0 * r * r);
    if after > 0.0 {
        // A star with four points.
        let star = saturate(1.0 - sqrt(abs(to_gem.x) * 1.1) - sqrt(abs(to_gem.y) * 1.1));
        light += (0.5 + tint.rgb) * (2.5 * star + 1.2 * exp(-9.0 * r * r));
        // And a ring of colours that comes off it.
        let ring = (vec3<f32>(r) - 0.8 * (1.0 - left) - vec3<f32>(0.05, 0.0, -0.05)) / 0.06;
        light += 0.7 * exp(-ring * ring);
    }
    light *= left * tint.w * (1.0 - smoothstep(0.8, 0.98, r) * step(in.far, p.x));
    return to_output(vec4<f32>(light, 0.0));
}
