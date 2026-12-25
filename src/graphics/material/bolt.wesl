// Lightning, shared by the other shaders, which import it as `openjeweled::graphics::material::bolt`.

import openjeweled::graphics::material::common::{hash, hash_pair, noise};

const CORE: vec3<f32> = vec3<f32>(0.90, 0.97, 1.0);

/// A jagged line around 0, from about -0.5 to 0.5, with corners about 1 unit apart and
/// smaller ones between. Each `seed` gives a different one.
fn zigzag(x: f32, seed: i32) -> f32 {
    return 0.62 * corners(x, seed) + 0.27 * corners(x * 2.7, seed + 101)
        + 0.11 * corners(x * 6.1, seed + 211);
}

/// The corners on either side of where `zigzag_along` last was, for each of its three sizes.
struct Corners {
    at: vec3<i32>,
    before: vec3<f32>,
    after: vec3<f32>,
}

/// None yet.
const NO_CORNERS: Corners = Corners(vec3<i32>(-0x7fffffff), vec3<f32>(0.0), vec3<f32>(0.0));

/// The same as `zigzag`, but quicker for several places in a row, as it only works out the corners that
/// it has not just used. Each `seed` needs its own `memory`, which starts as NO_CORNERS.
fn zigzag_along(memory: ptr<function, Corners>, x: f32, seed: i32) -> f32 {
    let places = vec3<f32>(x, x * 2.7, x * 6.1);
    let at = vec3<i32>(floor(places));
    if at.x != (*memory).at.x {
        let ends = hash_pair(vec2<i32>(at.x, seed));
        (*memory).before.x = ends.x;
        (*memory).after.x = ends.y;
    }
    if at.y != (*memory).at.y {
        let ends = hash_pair(vec2<i32>(at.y, seed + 101));
        (*memory).before.y = ends.x;
        (*memory).after.y = ends.y;
    }
    if at.z != (*memory).at.z {
        let ends = hash_pair(vec2<i32>(at.z, seed + 211));
        (*memory).before.z = ends.x;
        (*memory).after.z = ends.y;
    }
    (*memory).at = at;
    let heights = mix((*memory).before, (*memory).after, fract(places)) - 0.5;
    return 0.62 * heights.x + 0.27 * heights.y + 0.11 * heights.z;
}

fn corners(x: f32, seed: i32) -> f32 {
    let ends = hash_pair(vec2<i32>(i32(floor(x)), seed));
    return mix(ends.x, ends.y, fract(x)) - 0.5;
}

/// How much of the time a corner of a live line is on the move. The rest of the time it stays put, so the
/// lower this is, the more the line jerks about.
const DART: f32 = 0.16;

/// The height of a corner that keeps moving, from -0.5 to 0.5. It goes from one height to the next,
/// one per unit of `time`, at moments of its own, and takes `moving` of that time to get there.
fn live_corner(index: i32, time: f32, seed: i32, moving: f32) -> f32 {
    let beat = time + hash(vec2<i32>(index, seed));
    let now = i32(floor(beat));
    let heights = hash_pair(vec2<i32>(now, seed + 7919 * (index + 1)));
    return mix(heights.x, heights.y, smoothstep(0.0, moving, fract(beat))) - 0.5;
}

/// A jagged line around 0, from about -0.5 to 0.5, whose corners keep moving, and in y how steep it is.
/// The corners are about 1 unit apart, with smaller ones between.
fn live_line(x: f32, time: f32, seed: i32) -> vec2<f32> {
    let large = i32(floor(x));
    let small = i32(floor(2.7 * x));
    let a = vec2<f32>(live_corner(large, time, seed, DART), live_corner(small, time, seed + 101, DART));
    let b = vec2<f32>(live_corner(large + 1, time, seed, DART), live_corner(small + 1, time, seed + 101, DART));
    let heights = mix(a, b, fract(vec2<f32>(x, 2.7 * x)));
    return vec2<f32>(dot(heights, vec2<f32>(0.60, 0.40)), dot(b - a, vec2<f32>(0.60, 0.40 * 2.7)));
}

/// The same, but with `count` large corners in a ring. `turn` goes round it from 0 to 1, and it meets
/// itself there.
fn live_ring(turn: f32, count: i32, time: f32, seed: i32) -> vec2<f32> {
    let at = turn * f32(count) * vec2<f32>(1.0, 3.0);
    let index = vec2<i32>(floor(at));
    let next = (index + 1) % vec2<i32>(count, 3 * count);
    let a = vec2<f32>(live_corner(index.x, time, seed, DART), live_corner(index.y, time, seed + 101, DART));
    let b = vec2<f32>(live_corner(next.x, time, seed, DART), live_corner(next.y, time, seed + 101, DART));
    let heights = mix(a, b, fract(at));
    return vec2<f32>(
        dot(heights, vec2<f32>(0.60, 0.40)),
        dot(b - a, vec2<f32>(0.60, 0.40 * 3.0)) * f32(count),
    );
}

