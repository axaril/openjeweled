// The explosion of a flame gem: a soft, churning cloud of fire that bursts open, is torn up by
// grey smoke and cools into it, with small chips of light flying off its rim. The gems show through
// where it is thin.
//
// Space: 1 unit is a cell, with the middle of the explosion at 0. Nothing may reach the edge
// of the quad, HALF_SIZE in blast.rs.

import bevy_render::color_operations::srgb_to_linear;
import bevy_sprite_render::mesh2d::vertex_input::Vertex;
import openjeweled::common::{hash, noise, to_output};
import openjeweled::effects::burst::{TAU, Varyings, burst_vertex, over};

/// How far the fire gets, about. An explosion clears 1.5 cells each way.
const FIRE: f32 = 1.95;
/// How far the smoke gets.
const SMOKE: f32 = 2.2;
/// How solid they are at most.
const FIRE_COVER: f32 = 0.88;
const SMOKE_COVER: f32 = 0.78;
/// Size of the puffs: larger is finer.
const PUFFS: f32 = 2.3;
/// How much the puffs are bent, which makes them curl.
const CURL: f32 = 0.45;
const CHIPS: i32 = 54;
/// The chips fly in this many bunches.
const BUNCHES: i32 = 9;

@vertex
fn vertex(vertex: Vertex) -> Varyings {
    return burst_vertex(vertex);
}

/// Cloudy noise, 0 to 1, mostly near the middle. Each layer is turned, to hide the grid.
fn clouds(p: vec2<f32>) -> f32 {
    let turn = mat2x2<f32>(1.6, 1.2, -1.2, 1.6);
    var q = p;
    var sum = 0.0;
    var weight = 0.5;
    for (var i = 0; i < 4; i++) {
        sum += weight * noise(q);
        q = turn * q + 17.3;
        weight *= 0.5;
    }
    return sum / 0.9375;
}

/// The cloud of fire and smoke. `r` is the distance from the middle.
fn cloud(p: vec2<f32>, r: f32, t: f32, seed: f32) -> vec4<f32> {
    let shift = vec2<f32>(seed, seed * 0.7);
    // Quick at first, then it drifts.
    let grown = 1.0 - pow(1.0 - t, 5.0) + 0.06 * t;
    // The puffs travel outwards with it, and keep churning.
    let q = p / (0.25 + 0.75 * grown) * PUFFS;
    let bent = q + CURL * (vec2<f32>(
        clouds(q * 0.8 + shift + 1.1 * t),
        clouds(q * 0.8 - shift - 0.9 * t),
    ) - 0.5) * 2.0;
    let puffs = clouds(bent + shift) - 0.5;
    let other = clouds(bent * 1.15 - shift.yx + 31.0) - 0.5;

    // Ragged at the rim, and hollow in the middle after a while.
    let rim = 1.0 - smoothstep(0.6, 1.15, r / (FIRE * grown + 0.01) - 0.55 * puffs);
    let hollow = 0.5 * smoothstep(0.1, 0.6, t) * (1.0 - smoothstep(0.0, 1.1, r));
    let left = 1.0 - smoothstep(0.25, 0.85, t);
    let density = rim * (0.5 + 0.35 * (1.0 - t)) + 2.3 * puffs - hollow - 0.95 * (1.0 - left);
    // Torn open where the smoke comes through, once the first flash is over.
    let torn = mix(1.0, smoothstep(-0.2, 0.06, other), 0.9 * smoothstep(0.08, 0.3, t));
    let burning = smoothstep(-0.05, 0.75, density) * smoothstep(0.0, 0.35, rim) * torn;

    // Hot where it is thick, white hot at the start.
    let heat = density + 1.1 * other + 1.3 * (1.0 - smoothstep(0.0, 0.22, t));
    var color = mix(vec3<f32>(0.62, 0.20, 0.09), vec3<f32>(1.0, 0.50, 0.24), smoothstep(0.05, 0.55, heat));
    color = mix(color, vec3<f32>(1.0, 0.70, 0.42), smoothstep(0.6, 1.1, heat));
    color = mix(color, vec3<f32>(1.0, 0.96, 0.82), smoothstep(1.2, 1.9, heat));
    let fire = vec4<f32>(srgb_to_linear(color), 1.0) * burning * FIRE_COVER;

    // Smoke wherever there is no fire, thinner and farther out.
    let haze = 1.0 - smoothstep(0.5, 1.1, r / (SMOKE * grown + 0.01) - 0.8 * other);
    let smoky = haze * smoothstep(-0.3, 0.2, puffs - 0.4 * other)
        * smoothstep(0.04, 0.2, t) * (1.0 - smoothstep(0.5, 1.0, t));
    let grey = vec3<f32>(0.47, 0.44, 0.42) + 0.7 * puffs;
    let smoke = vec4<f32>(srgb_to_linear(max(grey, vec3<f32>(0.05))), 1.0) * smoky * SMOKE_COVER;

    // The light of the fire on what is around it.
    let glow = 0.22 * exp(-0.9 * r * r) * left;
    return over(fire, smoke) + vec4<f32>(vec3<f32>(1.0, 0.30, 0.08) * glow, 0.0);
}

