// The making of a flame gem, in the same style as its explosion but the other way round:
// heat and embers are drawn in to the gem until it catches fire with a flash. Then flames
// burst straight out of it on all sides and burn out. Nothing goes round the gem, which would
// make the whole effect seem to rotate.
//
// Space: 1 unit is a cell, with the middle of the gem at 0. Nothing may reach the edge of the
// quad, HALF_SIZE in ignite.rs.

import bevy_sprite_render::mesh2d::vertex_input::Vertex;
import openjeweled::common::{hash, noise, to_output};
import openjeweled::effects::burst::{EDGE, TAU, Varyings, burst_vertex, fire, over};

/// When the gem catches fire, as a part of the whole.
const CATCH: f32 = 0.3;
/// How far the ring of flames is from the middle, at first and at the end. The tongues reach
/// farther out.
const RING_START: f32 = 0.40;
const RING_END: f32 = 0.86;
/// Length of the longest tongues.
const TONGUE: f32 = 0.5;
const EMBERS: i32 = 18;
const SPARKS: i32 = 12;

@vertex
fn vertex(vertex: Vertex) -> Varyings {
    return burst_vertex(vertex, vertex.instance_index);
}

/// A drop at `at` that points along `forward`, with a tail `tail` times as long as it is
/// wide.
fn drop(p: vec2<f32>, at: vec2<f32>, forward: vec2<f32>, size: f32, tail: f32) -> f32 {
    let along = dot(p - at, forward);
    let aside = dot(p - at, vec2<f32>(-forward.y, forward.x));
    let far = length(vec2<f32>(along * select(1.0, 1.0 / tail, along < 0.0), aside));
    return (1.0 - smoothstep(size - EDGE, size, far)) * step(EDGE * 0.5, size);
}

/// A ring of heat that closes in on the gem. `gather` runs from 0 to 1.
fn heat_ring(r: f32, gather: f32, after: f32) -> vec4<f32> {
    let radius = mix(1.1, 0.42, gather * gather);
    let across = (r - radius) / mix(0.24, 0.13, gather);
    let light = exp(-across * across) * smoothstep(0.0, 0.5, gather)
        * (1.0 - smoothstep(0.0, 0.3, after));
    return vec4<f32>(mix(vec3<f32>(0.9, 0.07, 0.01), vec3<f32>(1.0, 0.45, 0.06), light), 0.5)
        * light * 0.8;
}

/// Embers that are drawn straight in to the gem.
fn embers(p: vec2<f32>, gather: f32, seed: f32) -> vec4<f32> {
    var ember = 0.0;
    // Each stays in its own slice, so only those near this one can be seen here. They are at most 0.065
    // wide, and end 0.235 from the middle.
    let r_here = length(p);
    if r_here < 0.23 {
        return vec4<f32>(0.0);
    }
    let here = atan2(p.y, p.x) / TAU * f32(EMBERS);
    let aside = 0.12 / r_here / TAU * f32(EMBERS);
    let last = i32(floor(here + aside));
    for (var slice = i32(floor(here - aside)); slice <= last; slice++) {
        let i = (slice + EMBERS) % EMBERS;
        let one = vec2<i32>(i, i32(seed) + 11);
        let late = 0.45 * hash(one + vec2<i32>(0, 23));
        let way = saturate((gather - late) / (1.0 - late));
        let start = 1.0 + 0.5 * hash(one + vec2<i32>(41, 0));
        let r = mix(start, 0.3, way * way);
        let angle = (f32(i) + hash(one)) / f32(EMBERS) * TAU;
        let out = vec2<f32>(cos(angle), sin(angle));
        let size = (0.035 + 0.03 * hash(one + vec2<i32>(7, 7))) * smoothstep(0.0, 0.3, way) * (1.0 - smoothstep(0.85, 1.0, way));
        ember = max(ember, drop(p, out * r, -out, size, 2.0 + 3.5 * way));
    }
    return vec4<f32>(1.0, 0.62, 0.12, 1.0) * ember;
}

/// How far `p` is inside a row of `count` pointed tongues, as a part of their length: 1 at
/// the foot, below 0 outside. `d` is the distance from the foot, `angle` goes round the ring.
fn tongues(angle: f32, d: f32, count: i32, longest: f32, seed: i32) -> f32 {
    let turn = angle / TAU * f32(count);
    let whole = i32(floor(turn));
    // The angle jumps by a full turn somewhere, which must not show.
    let one = vec2<i32>(((whole % count) + count) % count, seed);
    let reach = longest * (0.45 + 0.55 * hash(one));
    let middle = 0.5 + 0.2 * (hash(one + vec2<i32>(0, 71)) - 0.5);
    let aside = abs(fract(turn) - middle) / 0.5;
    return 1.0 - max(d, 0.0) / reach - pow(aside, 1.4);
}

