// Around a hypercube that goes off: a soft ring of blue light grows out of the middle and fades. Thin
// light flares shoot out of it, spinning; they slow down and hold, as if drawing breath; then they
// spin up again while they shrink back into the middle.
//
// Space: 1 unit is a cell, with the middle of the hypercube at 0. Nothing may reach the edge of the
// quad, HALF_SIZE in flare.rs.

import bevy_sprite_render::mesh2d::vertex_input::Vertex;
import openjeweled::graphics::material::common::{hash, to_output};
import openjeweled::graphics::effects::specials::burst::{TAU, Varyings, burst_vertex};

/// How far the ring is from the middle, how thick, how far its glow gets, and how bright it is.
const RING: f32 = 0.72;
const RING_WIDTH: f32 = 0.034;
const RING_GLOW: f32 = 0.10;
const RING_LIGHT: f32 = 0.2;
/// When the ring has grown to its full size, when it starts to fade and when it is gone, as a part of
/// the whole, and how much it widens while it fades. If it is not gone by the end, it goes then.
const RING_GROWN: f32 = 0.38;
const RING_FADE: f32 = 0.78;
const RING_GONE: f32 = 1.42;
const RING_SPREAD: f32 = 0.12;

/// How many flares there are, each reaching out to both sides, and how long and how thick.
const FLARES: i32 = 3;
const LONGEST: f32 = 2.8;
const FLARE_WIDTH: f32 = 0.026;
/// How many times they turn about the middle: while they shoot out, slowly all along, and while they
/// shrink.
const SPIN_OUT: f32 = 0.35;
const DRIFT: f32 = 0.06;
const SPIN_IN: f32 = 0.80;
/// How quickly the first spin dies down, when they have shot out, and when the last spin and the
/// shrinking start, as parts of the whole. They hold in between.
const SETTLE: f32 = 0.09;
const GROWN: f32 = 0.16;
const COLLAPSE: f32 = 0.50;
/// How much longer they get for a moment before they shrink: 1.7 is a tenth.
const BREATH: f32 = 1.7;
/// Nothing is drawn farther from the middle than this.
const LIMIT: f32 = 2.95;

const BLUE: vec3<f32> = vec3<f32>(0.04, 0.28, 1.0);
const ICE: vec3<f32> = vec3<f32>(0.55, 0.88, 1.0);
const PINK: vec3<f32> = vec3<f32>(1.0, 0.10, 0.28);

@vertex
fn vertex(vertex: Vertex) -> Varyings {
    return burst_vertex(vertex, vertex.instance_index);
}

fn ring(p: vec2<f32>, progress: f32) -> vec3<f32> {
    let r = length(p);
    let growing = 1.0 - saturate(progress / RING_GROWN);
    // Quick at first, then it eases into place.
    let radius = RING * (1.0 - growing * growing * growing);
    let gone = smoothstep(RING_FADE, RING_GONE, progress);
    let off = abs(r - radius - RING_SPREAD * gone);
    // It blurs as it fades.
    let width = RING_WIDTH * (1.0 + 1.5 * gone);
    let core = exp(-(off * off) / (width * width));
    let glow = exp(-off / RING_GLOW);
    return (ICE * core + BLUE * glow) * RING_LIGHT * (1.0 - gone)
        * smoothstep(0.0, 0.05, progress) * (1.0 - smoothstep(0.85, 1.0, progress));
}

fn flares(p: vec2<f32>, progress: f32, seed: i32) -> vec3<f32> {
    let growing = 1.0 - saturate(progress / GROWN);
    let grown = 1.0 - growing * growing * growing;
    let closing = saturate((progress - COLLAPSE) / (1.0 - COLLAPSE));
    // Dips below 0 at first, which makes them longer.
    let shrunk = closing * closing * ((BREATH + 1.0) * closing - BREATH);
    let size = grown * (1.0 - shrunk);
    let spin = SPIN_OUT * (1.0 - exp(-progress / SETTLE))
        + DRIFT * progress
        + SPIN_IN * closing * closing * closing;
    var light = vec3<f32>(0.0);
    for (var i = 0; i < FLARES; i++) {
        let one = hash(vec2<i32>(i, seed + 200));
        let two = hash(vec2<i32>(i, seed + 300));
        // Spread unevenly, and not all equally fast, so they pass through each other.
        // Every other one turns the other way.
        let direction = select(-1.0, 1.0, i % 2 == 0);
        let turns = direction * spin * (0.8 + 0.4 * two);
        let angle = TAU * (0.5 * (f32(i) + 0.8 * one) / f32(FLARES) + turns);
        let way = vec2<f32>(cos(angle), sin(angle));
        let along = abs(dot(p, way));
        let across = abs(p.x * way.y - p.y * way.x);
        let reach = LONGEST * (0.55 + 0.45 * two) * size;
        let taper = saturate(1.0 - along / max(reach, 0.01));
        let width = FLARE_WIDTH * (0.35 + 0.65 * taper);
        let core = exp(-(across * across) / (width * width));
        let glow = exp(-across / (2.2 * width));
        let tint = mix(PINK, BLUE, step(0.65, one));
        light += (vec3<f32>(1.0, 0.95, 0.97) * core + tint * glow) * taper * sqrt(taper);
    }
    // Dimmer where they cross, or they would hide the hypercube.
    let r = length(p);
    light *= mix(0.30, 1.0, smoothstep(0.05, 0.50, r));
    light += vec3<f32>(1.0, 0.93, 0.96) * (0.5 + 0.9 * closing * closing)
        * exp(-r * r * 90.0) * grown;
    // The last glint.
    return light * (1.0 - smoothstep(0.92, 1.0, progress));
}

@fragment
fn fragment(in: Varyings) -> @location(0) vec4<f32> {
    let p = in.local;
    let r = length(p);
    if r >= LIMIT {
        return vec4<f32>(0.0);
    }
    let seed = i32(in.seed);
    let light = ring(p, in.progress) + flares(p, in.progress, seed);
    return to_output(vec4<f32>(light * (1.0 - smoothstep(2.7, LIMIT, r)), 0.0));
}
