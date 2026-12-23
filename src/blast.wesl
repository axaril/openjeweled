// The explosion of a flame gem, in the style of a cartoon: a lumpy fireball in bands of
// colour that bursts open, hollows out from the middle and breaks up, with a shock wave,
// spikes of light at the start, and sparks.
//
// Space: 1 unit is a cell, with the middle of the explosion at 0. Nothing may reach the edge
// of the quad, HALF_SIZE in blast.rs.

import bevy_sprite_render::mesh2d::{
    functions as mesh_functions,
    vertex_input::{Vertex, decompress_vertex},
    view_bindings::view,
};

@if(TONEMAP_IN_SHADER)
import bevy_core_pipeline::tonemapping;
@if(SRGB_OUTPUT)
import bevy_render::color_operations::linear_to_srgb;
@if(OKLAB_OUTPUT)
import bevy_render::color_operations::linear_rgb_to_oklab;

/// How far the fireball and the shock wave get. An explosion clears 1.5 cells each way.
// SHOCK must match the constant in warp.wesl, which also follows the path of the wave.
const FIREBALL: f32 = 1.75;
const SHOCK: f32 = 2.3;
/// Width of the soft edge of a shape.
const EDGE: f32 = 0.02;
/// Distance over which the slope of the billows is measured. Larger is smoother.
const RELIEF: f32 = 0.08;
const SPARKS: i32 = 14;

const TAU: f32 = 6.2831853;

struct Varyings {
    @builtin(position) position: vec4<f32>,
    @location(0) local: vec2<f32>,
    /// 0 to 1.
    @location(1) @interpolate(flat) progress: f32,
    @location(2) @interpolate(flat) seed: f32,
}

@vertex
fn vertex(vertex: Vertex) -> Varyings {
    let v = decompress_vertex(vertex, vertex.instance_index);
    let world = mesh_functions::mesh2d_position_local_to_world(
        mesh_functions::get_world_from_local(vertex.instance_index),
        vec4<f32>(v.position, 1.0),
    );
    // Packed by `pack` in blast.rs.
    let tag = mesh_functions::get_tag(vertex.instance_index);
    var out: Varyings;
    out.position = mesh_functions::mesh2d_position_world_to_clip(world);
    out.local = v.position.xy;
    out.progress = f32(tag & 0xffffu) / 65535.0;
    out.seed = f32((tag >> 16u) % 97u) * 7.0;
    return out;
}

// `hash` and `noise` are as in flame.wesl.
fn hash(cell: vec2<i32>) -> f32 {
    var h = (bitcast<u32>(cell.x) * 0x8da6b343u) ^ (bitcast<u32>(cell.y) * 0xd8163841u);
    h = (h ^ (h >> 15u)) * 0x2c1b3c6du;
    h = (h ^ (h >> 12u)) * 0x297a2d39u;
    return f32((h ^ (h >> 15u)) & 0xffffu) / 65535.0;
}

fn noise(p: vec2<f32>) -> f32 {
    let cell = vec2<i32>(floor(p));
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(hash(cell), hash(cell + vec2<i32>(1, 0)), u.x),
        mix(hash(cell + vec2<i32>(0, 1)), hash(cell + vec2<i32>(1, 1)), u.x),
        u.y,
    );
}

/// 0 below `limit` and 1 above it.
fn cut(limit: f32, x: f32) -> f32 {
    return smoothstep(limit - EDGE, limit + EDGE, x);
}

/// From smoke to white hot. The colours run into each other, but still show as bands.
fn fire(heat: f32) -> vec3<f32> {
    var color = vec3<f32>(0.14, 0.012, 0.015);
    color = mix(color, vec3<f32>(0.62, 0.03, 0.008), smoothstep(0.02, 0.24, heat));
    color = mix(color, vec3<f32>(1.0, 0.17, 0.01), smoothstep(0.22, 0.44, heat));
    color = mix(color, vec3<f32>(1.0, 0.50, 0.03), smoothstep(0.44, 0.68, heat));
    color = mix(color, vec3<f32>(1.0, 0.85, 0.30), smoothstep(0.68, 0.92, heat));
    return mix(color, vec3<f32>(1.0, 1.0, 0.92), smoothstep(0.92, 1.2, heat));
}

/// The puffs of the fire, 0 to 1. Bending the space first makes them curl.
fn billows(q: vec2<f32>, shift: vec2<f32>, t: f32) -> f32 {
    let bent = q + 0.22 * vec2<f32>(
        noise(q * 2.7 - shift + 1.3 * t) - 0.5,
        noise(q * 2.7 + shift.yx - 1.1 * t) - 0.5,
    );
    return 0.60 * noise(bent * 3.6 + shift)
        + 0.30 * noise(bent * 8.0 - shift)
        + 0.10 * noise(bent * 17.0 + shift.yx);
}

/// Puts `color` over what is there. Both are premultiplied.
fn over(color: vec4<f32>, below: vec4<f32>) -> vec4<f32> {
    return color + below * (1.0 - color.a);
}