/// The ring of flames that comes off the gem. `after` runs from 0 to 1.
fn flame_ring(p: vec2<f32>, after: f32, seed: f32) -> vec4<f32> {
    let r = length(p);
    let way = p / max(r, 0.001);
    let shift = vec2<f32>(seed, seed * 0.7);
    let left = 1.0 - after;
    let grown = 1.0 - left * left * left;
    // Noise that travels outwards with the ring makes the tongues lick.
    let rough = noise(p / (0.35 + grown) * 5.0 + shift) - 0.5;
    let fine = noise(p / (0.35 + grown) * 12.0 - shift) - 0.5;
    // Uneven, more so as it burns out.
    let d = r - mix(RING_START, RING_END, grown) - 0.28 * after * rough;
    let angle = atan2(way.y, way.x) + 0.22 * rough;

    let longest = TONGUE * smoothstep(0.0, 0.25, after) * mix(1.0, 0.55, after);
    let big = tongues(angle, d, 13, max(longest, 0.01), i32(seed) + 3);
    let small = tongues(angle + 0.2, d, 21, max(longest * 0.55, 0.01), i32(seed) + 8);
    let outside = max(big, small);
    // The band that the tongues stand on gets thinner, and breaks up at the end.
    let band = 0.15 * left + 0.02;
    let inside = 1.0 + d / band;
    let depth = select(inside, outside + 0.12 * left, d > 0.0)
        - 1.5 * smoothstep(0.35, 1.0, after) * (0.8 + 1.2 * rough + 0.7 * fine);

    let body = smoothstep(0.0, 0.12, depth) * smoothstep(0.0, 0.06, after)
        * (1.0 - smoothstep(0.85, 1.0, after));
    let heat = 0.30 + 0.55 * saturate(depth) + 0.45 * left * left + 0.4 * rough - 0.15 * after;
    let glow = 0.45 * exp(-7.0 * abs(d)) * left * smoothstep(0.0, 0.1, after)
        * (1.0 - smoothstep(1.3, 1.7, r));
    return over(
        vec4<f32>(fire(heat), 1.0) * body,
        vec4<f32>(vec3<f32>(1.0, 0.28, 0.04) * glow, 0.0),
    );
}

/// Sparks that are thrown off as the gem catches, and rise.
fn sparks(p: vec2<f32>, after: f32, seed: f32) -> vec4<f32> {
    var spark = 0.0;
    let flown = 1.0 - pow(1.0 - after, 2.2);
    for (var i = 0; i < SPARKS; i++) {
        let one = vec2<i32>(i, i32(seed) + 29);
        let angle = (f32(i) + hash(one)) / f32(SPARKS) * TAU;
        let out = vec2<f32>(cos(angle), sin(angle));
        let far = 0.35 + (0.45 + 0.45 * hash(one + vec2<i32>(13, 0))) * flown;
        let at = out * far + vec2<f32>(0.0, 0.3 * after * after);
        let size = (0.03 + 0.03 * hash(one + vec2<i32>(0, 57))) * (1.0 - after)
            * smoothstep(0.0, 0.05, after);
        let forward = normalize(out * (1.0 - after) + vec2<f32>(0.0, 0.5 * after + 0.001));
        spark = max(spark, drop(p, at, forward, size, 1.0 + 2.5 * (1.0 - after)));
    }
    return vec4<f32>(1.0, 0.78, 0.25, 1.0) * spark;
}

/// The gem heats up, and flashes as it catches. Only adds light.
fn flash(r: f32, gather: f32, after: f32) -> vec4<f32> {
    let light = gather * gather * gather * (1.0 - smoothstep(0.0, 0.45, after));
    let core = 1.3 * exp(-9.0 * r * r);
    let halo = 0.5 * exp(-3.2 * r * r) * (1.0 - smoothstep(1.2, 1.7, r));
    return vec4<f32>(
        (vec3<f32>(1.0, 0.80, 0.45) * core + vec3<f32>(1.0, 0.40, 0.10) * halo) * light,
        0.0,
    );
}

@fragment
fn fragment(in: Varyings) -> @location(0) vec4<f32> {
    let p = in.local;
    let r = length(p);
    let gather = min(in.progress / CATCH, 1.0);
    let after = max((in.progress - CATCH) / (1.0 - CATCH), 0.0);

    // From back to front.
    var color = heat_ring(r, gather, after);
    if after <= 0.0 {
        color = over(embers(p, gather, in.seed), color);
    } else {
        // Nothing of the ring gets farther than this.
        if r < 1.7 {
            color = over(flame_ring(p, after, in.seed), color);
        }
        color = over(sparks(p, after, in.seed), color);
    }
    color += flash(r, gather, after);
    return to_output(color);
}
