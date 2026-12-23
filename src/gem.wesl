// A gem or a shard of one: a convex solid that the vertex shader turns, and that the
// fragment shader looks into by tracing a refracted ray through its facets. Gems turn about
// their vertical axis, by the angle in the tag; shards tumble, by the entity's rotation.
//
// Space: 1 unit is half a cell, x right, y up, z towards the player.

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

// Must match MAX_FACETS in gem.rs.
const MAX_FACETS: u32 = 32u;

// Must match MAX_FIRES in gem.rs.
const MAX_FIRES: u32 = 16u;
// Must match CELL in layout.rs.
const HALF_CELL: f32 = 64.0;

/// How strongly the highlights of a flame gem waver.
const SHIMMER: f32 = 0.45;
/// How strongly a flame gem lights the gems around it, and how far, in half cells.
const FIRELIGHT: f32 = 1.5;
const FIRELIGHT_REACH: f32 = 4.2;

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
    /// The flame gems on the board: x and y in half cells, brightness, and a phase that
    /// keeps them from flickering in step.
    fires: array<vec4<f32>, MAX_FIRES>,
    rim_start: f32,
    rim_width: f32,
    refraction: f32,
    bend: f32,
    base: f32,
    facet_count: u32,
    /// World height above which nothing is drawn.
    top: f32,
    fire_count: u32,
    padding_0: u32,
    padding_1: u32,
    padding_2: u32,
    padding_3: u32,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> gem: Gem;

const TAU: f32 = 6.2831853;
/// Distance of the eye, for a little perspective.
const EYE: f32 = 5.0;
/// How blurred the far facets look through the gem. Towards 0 they become sharp.
const SOFTNESS: f32 = 0.03;
/// How far the points of a sparkle reach from the middle of a shard.
const SPARKLE_SIZE: f32 = 1.7;

struct Varyings {
    @builtin(position) position: vec4<f32>,
    /// On the gem, before turning.
    @location(0) local: vec3<f32>,
    @location(1) normal: vec3<f32>,
    /// Where the turn takes the x and y axes.
    @location(2) @interpolate(flat) turn_x: vec3<f32>,
    @location(8) @interpolate(flat) turn_y: vec3<f32>,
    /// 0 for the gem, 1 for its outline, 2 for its shadow, 3 for the sparkle on a shard.
    @location(3) layer: f32,
    @location(4) alpha: f32,
    @location(5) glow: f32,
    @location(6) world: vec2<f32>,
    /// The middle of the gem, in half cells.
    @location(7) @interpolate(flat) middle: vec2<f32>,
}

fn turned(v: vec3<f32>, turn: mat3x3<f32>) -> vec3<f32> {
    return turn * v;
}

fn turned_back(v: vec3<f32>, turn: mat3x3<f32>) -> vec3<f32> {
    // The transpose of a rotation undoes it.
    return v * turn;
}