@fragment
fn fragment(in: Varyings) -> @location(0) vec4<f32> {
    let p = in.local;
    let t = in.progress;
    let shift = vec2<f32>(in.seed, in.seed * 0.7);
    let r = length(p);
    let way = p / max(r, 0.001);
    let grown = 1.0 - pow(1.0 - t, 4.0);

    // A quick wave ahead of the fire, getting thinner.
    let wave = SHOCK * (1.0 - pow(1.0 - min(t * 1.5, 1.0), 2.5));
    let width = 0.16 * (1.0 - smoothstep(0.0, 0.62, t));
    let shock = (1.0 - smoothstep(0.0, width + EDGE, abs(r - wave)))
        * smoothstep(0.0, 0.05, width) * 0.75;
    var color = vec4<f32>(vec3<f32>(1.0, 0.75, 0.35) * shock, shock * 0.5);

    // Spikes of light that shoot out and shrink back.
    let turn = atan2(p.y, p.x) / TAU * 13.0 + in.seed * 0.37;
    let spike = i32(floor(turn)) % 13;
    let length_of = (0.9 + 1.3 * hash(vec2<i32>((spike + 13) % 13, i32(in.seed))))
        * smoothstep(0.0, 0.12, t) * (1.0 - smoothstep(0.15, 0.42, t));
    let across = 1.0 - abs(fract(turn) * 2.0 - 1.0);
    let ray = cut(0.0, across * 0.7 - r / max(length_of, 0.001) * 0.7) * step(0.05, length_of);
    color = over(vec4<f32>(1.0, 0.80, 0.25, 1.0) * ray * 0.9, color);

    // The fireball. Its edge is made of big and small lumps. Noise over a circle has no seam.
    let lumps = 0.65 * noise(way * 2.4 + shift + 0.8 * t)
        + 0.35 * noise(way * 5.5 - shift - 1.5 * t);
    let edge = FIREBALL * grown * (0.68 + 0.5 * lumps);
    // Billows that travel outwards with the fire.
    let stretch = 0.35 + grown;
    let q = p / stretch;
    let billow = billows(q, shift, t);
    // The hole starts in the middle and eats its way out through the billows.
    let hole = edge * mix(-0.45, 1.25, smoothstep(0.12, 1.0, t)) + 0.9 * (billow - 0.5) * t;
    let depth = min(edge - r, r - hole);
    let body = smoothstep(-0.02, 0.07, depth);
    let heat = 1.25 * (1.0 - t) * (0.35 + 0.65 * saturate(depth / 0.45)) + 1.5 * (billow - 0.5)
        // The last wisps glow instead of going dark.
        + 0.55 * t * t;
    // The billows are lit from the upper left, as the gems are. White heat has no shadows.
    let slope = vec2<f32>(
        billows(q + vec2<f32>(RELIEF, 0.0), shift, t) - billow,
        billows(q + vec2<f32>(0.0, RELIEF), shift, t) - billow,
    ) / RELIEF;
    let relief = clamp(dot(slope, vec2<f32>(0.5, -0.85)) * 0.07, -0.14, 0.14);
    let lit = 1.0 + relief * (1.0 - smoothstep(0.75, 1.15, heat));
    // Slightly darker towards the edge, which makes it round.
    let round = mix(mix(0.6, 1.0, t * t), 1.0, smoothstep(0.0, 0.16, depth));
    // Light on whatever is around the fire.
    let glow = 0.5 * exp(-4.5 * max(-depth, 0.0)) * (1.0 - t) * smoothstep(0.0, 0.1, t)
        * (1.0 - smoothstep(1.9, 2.4, r));
    color += vec4<f32>(vec3<f32>(1.0, 0.30, 0.05) * glow, 0.0);
    color = over(vec4<f32>(fire(heat) * lit * round, 1.0) * body, color);

    // Sparks: drops that point the way they fly.
    var spark = 0.0;
    for (var i = 0; i < SPARKS; i++) {
        let one = vec2<i32>(i, i32(in.seed) + 5);
        let angle = (f32(i) + hash(one)) / f32(SPARKS) * TAU;
        let speed = hash(one + vec2<i32>(31, 0));
        let forward = vec2<f32>(cos(angle), sin(angle));
        let along = dot(p, forward) - (1.3 + 0.9 * speed) * (1.0 - pow(1.0 - t, 2.5));
        let aside = dot(p, vec2<f32>(-forward.y, forward.x));
        let size = (0.05 + 0.05 * hash(one + vec2<i32>(0, 57))) * (1.0 - t);
        // Longer behind than in front.
        let stretch = select(1.0, 0.28, along < 0.0);
        let far = length(vec2<f32>(along * stretch, aside));
        spark = max(spark, 1.0 - smoothstep(size - EDGE, size, far));
    }
    color = over(vec4<f32>(1.0, 0.72, 0.16, 1.0) * spark, color);

    // A flash at the start, which only adds light.
    let flash = exp(-1.6 * r * r) * (1.0 - smoothstep(0.0, 0.35, t));
    color += vec4<f32>(vec3<f32>(1.0, 0.62, 0.25) * flash, 0.0);

@if(TONEMAP_IN_SHADER)
    color = tonemapping::tone_mapping(color, view.color_grading);
@if(SRGB_OUTPUT)
    color = vec4(linear_to_srgb(color.rgb), color.a);
@if(OKLAB_OUTPUT)
    color = vec4(linear_rgb_to_oklab(color.rgb), color.a);
    return color;
}
