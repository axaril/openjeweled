// Lightning, shared by the other shaders, which import it as `openjeweled::bolt`.

import openjeweled::common::{hash, hash_pair, noise};

const CORE: vec3<f32> = vec3<f32>(0.90, 0.97, 1.0);
const HALO: vec3<f32> = vec3<f32>(0.10, 0.36, 1.0);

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

/// A jagged ring around 0, -0.5 to 0.5, with `count` corners. `turn` goes round it from 0 to
/// 1, and it meets itself there.
fn zigzag_ring(turn: f32, count: i32, seed: i32) -> f32 {
    let at = turn * f32(count);
    let index = i32(floor(at));
    let a = hash(vec2<i32>(index % count, seed));
    let b = hash(vec2<i32>((index + 1) % count, seed));
    return mix(a, b, fract(at)) - 0.5;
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

/// The light of a bolt, premultiplied: a white core in a blue halo. The halo covers a little
/// of what is behind it, or it would not show on a pale gem.
fn electric(distance: f32, width: f32) -> vec4<f32> {
    let core = 1.0 - smoothstep(0.4 * width, 1.3 * width, distance);
    let halo = exp(-distance / (3.0 * width));
    return vec4<f32>(mix(HALO * halo, CORE, core), max(core, 0.55 * halo));
}

/// Light that dies away as `strength` goes from 1 to 0. It turns blue and clear, where plain
/// fading would make it grey.
fn dim(light: vec4<f32>, strength: f32) -> vec4<f32> {
    let tint = mix(vec3<f32>(0.25, 0.55, 1.0), vec3<f32>(1.0), strength);
    return vec4<f32>(light.rgb * tint * strength, light.a * strength * strength);
}

/// The uneven brightness of a lightning gem over time, 0 to 1. `phase` keeps gems from
/// flickering in step.
fn crackle(time: f32, phase: f32) -> f32 {
    let n = noise(vec2<f32>(9.0 * time, 10.0 * phase));
    return 0.25 + 0.75 * n * n;
}
