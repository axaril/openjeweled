// The sun around a supernova gem that goes off: a glare so bright that the 3 x 3 gems in the middle vanish in it.
// It has no edge. It is white where it is overexposed, and falls off softly through yellow to amber. It bleeds
// into the beams of strike.wesl. As those gems break it flares outwards and dims, through the same colours.
//
// Space: 1 unit is a cell, with the middle of the gem at 0. Nothing may reach the edge of the
// quad, HALF_SIZE in sun.rs.

import bevy_sprite_render::mesh2d::vertex_input::Vertex;
import openjeweled::graphics::material::common::{noise, to_output};
import openjeweled::graphics::effects::specials::burst::{Varyings, burst_vertex};

/// In seconds: how long all of it takes, and when it bursts.
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> timing: vec4<f32>;

/// How far out it is amber. It is white up to about half a cell less.
const RADIUS: f32 = 2.2;
/// How long it takes to swell to that, in seconds, and how much larger it gets as it bursts.
const SWELLING: f32 = 0.24;
const BURST: f32 = 0.25;
/// Over how long a way the light falls off: larger is softer.
const SOFTNESS: f32 = 0.24;
/// How square it is: 2 is round.
const SQUARE: f32 = 2.6;
/// How uneven it is, in cells.
const UNEVEN: f32 = 0.55;
/// How far it bleeds along each beam, in cells, and how wide.
const BLEED: f32 = 0.22;
const BLEED_WIDTH: f32 = 0.30;
/// Its light. The brighter it is, the more of these are at their full, which makes it yellow and then white.
const LIGHT: vec3<f32> = vec3<f32>(1.0, 0.36, 0.07);
/// The brightness in the middle, as a power of e.
const BRIGHTEST: f32 = 4.8;
/// Nothing is drawn farther from the middle than this.
const LIMIT: f32 = 3.5;

@vertex
fn vertex(vertex: Vertex) -> Varyings {
    return burst_vertex(vertex, vertex.instance_index);
}

/// How much a beam draws the light out, 0 to 1, at `along` it and `aside` from the gem. There is one at each of
/// -1, 0 and 1.
fn bleed(along: f32, aside: f32) -> f32 {
    let away = (aside - clamp(round(aside), -1.0, 1.0)) / BLEED_WIDTH;
    return exp(-away * away) * smoothstep(1.1, 2.0, abs(along));
}

@fragment
fn fragment(in: Varyings) -> @location(0) vec4<f32> {
    let p = in.local;
    if length(p) >= LIMIT {
        return vec4<f32>(0.0);
    }
    let age = in.progress * timing.x;
    let shift = vec2<f32>(in.seed, in.seed * 0.7);
    let small = 1.0 - min(age / SWELLING, 1.0);
    let after = saturate((age - timing.y) / (timing.x - timing.y));
    let calm = 1.0 - after;
    // Quick at first, then it goes on swelling slowly until it bursts.
    let radius = RADIUS * (1.0 - small * small * small) * (0.94 + 0.06 * min(age / timing.y, 1.0))
        * (1.0 + BURST * (1.0 - calm * calm));

    let q = pow(abs(p), vec2<f32>(SQUARE));
    let r = pow(q.x + q.y, 1.0 / SQUARE);
    let rough = 0.65 * noise(1.7 * p + shift + vec2<f32>(0.0, 2.5 * age))
        + 0.35 * noise(4.5 * p - shift - vec2<f32>(4.0 * age, 0.0)) - 0.5;
    let beams = BLEED * max(bleed(p.x, p.y), bleed(p.y, p.x)) * (1.0 - smoothstep(0.0, 0.3, after));
    let inside = radius - r + UNEVEN * rough + beams;

    // Dims at the end, from the outside in, so that the middle goes from white through yellow to amber as well.
    let far = r / max(radius, 0.001);
    let power = min(inside / SOFTNESS, BRIGHTEST) - after * (4.5 + 6.0 * far * far);
    let exposure = exp(power) * calm * (1.0 - smoothstep(0.75 * LIMIT, LIMIT, length(p))) * smoothstep(0.0, 0.04, age);
    let color = 1.0 - exp(-LIGHT * exposure);
    // It hides what is behind it, or its colours would not show over the beams. In the end it only adds light.
    return to_output(vec4<f32>(color, 0.85 * mix(color.r, color.g, 0.3) * calm * calm));
}
