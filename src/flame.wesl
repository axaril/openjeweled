// The fire around a flame gem: a thin fringe of flames that follows the gem's silhouette. It
// is drawn behind the gem.
//
// Space: as in gem.wesl, 1 unit is half a cell.

import bevy_sprite_render::mesh2d::{
    functions as mesh_functions,
    vertex_input::{Vertex, decompress_vertex},
    view_bindings::{globals, view},
};

@if(TONEMAP_IN_SHADER)
import bevy_core_pipeline::tonemapping;
@if(SRGB_OUTPUT)
import bevy_render::color_operations::linear_to_srgb;
@if(OKLAB_OUTPUT)
import bevy_render::color_operations::linear_rgb_to_oklab;

// Must match MAX_CORNERS in flame.rs.
const MAX_CORNERS: u32 = 24u;

/// How far the flames reach from the gem, at the sides and at the top.
const REACH: f32 = 0.13;
const REACH_UP: f32 = 0.34;

struct Flame {
    /// The gem's silhouette, anticlockwise.
    corners: array<vec4<f32>, MAX_CORNERS>,
    corner_count: u32,
    /// World height above which nothing is drawn.
    top: f32,
    padding: vec2<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> flame: Flame;

struct Varyings {
    @builtin(position) position: vec4<f32>,
    @location(0) local: vec2<f32>,
    @location(1) @interpolate(flat) seed: f32,
    @location(2) world_y: f32,
}

@vertex
fn vertex(vertex: Vertex) -> Varyings {
    let v = decompress_vertex(vertex, vertex.instance_index);
    let world = mesh_functions::mesh2d_position_local_to_world(
        mesh_functions::get_world_from_local(vertex.instance_index),
        vec4<f32>(v.position, 1.0),
    );
    var out: Varyings;
    out.position = mesh_functions::mesh2d_position_world_to_clip(world);
    out.local = v.position.xy;
    // Keeps neighbouring flames from moving in step.
    out.seed = f32(mesh_functions::get_tag(vertex.instance_index)) * 7.31;
    out.world_y = world.y;
    return out;
}

/// In whole numbers, as rounding errors would show up as cuts in the flames.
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

/// Noise that rises, the finer parts faster.
fn turbulence(p: vec2<f32>, time: f32) -> f32 {
    return 0.55 * noise(p * vec2<f32>(3.2, 1.9) - vec2<f32>(0.0, 3.4 * time))
        + 0.30 * noise(p * vec2<f32>(6.5, 3.8) - vec2<f32>(3.0, 7.5 * time))
        + 0.15 * noise(p * vec2<f32>(13.0, 8.0) - vec2<f32>(7.0, 14.0 * time));
}

/// The way from the nearest point of the gem to `p`. Zero inside the gem.
fn from_gem(p: vec2<f32>) -> vec2<f32> {
    var nearest = vec2<f32>(100.0);
    var inside = true;
    for (var i = 0u; i < flame.corner_count; i++) {
        let a = flame.corners[i].xy;
        let side = flame.corners[(i + 1u) % flame.corner_count].xy - a;
        let to = p - a;
        if side.x * to.y - side.y * to.x < 0.0 {
            inside = false;
        }
        let away = to - side * saturate(dot(to, side) / dot(side, side));
        if dot(away, away) < dot(nearest, nearest) {
            nearest = away;
        }
    }
    return select(nearest, vec2<f32>(0.0), inside);
}

fn fire(heat: f32) -> vec3<f32> {
    let color = mix(vec3<f32>(0.8, 0.06, 0.0), vec3<f32>(1.0, 0.30, 0.02), smoothstep(0.0, 0.5, heat));
    return mix(color, vec3<f32>(1.0, 0.72, 0.20), smoothstep(0.5, 1.0, heat));
}

@fragment
fn fragment(in: Varyings) -> @location(0) vec4<f32> {
    if in.world_y > flame.top {
        discard;
    }
    let p = in.local;
    let time = globals.time;
    let away = from_gem(p);
    let distance = length(away);
    let up = max(away.y / max(distance, 0.001), 0.0);

    let rough = turbulence(p * 1.3 + vec2<f32>(in.seed % 97.0, 0.0), time * 0.7);
    let reach = mix(REACH, REACH_UP, up * up);
    // 1 at the gem, 0 where the longest flames end.
    let left = 1.0 - distance / reach;
    let heat = left + (rough - 0.64) * 1.3;
    let body = smoothstep(0.0, 0.35, heat) * smoothstep(0.0, 0.25, left);

    // As `flicker` in gem.wesl, which lights the gems around.
    let pulse = 0.78 + 0.12 * sin(3.0 * time + in.seed) + 0.10 * sin(7.3 * time + 1.7 * in.seed);
    let glow = 0.40 * pulse * exp(-distance * 9.0) * (1.0 - smoothstep(0.25, 0.42, distance));

    // Premultiplied: the glow adds light, and the flames mostly cover what is behind them.
    var color = vec4<f32>(
        fire(heat) * body * 0.9 + vec3<f32>(1.0, 0.28, 0.03) * glow * (1.0 - body),
        0.7 * body,
    );
@if(TONEMAP_IN_SHADER)
    color = tonemapping::tone_mapping(color, view.color_grading);
@if(SRGB_OUTPUT)
    color = vec4(linear_to_srgb(color.rgb), color.a);
@if(OKLAB_OUTPUT)
    color = vec4(linear_rgb_to_oklab(color.rgb), color.a);
    return color;
}
