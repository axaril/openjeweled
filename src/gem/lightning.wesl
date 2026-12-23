// The lightning that leaps out of a lightning gem: forked bolts that shoot from its face past
// its edge, arcs that jump from one place on the edge to another, and a faint glow. The arcs
// that crawl over the gem itself are in gem.wesl. This is drawn in front of the gem.
//
// Space: as in gem.wesl, 1 unit is half a cell.

import bevy_sprite_render::mesh2d::{vertex_input::Vertex, view_bindings::globals};
import jewels::bolt::{HALO, bolt, crackle, dim, electric};
import jewels::common::{hash, to_output};
import jewels::gem::aura::{Varyings, aura_vertex, edge, edge_distance, from_gem};

/// How many bolts there are at most, and how often each strikes, per second.
const BOLTS: i32 = 6;
const RATE: f32 = 3.6;
/// How far they reach past the edge of the gem.
const SHORTEST: f32 = 0.16;
const LONGEST: f32 = 0.50;
/// Nothing is drawn farther from the middle than this, as the quad ends there.
const LIMIT: f32 = 1.38;
const WIDTH: f32 = 0.026;
/// How many arcs run along the edge.
const JUMPS: i32 = 2;
const TAU: f32 = 6.2831853;

@vertex
fn vertex(vertex: Vertex) -> Varyings {
    return aura_vertex(vertex);
}

fn way(angle: f32) -> vec2<f32> {
    return vec2<f32>(cos(angle), sin(angle));
}

/// How brightly a bolt burns. `age` runs from 0 to 1. Dark for part of the time.
fn burning(age: f32) -> f32 {
    return 1.0 - smoothstep(0.30, 0.62, age);
}

/// A bolt out of the gem, with a branch.
fn leap(p: vec2<f32>, key: i32) -> vec4<f32> {
    let beat = globals.time * RATE + 5.0 * hash(vec2<i32>(key, 3));
    let strength = burning(fract(beat));
    if strength <= 0.0 {
        return vec4<f32>(0.0);
    }
    let one = vec2<i32>(i32(floor(beat)), key);
    let angle = TAU * hash(one);
    let out = way(angle);
    let rim = edge_distance(out);
    let reach = mix(SHORTEST, LONGEST, hash(one + vec2<i32>(0, 11000)));
    let lean = 0.5 * (hash(one + vec2<i32>(0, 17000)) - 0.5);
    let start = out * rim * 0.62;
    let end = way(angle + lean) * min(rim + reach, LIMIT - 0.06);
    // It takes a new shape a few times while it lasts.
    let shape = key + 13 * one.x + 1000 * i32(floor(fract(beat) * 6.0));

    let trunk = bolt(p, start, end, 0.26, 0.0, shape);
    var light = electric(trunk.x, WIDTH * (1.0 - 0.7 * trunk.y));
    let fork = mix(start, end, 0.55);
    let side = select(-1.0, 1.0, lean < 0.0);
    let tip = fork + way(angle + 0.9 * side) * reach * 0.6;
    let branch = bolt(p, fork, tip, 0.16, 0.0, shape + 77);
    light = max(light, electric(branch.x, 0.6 * WIDTH * (1.0 - 0.7 * branch.y)));
    return dim(light, strength);
}

/// An arc from one place on the edge to another, bulging outwards.
fn jump(p: vec2<f32>, key: i32) -> vec4<f32> {
    let beat = globals.time * RATE * 0.7 + 5.0 * hash(vec2<i32>(key, 3));
    let strength = burning(fract(beat));
    if strength <= 0.0 {
        return vec4<f32>(0.0);
    }
    let one = vec2<i32>(i32(floor(beat)), key);
    let start = TAU * hash(one);
    let across = 0.6 + 0.6 * hash(one + vec2<i32>(0, 11000));
    let a = way(start + across) * edge_distance(way(start + across)) * 0.97;
    let b = way(start) * edge_distance(way(start)) * 0.97;
    let shape = key + 13 * one.x + 1000 * i32(floor(fract(beat) * 6.0));
    // Going clockwise, outwards is to the left.
    let arc = bolt(p, a, b, 0.2, 0.12 + 0.22 * across, shape);
    return dim(electric(arc.x, 0.75 * WIDTH), strength);
}

@fragment
fn fragment(in: Varyings) -> @location(0) vec4<f32> {
    if in.world_y > edge.top {
        discard;
    }
    let p = in.local;
    let gem = i32(in.gem % 9973u) * 64;
    var light = vec4<f32>(0.0);
    for (var i = 0; i < BOLTS; i++) {
        light = max(light, leap(p, gem + i));
    }
    for (var i = 0; i < JUMPS; i++) {
        light = max(light, jump(p, gem + 32 + i));
    }
    let away = length(from_gem(p));
    let glow = 0.55 * crackle(globals.time, (f32(in.gem) * 7.31) % TAU)
        * exp(-8.0 * away) * smoothstep(0.0, 0.03, away);
    light += vec4<f32>(HALO * glow, 0.0) * (1.0 - light.a);
    return to_output(light * (1.0 - smoothstep(LIMIT - 0.12, LIMIT, max(abs(p.x), abs(p.y)))));
}
