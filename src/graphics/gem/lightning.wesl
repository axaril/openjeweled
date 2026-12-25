// The lightning around a lightning gem: a white-hot band along its edge, jagged arcs over it, and a glow in the
// colour of the gem. The lightning on the face of the gem is in gem.wesl. This is drawn in front of the gem.
//
// Both feet of an arc are on the edge, and some arcs creep along it. It jolts out to its full height at once, twitches there for a moment, and
// collapses back onto the edge. Each does so at moments of its own: if all around the gem moved together, it would
// look like waves that spread from it. Here and there all arcs stay low, and those places wander.
//
// Space: as in gem.wesl, 1 unit is half a cell.

import bevy_sprite_render::mesh2d::{vertex_input::Vertex, view_bindings::globals};
import openjeweled::graphics::material::bolt::{crackle, line_light, live_arc, live_ring, slow_ring, tinted};
import openjeweled::graphics::material::common::{hash, to_output};
import openjeweled::graphics::gem::aura::{Varyings, aura_vertex_within, edge, from_edge};

/// The colour of the glow, linear.
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var<uniform> tint: vec4<f32>;

/// How many layers of arcs there are, how many arcs the first has around the gem, and how many more each of
/// the others.
const LAYERS: i32 = 6;
const ARCS: i32 = 4;
const MORE_ARCS: i32 = 1;
/// How many times per second each strikes, about, and how high the highest are.
const STRIKES: f32 = 3;
const HIGHEST: f32 = 0.3;
/// How many of the layers have arcs that travel along the edge, and how often those strike, compared to the
/// others. They need the time.
const TRAVELLERS: i32 = 2;
const TRAVEL_RATE: f32 = 0.5;
/// When an arc is all the way out, when it starts to collapse, and when it is gone, as parts of the time
/// until the next.
const OUT: f32 = 0.02;
const COLLAPSE: f32 = 0.3;
const GONE: f32 = 0.4;
/// How much the arcs lean over to one side.
const LEAN: f32 = 0.045;
/// How often each corner twitches, per second.
const WRITHE: f32 = 20.0;
/// Half the thickness of a line, and how much that varies along a layer: it is halved or doubled for each
/// 1 of this, at most, from the thinnest to the thickest place.
const WIDTH: f32 = 0.020;
const WEIGHT: f32 = 2.6;
/// How much is left of the arcs where they stay low: of their height, and of their light.
const THIN_STRAY: f32 = 0.35;
const THIN_LIGHT: f32 = 0.55;
/// How far the white-hot band along the edge reaches, and how uneven that is.
const BAND: f32 = 0.065;
const BAND_UNEVEN: f32 = 0.12;
/// How bright it is.
const BAND_LIGHT: f32 = 0.92;
/// How bright the glow is, around the gem and around each arc.
const GLOW: f32 = 0.26;
const HALO: f32 = 0.70;
/// Nothing is drawn farther from the edge than this, outside and on the gem.
const REACH: f32 = 0.4;
const INSIDE: f32 = 0.16;
const TAU: f32 = 6.2831853;

@vertex
fn vertex(vertex: Vertex) -> Varyings {
    return aura_vertex_within(vertex, vertex.instance_index, REACH);
}

/// How high the arcs may get here, from 0 where they stay low to 1. There are always about three low places.
fn fullness(turn: f32, gem: i32) -> f32 {
    let wave = cos(TAU * (3.0 * turn + 0.15 * globals.time + hash(vec2<i32>(gem, 5))));
    return smoothstep(-0.30, 0.12, slow_ring(turn, 7, 1.3 * globals.time, gem + 307) + 0.22 * wave);
}

/// How far along a foot is that travels, 0 to 1. It goes in jerks, and hardly stops between them.
fn creep(way: f32, chance: f32) -> f32 {
    let steps = 2.0 + 2.0 * chance;
    let at = saturate(way) * steps;
    let jerky = min((floor(at) + smoothstep(0.25, 0.75, fract(at))) / steps, 1.0);
    return mix(saturate(way), jerky, 0.7);
}

/// Where the two feet of an arc are, from 0 to 1 in its part of the edge. They are in other places for each
/// strike, `one`. `way` goes from 0 to 1 until it is gone.
fn feet(one: vec2<i32>, way: f32, travels: bool) -> vec2<f32> {
    let a = hash(one);
    let b = hash(one + vec2<i32>(0, 11000));
    if !travels {
        let foot = 0.35 * a;
        return vec2<f32>(foot, foot + mix(0.65, 1.0, b) * (1.0 - foot));
    }
    let wide = mix(0.36, 0.52, b);
    // Some go farther than others. The foot in front goes first, and the other catches up.
    let far = (1.0 - wide) * mix(0.45, 1.0, a);
    let front = wide + far * creep(1.4 * way, b);
    let back = far * creep(1.4 * way - 0.4, a);
    // Either way around the gem.
    return select(vec2<f32>(back, front), vec2<f32>(1.0 - front, 1.0 - back), hash(one + vec2<i32>(0, 31000)) < 0.5);
}