@vertex
fn vertex(vertex: Vertex) -> Varyings {
    let v = decompress_vertex(vertex, vertex.instance_index);
    // Packed by `pack` in gem.rs.
    let tag = mesh_functions::get_tag(vertex.instance_index);
    let angle = f32(tag & 0xffffu) / 65536.0 * TAU;

    var out: Varyings;
    let world_from_local = mesh_functions::get_world_from_local(vertex.instance_index);
    // The scale is the same in x and y. In z it is not used.
    let scale = length(world_from_local[0].xyz);
    let entity_x = world_from_local[0].xyz / max(scale, 0.0001);
    let entity_y = world_from_local[1].xyz / max(scale, 0.0001);
    let entity_z = cross(entity_x, entity_y);
    out.turn_x = cos(angle) * entity_x - sin(angle) * entity_z;
    out.turn_y = entity_y;
    let turn = mat3x3<f32>(out.turn_x, out.turn_y, cross(out.turn_x, out.turn_y));
    out.alpha = f32((tag >> 16u) & 0xffu) / 255.0;
    out.glow = f32(tag >> 24u) / 255.0;
    out.local = v.position;
    out.normal = v.normal;
    out.layer = v.uv.x;

    let p = turned(v.position, turn);
    // Everything is drawn flat at the depth of the entity.
    let w = select(1.0 - p.z / EYE, 1.0, out.layer > 2.5);
    var flat_position = p.xy / w;
    if out.layer > 2.5 {
        // Always faces the player.
        flat_position = v.position.xy * SPARKLE_SIZE * (0.5 + 0.5 * out.glow);
    } else if out.layer > 1.5 {
        flat_position += vec2<f32>(0.055, -0.065);
    }
    let middle = world_from_local[3];
    let world = vec4<f32>(middle.xy + flat_position * scale, middle.z, 1.0);
    // Scaling by w changes nothing on screen, but makes interpolation correct.
    out.position = mesh_functions::mesh2d_position_world_to_clip(world) * w;
    out.world = world.xy;
    out.middle = middle.xy / HALF_CELL;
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

/// The brightness of a fire over time. The glow in flame.wesl follows the same rhythm.
fn flicker(phase: f32) -> f32 {
    let time = globals.time;
    return 0.78 + 0.12 * sin(3.0 * time + phase) + 0.10 * sin(7.3 * time + 1.7 * phase);
}

/// From -1 to 1, drifting over the facets, so that they do not all brighten together.
fn waver(facing: vec3<f32>, phase: f32) -> f32 {
    let time = globals.time;
    return 0.6 * sin(4.1 * time + phase + dot(facing, vec3<f32>(5.0, 7.0, 3.0)))
        + 0.4 * sin(6.7 * time - phase + dot(facing, vec3<f32>(-8.0, 4.0, 6.0)));
}

/// Light from the flame gems nearby, and how much they make the highlights waver. For looks only: it passes through whatever is between.
fn firelight(at: vec2<f32>, middle: vec2<f32>, near: vec3<f32>, far: vec3<f32>) -> vec2<f32> {
    var light = 0.0;
    var wavering = 0.0;
    for (var i = 0u; i < gem.fire_count; i++) {
        let fire = gem.fires[i];
        // Its own fire is behind it.
        if distance(fire.xy, middle) < 0.1 {
            continue;
        }
        let to = fire.xy - at;
        let fade = saturate(1.0 - length(to) / FIRELIGHT_REACH);
        if fade <= 0.0 {
            continue;
        }
        // From a little in front of the board, or the faces of the gems would stay dark.
        let toward = normalize(vec3<f32>(to, 0.9));
        let shine = 0.45 * saturate(dot(near, toward))
            + 1.3 * pow(saturate(dot(near, toward)), 10.0)
            // The far side, seen through the gem, catches it as well.
            + 0.7 * pow(saturate(dot(far, -toward)), 4.0);
        let shimmer = 1.0 + 0.45 * waver(near + far, fire.w);
        light += fire.z * flicker(fire.w) * fade * fade * shine * shimmer;
        wavering += fire.z * fade * waver(near + far, fire.w);
    }
    return vec2<f32>(light * FIRELIGHT, wavering);
}

/// The brightness and phase of the gem's own fire. The brightness is 0 if it has none.
fn own_fire(middle: vec2<f32>) -> vec2<f32> {
    for (var i = 0u; i < gem.fire_count; i++) {
        if distance(gem.fires[i].xy, middle) < 0.1 {
            return gem.fires[i].zw;
        }
    }
    return vec2<f32>(0.0);
}

fn shade(
    p: vec3<f32>,
    normal: vec3<f32>,
    turn: mat3x3<f32>,
    glow: f32,
    world: vec2<f32>,
    middle: vec2<f32>,
) -> vec3<f32> {
    let eye = turned_back(vec3<f32>(0.0, 0.0, EYE), turn);
    let ray = normalize(p - eye);
    // Bent slightly, so that a facet is not one flat colour.
    let near = normalize(turned(normal, turn) + gem.bend * turned(p, turn));
    let far = turned(exit_normal(p, refract(ray, normal, gem.refraction)), turn);

    var light = gem.base + 0.15 * glow;
    var highlights = 0.0;
    for (var i = 0u; i < 3u; i++) {
        highlights += lit(far, gem.behind[i]);
    }
    for (var i = 0u; i < 4u; i++) {
        highlights += lit(near, gem.front[i]);
    }
    let own = own_fire(middle);
    let others = firelight(world / HALF_CELL, middle, near, far);
    let wavering = own.x * waver(near + far, own.y) + 0.8 * others.y;
    light += highlights * max(1.0 + SHIMMER * wavering, 0.3) + 0.35 * others.x;
    var color = mix(gem.dark.rgb, gem.mid.rgb, saturate(light));
    color = mix(color, gem.pale.rgb, saturate(light - 1.0));
    // Partly in the colour of the gem, so that it is not simply painted orange.
    let warm = vec3<f32>(1.0, 0.42, 0.10);
    color += warm * (0.35 + 0.9 * color) * others.x;

    let rim = smoothstep(0.0, 1.0, (gem.rim_start - dot(normal, -ray)) / gem.rim_width);
    return mix(color, gem.rim.rgb, rim);
}

/// A star with four points and a bright middle. `at` runs from -1 to 1.
fn sparkle(at: vec2<f32>) -> f32 {
    let star = saturate(1.0 - sqrt(abs(at.x)) - sqrt(abs(at.y)));
    return saturate(2.5 * star + exp(-30.0 * dot(at, at)));
}

@fragment
fn fragment(in: Varyings) -> @location(0) vec4<f32> {
    if in.world.y > gem.top {
        discard;
    }
    var color: vec4<f32>;
    if in.layer > 2.5 {
        // Its strength is in the glow.
        let strength = sparkle(in.local.xy) * in.glow * in.alpha;
        color = vec4<f32>(mix(gem.pale.rgb, vec3<f32>(1.0), 0.7), strength);
    } else if in.layer > 1.5 {
        // Several of these overlap, which softens the edge.
        color = vec4<f32>(0.0, 0.0, 0.0, 0.20 * in.alpha);
    } else if in.layer > 0.5 {
        color = vec4<f32>(gem.dark.rgb * 0.25, 0.85 * in.alpha);
    } else {
        let turn = mat3x3<f32>(in.turn_x, in.turn_y, cross(in.turn_x, in.turn_y));
        color = vec4<f32>(shade(in.local, normalize(in.normal), turn, in.glow, in.world, in.middle), in.alpha);
    }
@if(TONEMAP_IN_SHADER)
    color = tonemapping::tone_mapping(color, view.color_grading);
@if(SRGB_OUTPUT)
    color = vec4(linear_to_srgb(color.rgb), color.a);
@if(OKLAB_OUTPUT)
    color = vec4(linear_rgb_to_oklab(color.rgb), color.a);
    return color;
}
