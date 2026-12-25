// The making of a lightning gem: bolts strike it from all around, and it is charged with a flash. A
// jagged ring bursts off it, bolts shoot out and tear away from it, and rays of light stream from it, as
// from a new flame gem. What stays is the lightning
// around the gem, of lightning.wesl, which this looks like.
//
// Space: 1 unit is a cell, with the middle of the gem at 0. Nothing may reach the edge of the
// quad, HALF_SIZE in charge.rs.

import bevy_sprite_render::mesh2d::vertex_input::Vertex;
import openjeweled::graphics::material::bolt::{CORE, line_light, live_ring, radial_bolt, slow_ring, tinted};
import openjeweled::graphics::material::common::{hash, to_output};
import openjeweled::graphics::effects::specials::burst::{TAU, Varyings, burst_vertex, corona};

/// The colour of the glow, linear.
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> tint: vec4<f32>;

/// When the gem is charged, as a part of the whole.
const CHARGED: f32 = 0.2;
const BOLTS_IN: i32 = 7;
const BOLTS_OUT: i32 = 11;
/// How far the bolts and the ring get.
const FAR: f32 = 1.5;
const RING: f32 = 1.25;
const RING_CORNERS: i32 = 26;
/// How much the corners of all of them move in the whole time.
const WRITHE: f32 = 7.0;
/// Half the thickness of a bolt.
const WIDTH: f32 = 0.017;
/// Radius of the gem, about.
const GEM: f32 = 0.42;
/// Nothing is drawn farther from the middle than this.
const LIMIT: f32 = 1.75;

@vertex
fn vertex(vertex: Vertex) -> Varyings {
    return burst_vertex(vertex, vertex.instance_index);
}

/// Bolts that strike the gem from outside. `gather` runs from 0 to 1.
fn bolts_in(turn: f32, r: f32, time: f32, gather: f32, seed: i32) -> vec2<f32> {
    let one = vec2<i32>(i32(floor(turn * f32(BOLTS_IN))) % BOLTS_IN, seed);
    // One after another, but all are there at the end.
    let late = 0.55 * hash(one);
    let way = saturate((gather - late) / 0.4);
    let start = mix(1.0, FAR, hash(one + vec2<i32>(0, 300)));
    let tip = mix(start, 0.25, way);
    if way <= 0.0 || r < tip || r > start {
        return vec2<f32>(0.0);
    }
    let bolt = radial_bolt(turn, r, TAU * r, BOLTS_IN, 0.42, 4.5, time, seed);
    // Thin where it comes from.
    let width = WIDTH * mix(1.5, 0.3, (r - 0.25) / (start - 0.25));
    return line_light(bolt.x, bolt.y, width) * bolt.z * (1.0 - smoothstep(0.75 * start, start, r));
}

/// Bolts that shoot out. `after` runs from 0 to 1.
fn bolts_out(turn: f32, r: f32, time: f32, after: f32, seed: i32) -> vec2<f32> {
    let one = vec2<i32>(i32(floor(turn * f32(BOLTS_OUT))) % BOLTS_OUT, seed);
    let far = mix(0.75, FAR, hash(one));
    // The tip is quick, and the foot lets go of the gem a little later.
    let left = 1.0 - after;
    let tip = mix(GEM, far, 1.0 - pow(left, 6.0));
    let foot = mix(0.8 * GEM, far, smoothstep(0.12, 0.75, after));
    if after >= 0.8 || r < foot || r > tip {
        return vec2<f32>(0.0);
    }
    let bolt = radial_bolt(turn, r, TAU * r, BOLTS_OUT, 0.34, 5.0, time, seed);
    let along = (r - foot) / max(tip - foot, 0.001);
    let width = WIDTH * mix(1.6, 0.3, along) * mix(0.4, 1.0, left);
    return line_light(bolt.x, bolt.y, width) * bolt.z * (1.0 - smoothstep(0.35, 0.8, after))
        * smoothstep(0.0, 0.3, along) * (1.0 - smoothstep(0.85, 1.0, along));
}

/// The ring that bursts off the gem, of two strands.
fn ring(turn: f32, r: f32, time: f32, after: f32, seed: i32) -> vec2<f32> {
    let left = 1.0 - after;
    let grown = 1.0 - left * left * left;
    let width = WIDTH * (0.35 + 1.2 * left);
    let stray = 0.16 + 0.24 * grown;
    // Beyond this, the light of a strand is too faint to see, however far it strays.
    let reach = 0.5 * stray + 31.0 * width;
    var light = vec2<f32>(0.0);
    for (var i = 0; i < 2; i++) {
        let key = seed + 31 * i;
        let middle = mix(GEM, RING * (1.0 - 0.13 * f32(i)), grown);
        if abs(r - middle) > reach {
            continue;
        }
        let line = live_ring(turn, RING_CORNERS + 8 * i, time, key);
        let radius = middle + stray * line.x;
        let away = abs(r - radius);
        let beside = away / sqrt(1.0 + pow(stray * line.y / (TAU * max(r, 0.1)), 2.0));
        // It breaks up as it grows.
        let place = slow_ring(turn, 7, 0.4 * time, key + 3);
        let strength = saturate(1.0 + 1.6 * place - 1.5 * after) * left;
        light = max(light, line_light(beside, away, width) * strength);
    }
    return light * smoothstep(0.0, 0.04, after);
}

@fragment
fn fragment(in: Varyings) -> @location(0) vec4<f32> {
    let p = in.local;
    let r = length(p);
    if r >= LIMIT {
        return vec4<f32>(0.0);
    }
    let gather = min(in.progress / CHARGED, 1.0);
    let after = max((in.progress - CHARGED) / (1.0 - CHARGED), 0.0);
    let seed = i32(in.seed) * 40;
    let time = WRITHE * in.progress;
    let turn = fract(atan2(p.y, p.x) / TAU + 0.5);

    var light: vec2<f32>;
    if after <= 0.0 {
        light = bolts_in(turn, r, time, gather, seed);
    } else {
        light = max(ring(turn, r, time, after, seed + 500), bolts_out(turn, r, time, after, seed + 900));
    }
    // It lights up as it is charged. The last of the light is in the colour of the gem.
    let charge = gather * gather * gather;
    let flash = charge * exp(-8.0 * after);
    let shine = charge * exp(-3.5 * after) * (1.0 - smoothstep(0.6, 1.0, after));
    var color = tinted(light.x, 0.8 * light.y, tint.rgb);
    color += vec4<f32>(tint.rgb * 0.75 * shine * exp(-2.6 * r * r), 0.0);
    color += vec4<f32>(CORE * 1.2 * exp(-8.0 * r * r) * flash, 0.0);
    if after > 0.0 {
        let shift = vec2<f32>(in.seed, in.seed * 0.7);
        let inner = mix(tint.rgb, vec3<f32>(1.0), 0.45);
        color += corona(r, p / max(r, 0.001), after, shift, tint.rgb, inner);
    }
    return to_output(color * (1.0 - smoothstep(1.45, LIMIT, r)));
}