/// A jagged arc over a foot at each end, where `x` is 0 and 1: how high it is, up to about 1, and in y how
/// steep. It has `count` straight pieces, with smaller kinks in them. It keeps its shape, but its corners twitch.
fn live_arc(x: f32, count: i32, time: f32, seed: i32) -> vec2<f32> {
    let at = x * f32(count) * vec2<f32>(1.0, 2.0);
    let index = vec2<i32>(floor(at));
    let a = vec2<f32>(arc_corner(index.x, count, time, seed), arc_kink(index.y, 2 * count, time, seed));
    let b = vec2<f32>(arc_corner(index.x + 1, count, time, seed), arc_kink(index.y + 1, 2 * count, time, seed));
    let heights = mix(a, b, fract(at));
    return vec2<f32>(heights.x + heights.y, dot(b - a, vec2<f32>(1.0, 2.0)) * f32(count));
}

fn arc_corner(index: i32, count: i32, time: f32, seed: i32) -> f32 {
    if index <= 0 || index >= count {
        return 0.0;
    }
    let x = f32(index) / f32(count);
    let height = pow(4.0 * x * (1.0 - x), 0.7) * (0.40 + 0.60 * hash(vec2<i32>(index, seed + 401)));
    return height + 0.26 * live_corner(index, time, seed, DART);
}

fn arc_kink(index: i32, count: i32, time: f32, seed: i32) -> f32 {
    if index <= 0 || index >= count {
        return 0.0;
    }
    return 0.15 * live_corner(index, time, seed + 101, DART);
}

/// A value from -0.5 to 0.5 that differs around a ring and changes smoothly over time. It has `count`
/// corners.
fn slow_ring(turn: f32, count: i32, time: f32, seed: i32) -> f32 {
    let at = turn * f32(count);
    let index = i32(floor(at));
    return mix(live_corner(index, time, seed, 1.0), live_corner((index + 1) % count, time, seed, 1.0), fract(at));
}

/// How bright a thin line is, up to 1: its core, and the halo around it. `beside` is how far it is measured
/// across the line, and `away` measured along one axis, which has no jumps where the line has a corner.
fn line_light(beside: f32, away: f32, width: f32) -> vec2<f32> {
    return vec2<f32>(
        1.0 - smoothstep(0.35 * width, 1.35 * width, beside),
        exp(-mix(beside, away, 0.75) / (2.6 * width)),
    );
}

/// The colour of such light, premultiplied, for a halo of the colour `tint`. The core is white with a hint of
/// that colour, and a faint core takes more of it, where plain fading would make it grey. The halo mostly adds light, but covers a little, or it would
/// not show on a pale gem.
fn tinted(core: f32, halo: f32, tint: vec3<f32>) -> vec4<f32> {
    let hot = mix(tint, mix(vec3<f32>(1.0), tint, 0.10), smoothstep(0.1, 0.75, core));
    return vec4<f32>(mix(tint * halo, hot, core), max(core * core, 0.35 * min(halo, 1.0)));
}

/// The distance to a jagged bolt that runs straight outwards, one in each of `count` places in a ring, and
/// in y the same measured around the ring, and in z how much of its light there is, as it must not reach the
/// next place. `out` is how far out this is,
/// and `around` the way around the ring there. `sway` is how far it strays, and it has `corners`
/// corners per unit.
fn radial_bolt(
    turn: f32,
    out: f32,
    around: f32,
    count: i32,
    sway: f32,
    corners: f32,
    time: f32,
    seed: i32,
) -> vec3<f32> {
    let at = turn * f32(count);
    let place = i32(floor(at)) % count;
    let wide = around / f32(count);
    let key = seed + 17 * place;
    let line = live_line(out * corners + 50.0, time, key + 5);
    let swing = min(sway, 0.7 * wide);
    let middle = (0.5 + 0.3 * (hash(vec2<i32>(place, seed + 33)) - 0.5)) * wide;
    let away = abs(fract(at) * wide - middle - swing * line.x);
    let beside = away / sqrt(1.0 + pow(swing * corners * line.y, 2.0));
    let side = min(fract(at), 1.0 - fract(at)) * wide;
    return vec3<f32>(beside, away, smoothstep(0.0, 0.08, side));
}

/// The distance from `p` to a bolt from `a` to `b`, and how far along the bolt that is, 0 to
/// 1. `sway` is how far it strays from the straight line, and `bow` how far its middle is
/// bent to the left. Both ends stay in place.
fn bolt(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>, sway: f32, bow: f32, seed: i32) -> vec2<f32> {
    let long = max(distance(a, b), 0.001);
    let forward = (b - a) / long;
    let x = dot(p - a, forward);
    let y = dot(p - a, vec2<f32>(-forward.y, forward.x));
    let along = saturate(x / long);
    let loose = 4.0 * along * (1.0 - along);
    let line = sway * zigzag(along * 5.0, seed) * min(1.5 * loose, 1.0) + bow * loose;
    return vec2<f32>(length(vec2<f32>(x - along * long, y - line)), along);
}

/// The light of a bolt, premultiplied: a white core in a halo of the colour `tint`. The halo covers a
/// little of what is behind it, or it would not show on a pale gem.
fn electric(distance: f32, width: f32, tint: vec3<f32>) -> vec4<f32> {
    let core = 1.0 - smoothstep(0.4 * width, 1.3 * width, distance);
    let halo = exp(-distance / (3.0 * width));
    return vec4<f32>(mix(tint * halo, CORE, core), max(core, 0.55 * halo));
}

/// The uneven brightness of a lightning gem over time, 0 to 1. `phase` keeps gems from
/// flickering in step.
fn crackle(time: f32, phase: f32) -> f32 {
    let n = noise(vec2<f32>(9.0 * time, 10.0 * phase));
    return 0.25 + 0.75 * n * n;
}
