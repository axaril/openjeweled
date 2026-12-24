// The fire around a flame gem: a soft fringe of flames along the whole outline of the gem, that leans
// upwards. Wisps of it and small embers drift over the edge of the gem. It is drawn in front, to hide the
// dark outline and the shadow of the gem.
//
// Space: as in gem.wesl, 1 unit is half a cell.

import bevy_sprite_render::mesh2d::{vertex_input::Vertex, view_bindings::globals};
import openjeweled::common::{flicker, hash, noise, to_output};
import openjeweled::gem::aura::{aura_vertex_within, edge, from_edge};

/// How far the longest flames reach from the gem, at the bottom, at the sides and at the top.
const REACH_DOWN: f32 = 0.14;
const REACH: f32 = 0.19;
const REACH_UP: f32 = 0.33;
/// How ragged the flames are: 0 is an even band.
const RAGGED: f32 = 1.4;
/// How fast they rise.
const SPEED: f32 = 0.65;
/// How far wisps reach over the gem.
const OVERLAP: f32 = 0.17;
/// How far embers do.
const INSIDE: f32 = 1.6 * OVERLAP;
/// How many embers there are in a unit, about, and the part of them that is lit.
const EMBERS: f32 = 4.2;
const LIT: f32 = 0.42;
/// How far the glow reaches. More than the flames, so there is nothing to draw beyond it.
const GLOW_REACH: f32 = 0.38;

struct FlameVaryings {
    @builtin(position) position: vec4<f32>,
    @location(0) local: vec2<f32>,
    @location(1) world_y: f32,
    /// Keeps neighbouring flames from moving in step. The same phase as `light` in gem.rs.
    @location(2) @interpolate(flat) seed: f32,
    /// Closer to the middle of the gem than this, squared, there is nothing to draw.
    @location(3) @interpolate(flat) clear: f32,
    /// How bright the glow is.
    @location(4) @interpolate(flat) glow: f32,
}

@vertex
fn vertex(vertex: Vertex) -> FlameVaryings {
    let aura = aura_vertex_within(vertex, vertex.instance_index, GLOW_REACH);
    let clear = max(-from_edge(edge.middle).z - INSIDE, 0.0);
    var out: FlameVaryings;
    out.position = aura.position;
    out.local = aura.local;
    out.world_y = aura.world_y;
    out.seed = f32(aura.gem) * 7.31;
    out.clear = clear * clear;
    out.glow = 0.38 * flicker(globals.time, out.seed);
    return out;
}

/// Noise that rises, the finer parts faster. 0 to 1, mostly near the middle.
fn turbulence(p: vec2<f32>, time: f32) -> f32 {
    // Bent sideways, so that the tongues curl.
    let q = p + vec2<f32>(0.045 * sin(7.0 * p.y - 6.0 * time + 3.0 * p.x), 0.0);
    return 0.56 * noise(q * vec2<f32>(5.0, 3.4) - vec2<f32>(0.0, 5.0 * time))
        + 0.44 * noise(q * vec2<f32>(11.5, 7.5) - vec2<f32>(3.0, 11.5 * time));
}

/// The colour of the flames, from the tips to the edge of the gem.
fn fire(heat: f32) -> vec3<f32> {
    var color = mix(vec3<f32>(0.75, 0.07, 0.0), vec3<f32>(1.0, 0.27, 0.01), smoothstep(0.0, 0.25, heat));
    color = mix(color, vec3<f32>(1.0, 0.62, 0.07), smoothstep(0.25, 0.65, heat));
    return mix(color, vec3<f32>(1.0, 0.88, 0.36), smoothstep(0.65, 1.2, heat));
}

/// Small soft embers that rise, sway and go out.
fn embers(p: vec2<f32>, time: f32, seed: f32) -> f32 {
    var q = p * EMBERS;
    q.x += 0.35 * sin(1.7 * time + 1.3 * q.y);
    q.y -= 1.9 * time;
    let cell = vec2<i32>(floor(q));
    let one = cell + vec2<i32>(i32(seed) * 13, 0);
    let chance = hash(one);
    if chance > LIT {
        return 0.0;
    }
    // Far enough from the sides of its cell not to be cut off.
    let size = 0.14 + 0.14 * hash(one + vec2<i32>(0, 517));
    let at = mix(vec2<f32>(size), vec2<f32>(1.0 - size),
        vec2<f32>(hash(one + vec2<i32>(211, 0)), hash(one + vec2<i32>(307, 91))));
    let d = length(q - vec2<f32>(cell) - at) / size;
    let twinkle = 0.5 + 0.5 * sin(5.0 * time + 40.0 * chance);
    return pow(max(1.0 - d, 0.0), 1.3) * twinkle;
}

@fragment
fn fragment(in: FlameVaryings) -> @location(0) vec4<f32> {
    let p = in.local;
    let from_middle = p - edge.middle;
    // Before anything slow.
    if in.world_y > edge.top || dot(from_middle, from_middle) < in.clear {
        discard;
    }
    let time = globals.time;
    let seed = in.seed;
    let away = from_edge(p);
    let distance = away.z;
    if distance >= GLOW_REACH || distance <= -INSIDE {
        discard;
    }
    let up = away.y / max(distance, 0.001);
    let reach = mix(REACH, select(REACH_DOWN, REACH_UP, up > 0.0), up * up);
    // 1 at the edge of the gem, 0 where the longest flames end, outside or on the gem.
    let left = 1.0 - select(-distance / OVERLAP, distance / reach, distance > 0.0);
    var flames = vec4<f32>(0.0);
    // The noise is the slowest part, and most of the area is only glow.
    if left > 0.0 {
        let rough = turbulence(p + vec2<f32>(seed % 97.0, 0.0), SPEED * time);
        // Uneven even at the edge. Only here and there do the flames lick over it.
        let over_gem = 1.0 - smoothstep(-0.05, 0.03, distance);
        let heat = 0.85 * left + (rough - 0.55) * RAGGED * mix(1.0, 1.6, over_gem) - 0.38 * over_gem;
        let body = smoothstep(0.0, 0.7, heat) * smoothstep(0.0, 0.5, left);
        flames = vec4<f32>(fire(heat), 1.0) * body;
    }
    let glow = in.glow * exp(-max(distance, 0.0) * 8.0)
        * (1.0 - smoothstep(0.05, GLOW_REACH, distance))
        * smoothstep(-0.7 * OVERLAP, 0.0, distance);
    // Mostly close to the edge, on both sides of it.
    let ember = embers(p, time, seed)
        * smoothstep(-INSIDE, -0.5 * OVERLAP, distance)
        * (1.0 - smoothstep(0.4 * GLOW_REACH, 0.9 * GLOW_REACH, distance));

    // Premultiplied: the glow and the embers add light, and the flames cover what is behind them.
    let color = vec4<f32>(
        flames.rgb + vec3<f32>(1.0, 0.28, 0.03) * glow * (1.0 - flames.a)
            + vec3<f32>(1.0, 0.62, 0.16) * ember,
        0.85 * flames.a,
    );
    return to_output(color);
}