/// The arcs. `full` is how high they may get here, `off` is how far this is from the edge, and `turn` goes
/// round the gem from 0 to 1.
fn arcs(off: f32, turn: f32, around: f32, full: f32, gem: i32) -> vec2<f32> {
    var light = vec2<f32>(0.0);
    for (var i = 0; i < LAYERS; i++) {
        let count = ARCS + i * MORE_ARCS;
        // Leaning, and not evenly spaced.
        let wave = TAU * (3.0 * turn + 0.37 * f32(i));
        let place = fract(turn + 0.31 * f32(i) + 0.022 * sin(wave) + LEAN * max(off, 0.0) * sin(wave * 2.0 + 1.0) + 1.0);
        let at = place * f32(count);
        let key = gem + 7 * i + 1009 * (i32(at) % count);
        let travels = i < TRAVELLERS;
        let beat = globals.time * STRIKES * select(1.0, TRAVEL_RATE, travels) * mix(0.75, 1.3, hash(vec2<i32>(key, 4))) + 61.0 * hash(vec2<i32>(key, 3));
        let age = fract(beat);
        let one = vec2<i32>(i32(floor(beat)) % 5000, key);
        let seed = key + 2003 * one.x;

        let foot = feet(one, age / GONE, travels);
        let wide = foot.y - foot.x;
        let x = (fract(at) - foot.x) / wide;
        var line = vec2<f32>(0.0);
        var strength = THIN_LIGHT;
        if x > 0.0 && x < 1.0 {
            // It falls ever faster.
            let fall = saturate((age - COLLAPSE) / (GONE - COLLAPSE));
            let out = smoothstep(0.0, select(OUT, OUT * TRAVEL_RATE, travels), age) * (1.0 - fall * fall);
            let chance = hash(one + vec2<i32>(0, 23000));
            let height = HIGHEST * mix(select(0.25, 0.55, travels), 1.0, chance) * out * mix(THIN_STRAY, 1.0, full);
            line = height * live_arc(x, 3 + (one.x + i) % 3, WRITHE * globals.time, seed);
            line.y *= f32(count) / wide;
            // Brightest as it strikes.
            let flash = exp(-9.0 * age);
            strength = mix(strength, mix(0.85, 1.0, flash) * mix(THIN_LIGHT, 1.0, full), smoothstep(0.0, 0.12, min(x, 1.0 - x)));
        }
        let away = abs(off - 0.03 - line.x);
        let beside = away / sqrt(1.0 + pow(line.y / around, 2.0));
        // Heavier in some places than in others.
        let weight = WEIGHT * slow_ring(turn, 8, 1.6 * globals.time, gem + 7 * i + 3);
        let core = line_light(beside, away, WIDTH * exp2(weight)).x;
        // The halo is equally wide everywhere, or it would not fit.
        light = max(light, vec2<f32>(core, line_light(beside, away, WIDTH).y) * strength);
    }
    return light;
}

/// The white-hot band along the edge: how bright its core is, and the halo around it.
fn band(off: f32, turn: f32, gem: i32) -> vec2<f32> {
    let line = live_ring(turn, 19, 0.5 * WRITHE * globals.time, gem + 131).x;
    let reach = max(BAND + BAND_UNEVEN * line, 0.02) * (0.85 + 0.3 * crackle(globals.time, f32(gem) * 0.13));
    // White hot, but in the colour of the gem towards its ragged rim. It only just touches the gem.
    let core = (1.0 - 0.55 * smoothstep(0.35 * reach, reach, off))
        * (1.0 - smoothstep(reach - 0.02, reach + 0.03, off)) * smoothstep(-0.025, 0.01, off);
    return BAND_LIGHT * vec2<f32>(core, 0.8 * exp(-max(off - reach, 0.0) * 18.0) * smoothstep(-0.08, 0.0, off));
}

@fragment
fn fragment(in: Varyings) -> @location(0) vec4<f32> {
    let p = in.local;
    if in.world_y > edge.top {
        discard;
    }
    let off = from_edge(p).z;
    if off >= REACH || off <= -INSIDE {
        discard;
    }
    let gem = i32(in.gem % 9973u) * 64;
    let from_middle = p - edge.middle;
    let turn = fract(atan2(from_middle.y, from_middle.x) / TAU + 0.5);
    // The way around the gem at this distance.
    let around = TAU * length(from_middle);

    let light = max(arcs(off, turn, around, fullness(turn, gem), gem), band(off, turn, gem));
    let glow = GLOW * (0.55 + 0.45 * crackle(globals.time, f32(in.gem) * 7.31)) * exp(-8.0 * max(off, 0.0))
        * smoothstep(-0.10, 0.0, off);
    let fade = smoothstep(-INSIDE, -0.4 * INSIDE, off) * (1.0 - smoothstep(0.6 * REACH, REACH, off));
    return to_output(tinted(light.x * fade, (glow + HALO * light.y) * fade, tint.rgb));
}
