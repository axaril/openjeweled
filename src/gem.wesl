// A gem: a convex solid that the vertex shader turns about its vertical axis, and that
// the fragment shader looks into by tracing a refracted ray through its facets.
//
// Space: 1 unit is half a cell, x right, y up, z towards the player.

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

// Must match MAX_FACETS in gem.rs.
const MAX_FACETS: u32 = 32u;

struct Gem {
    /// Outward normal and distance from the centre of each facet.
    facets: array<vec4<f32>, MAX_FACETS>,
    /// The colour at brightness 0, 1 and 2.
    dark: vec4<f32>,
    mid: vec4<f32>,
    pale: vec4<f32>,
    /// Facets seen almost from the side.
    rim: vec4<f32>,
    /// Lamps on the far and the near facets. The direction is divided by the spread, and w
    /// is the power.
    behind: array<vec4<f32>, 3>,
    front: array<vec4<f32>, 4>,
    rim_start: f32,
    rim_width: f32,
    refraction: f32,
    bend: f32,
    base: f32,
    /// How much the facets differ from each other in brightness.
    sparkle: f32,
    facet_count: u32,
    /// World height above which nothing is drawn.
    top: f32,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> gem: Gem;

const TAU: f32 = 6.2831853;
/// Distance of the eye, for a little perspective.
const EYE: f32 = 5.0;
/// How blurred the far facets look through the gem. Towards 0 they become sharp.
const SOFTNESS: f32 = 0.03;
struct Varyings {
    @builtin(position) position: vec4<f32>,
    /// On the gem, before turning.
    @location(0) local: vec3<f32>,
    @location(1) normal: vec3<f32>,
    /// Cosine and sine of the turn.
    @location(2) turn: vec2<f32>,
    /// 0 for the gem, 1 for its outline, 2 and up for its shadow.
    @location(3) layer: f32,
    @location(4) alpha: f32,
    @location(5) glow: f32,
    @location(6) world_y: f32,
}

fn turned(v: vec3<f32>, turn: vec2<f32>) -> vec3<f32> {
    return vec3<f32>(turn.x * v.x + turn.y * v.z, v.y, turn.x * v.z - turn.y * v.x);
}

fn turned_back(v: vec3<f32>, turn: vec2<f32>) -> vec3<f32> {
    return turned(v, vec2<f32>(turn.x, -turn.y));
}

@vertex
fn vertex(vertex: Vertex) -> Varyings {
    let v = decompress_vertex(vertex, vertex.instance_index);
    // Packed by `pack` in gem.rs.
    let tag = mesh_functions::get_tag(vertex.instance_index);
    let angle = f32(tag & 0xffffu) / 65536.0 * TAU;

    var out: Varyings;
    out.turn = vec2<f32>(cos(angle), sin(angle));
    out.alpha = f32((tag >> 16u) & 0xffu) / 255.0;
    out.glow = f32(tag >> 24u) / 255.0;
    out.local = v.position;
    out.normal = v.normal;
    out.layer = v.uv.x;

    let p = turned(v.position, out.turn);
    // Everything is drawn flat at the depth of the entity.
    let w = 1.0 - p.z / EYE;
    var flat_position = p.xy / w;
    if out.layer > 1.5 {
        flat_position += vec2<f32>(0.055, -0.065);
    }
    let world = mesh_functions::mesh2d_position_local_to_world(
        mesh_functions::get_world_from_local(vertex.instance_index),
        vec4<f32>(flat_position, 0.0, 1.0),
    );
    // Scaling by w changes nothing on screen, but makes interpolation correct.
    out.position = mesh_functions::mesh2d_position_world_to_clip(world) * w;
    out.world_y = world.y;
    return out;
}

/// Brightness that a lamp gives a facet facing this way.
fn lit(facing: vec3<f32>, lamp: vec4<f32>) -> f32 {
    return lamp.w * exp(dot(facing, lamp.xyz) - length(lamp.xyz));
}

/// The facet by which a ray from inside the gem leaves it. Near an edge this is a blend
/// of the facets that meet there, which makes everything seen through the gem soft.
fn exit_normal(origin: vec3<f32>, direction: vec3<f32>) -> vec3<f32> {
    var nearest = 100.0;
    for (var i = 0u; i < gem.facet_count; i++) {
        nearest = min(nearest, distance_to(gem.facets[i], origin, direction));
    }
    // Weighted by how much farther each is than the nearest. The plain distance would
    // make all the weights round to zero in the thick parts of a gem.
    var blend = vec3<f32>(0.0);
    for (var i = 0u; i < gem.facet_count; i++) {
        let farther = distance_to(gem.facets[i], origin, direction) - nearest;
        blend += gem.facets[i].xyz * exp(-farther / SOFTNESS);
    }
    return normalize(blend);
}

/// How far a ray from inside the gem goes before it meets a facet.
fn distance_to(facet: vec4<f32>, origin: vec3<f32>, direction: vec3<f32>) -> f32 {
    let speed = dot(facet.xyz, direction);
    if speed < 0.0001 {
        return 100.0;
    }
    return max(facet.w - dot(facet.xyz, origin), 0.0) / speed;
}

fn shade(p: vec3<f32>, normal: vec3<f32>, turn: vec2<f32>, glow: f32) -> vec3<f32> {
    let eye = turned_back(vec3<f32>(0.0, 0.0, EYE), turn);
    let ray = normalize(p - eye);
    // Bent slightly, so that a facet is not one flat colour.
    let near = normalize(turned(normal, turn) + gem.bend * turned(p, turn));
    let far = turned(exit_normal(p, refract(ray, normal, gem.refraction)), turn);

    var light = gem.base + 0.15 * glow;
    light += gem.sparkle * sin(dot(normal, vec3<f32>(9.0, 14.0, 6.0)));
    for (var i = 0u; i < 3u; i++) {
        light += lit(far, gem.behind[i]);
    }
    for (var i = 0u; i < 4u; i++) {
        light += lit(near, gem.front[i]);
    }
    var color = mix(gem.dark.rgb, gem.mid.rgb, saturate(light));
    color = mix(color, gem.pale.rgb, saturate(light - 1.0));

    let rim = smoothstep(0.0, 1.0, (gem.rim_start - dot(normal, -ray)) / gem.rim_width);
    return mix(color, gem.rim.rgb, rim);
}

@fragment
fn fragment(in: Varyings) -> @location(0) vec4<f32> {
    if in.world_y > gem.top {
        discard;
    }
    var color: vec4<f32>;
    if in.layer > 1.5 {
        // Several of these overlap, which softens the edge.
        color = vec4<f32>(0.0, 0.0, 0.0, 0.20 * in.alpha);
    } else if in.layer > 0.5 {
        color = vec4<f32>(gem.dark.rgb * 0.25, 0.85 * in.alpha);
    } else {
        color = vec4<f32>(shade(in.local, normalize(in.normal), in.turn, in.glow), in.alpha);
    }
@if(TONEMAP_IN_SHADER)
    color = tonemapping::tone_mapping(color, view.color_grading);
@if(SRGB_OUTPUT)
    color = vec4(linear_to_srgb(color.rgb), color.a);
@if(OKLAB_OUTPUT)
    color = vec4(linear_rgb_to_oklab(color.rgb), color.a);
    return color;
}