/// Small triangles of light that fly off in bunches, turning.
fn chips(p: vec2<f32>, t: f32, seed: f32) -> vec4<f32> {
    var light = vec4<f32>(0.0);
    let out = 1.0 - pow(1.0 - t, 3.5);
    let pixel = fwidth(p.x);
    for (var i = 0; i < CHIPS; i++) {
        let one = vec2<i32>(i, i32(seed) + 5);
        let bunch = vec2<i32>(i % BUNCHES, i32(seed) + 900);
        let angle = (f32(i % BUNCHES) + 0.7 * hash(bunch)) / f32(BUNCHES) * TAU
            + 0.5 * (hash(one) - 0.5);
        let far = (1.95 + 0.35 * hash(bunch + vec2<i32>(50, 0)) + 0.5 * (hash(one + vec2<i32>(90, 0)) - 0.5)) * out;
        let center = far * vec2<f32>(cos(angle), sin(angle)) - vec2<f32>(0.0, 0.35 * t * t);
        let d = p - center;
        let size = (0.014 + 0.022 * hash(one + vec2<i32>(180, 0))) * (1.0 - smoothstep(0.5, 0.95, t));
        if dot(d, d) > 5.0 * size * size + pixel * pixel {
            continue;
        }
        let turned = TAU * (hash(one + vec2<i32>(270, 0)) + 1.5 * t);
        let u = vec2<f32>(
            d.x * cos(turned) + d.y * sin(turned),
            d.y * cos(turned) - d.x * sin(turned),
        );
        let edge = max(abs(u.x) * 0.866 + u.y * 0.5, -u.y) - size;
        let cover = clamp(0.5 - edge / pixel, 0.0, 1.0) * smoothstep(0.0, 0.05, t);
        // From white to a deep yellow.
        let tint = mix(vec3<f32>(1.0, 0.98, 0.85), vec3<f32>(1.0, 0.72, 0.12), hash(one + vec2<i32>(360, 0)));
        light = over(vec4<f32>(tint, 1.0) * cover, light);
    }
    return light;
}

/// A flash at the start, which only adds light.
fn flash(r: f32, t: f32) -> vec4<f32> {
    let light = exp(-1.6 * r * r) * (1.0 - smoothstep(0.0, 0.2, t));
    return vec4<f32>(vec3<f32>(1.0, 0.62, 0.25) * light, 0.0);
}

@fragment
fn fragment(in: Varyings) -> @location(0) vec4<f32> {
    let p = in.local;
    let t = in.progress;
    let r = length(p);
    let color = over(chips(p, t, in.seed), cloud(p, r, t, in.seed)) + flash(r, t);
    return to_output(color * (1.0 - smoothstep(2.6, 2.95, r)));
}
