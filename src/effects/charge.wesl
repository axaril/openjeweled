// The making of a lightning gem: bolts strike it from all around until it is charged, with a
// flash. Then a jagged ring comes off it, and bolts shoot out.
//
// Space: 1 unit is a cell, with the middle of the gem at 0. Nothing may reach the edge of the
// quad, HALF_SIZE in charge.rs.

import bevy_sprite_render::mesh2d::vertex_input::Vertex;
import jewels::bolt::{CORE, HALO, bolt, dim, electric};
import jewels::common::{hash, to_output};
import jewels::effects::burst::{TAU, Varyings, burst_vertex};

/// When the gem is charged, as a part of the whole.
const CHARGED: f32 = 0.35;
/// How often the bolts take another shape.
const SHAPES: f32 = 14.0;
const BOLTS_IN: i32 = 7;
const BOLTS_OUT: i32 = 9;
/// How far the ring gets.
const RING: f32 = 1.2;
const RING_CORNERS: i32 = 22;
const WIDTH: f32 = 0.028;

@vertex
fn vertex(vertex: Vertex) -> Varyings {
    return burst_vertex(vertex);
}

/// Bolts that strike the gem from outside, closer by as `gather` runs from 0 to 1.
fn bolts_in(p: vec2<f32>, gather: f32, shape: i32) -> vec4<f32> {
    var light = vec4<f32>(0.0);
    for (var i = 0; i < BOLTS_IN; i++) {
        let one = vec2<i32>(i, shape);
        let angle = (f32(i) + hash(one)) / f32(BOLTS_IN) * TAU;
        let out = vec2<f32>(cos(angle), sin(angle));
        let far = mix(1.5, 0.75, gather) * (0.75 + 0.25 * hash(one + vec2<i32>(0, 300)));
        let arc = bolt(p, out * far, out * 0.2, 0.4, 0.0, shape + 17 * i);
        light = max(light, electric(arc.x, WIDTH * (0.3 + 0.7 * arc.y)));
    }
    return dim(light, smoothstep(0.0, 0.25, gather));
}

/// Bolts that shoot out. `after` runs from 0 to 1.
fn bolts_out(p: vec2<f32>, after: f32, shape: i32) -> vec4<f32> {
    var light = vec4<f32>(0.0);
    for (var i = 0; i < BOLTS_OUT; i++) {
        let one = vec2<i32>(i, shape + 50);
        let angle = (f32(i) + hash(one)) / f32(BOLTS_OUT) * TAU;
        let out = vec2<f32>(cos(angle), sin(angle));
        let far = 0.7 + 0.7 * hash(one + vec2<i32>(0, 300));
        let arc = bolt(p, out * 0.35, out * far, 0.35, 0.0, shape + 17 * i);
        light = max(light, electric(arc.x, WIDTH * (1.0 - 0.8 * arc.y)));
    }
    return dim(light, 1.0 - smoothstep(0.1, 0.6, after));
}

/// How far the ring is off its middle line, -0.5 to 0.5, with `count` corners. `turn` goes
/// round it from 0 to 1.
fn jagged(turn: f32, count: i32, shape: i32) -> f32 {
    let at = turn * f32(count);
    let index = i32(floor(at));
    // It has to meet itself.
    let a = hash(vec2<i32>(index % count, shape));
    let b = hash(vec2<i32>((index + 1) % count, shape));
    return mix(a, b, fract(at)) - 0.5;
}

fn ring(p: vec2<f32>, after: f32, shape: i32) -> vec4<f32> {
    let turn = atan2(p.y, p.x) / TAU + 0.5;
    let off = 0.24 * jagged(turn, RING_CORNERS, shape + 90)
        + 0.12 * jagged(turn, 3 * RING_CORNERS, shape + 91);
    let left = 1.0 - after;
    let radius = mix(0.4, RING, 1.0 - left * left * left) + off;
    let light = electric(abs(length(p) - radius), 0.028 * left + 0.006);
    return dim(light, left * smoothstep(0.0, 0.08, after));
}

@fragment
fn fragment(in: Varyings) -> @location(0) vec4<f32> {
    let p = in.local;
    let r = length(p);
    let gather = min(in.progress / CHARGED, 1.0);
    let after = max((in.progress - CHARGED) / (1.0 - CHARGED), 0.0);
    let shape = i32(in.seed) * 40 + i32(floor(in.progress * SHAPES)) * 1009;

    var light: vec4<f32>;
    if after <= 0.0 {
        light = bolts_in(p, gather, shape);
    } else {
        light = max(bolts_out(p, after, shape), ring(p, after, shape));
    }
    // It lights up as it is charged.
    let flash = gather * gather * gather * (1.0 - smoothstep(0.0, 0.5, after));
    light += vec4<f32>(CORE * 1.1 * exp(-9.0 * r * r) + HALO * 0.7 * exp(-3.2 * r * r), 0.0) * flash;
    return to_output(light * (1.0 - smoothstep(1.5, 1.75, r)));
}
