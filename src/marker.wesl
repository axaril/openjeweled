// The markers on the board: golden corners around the selected gem, and the glowing arrow that
// points down at the gem to move.
//
// Space: design pixels with y up, from the middle of the marker. Both are symmetric.

import bevy_sprite_render::mesh2d::{vertex_output::VertexOutput, view_bindings::globals};
import jewels::common::to_output;
import jewels::gold::{SHADOW_OFFSET, cover, gold, over, shadow, wire_normal};

const TAU: f32 = 6.2831853;

/// The corners: how far their middle line is from the middle of the cell, where they end, and half
/// their thickness.
const CORNER: f32 = 57.0;
const CORNER_END: f32 = 38.0;
const CORNER_HALF: f32 = 4.5;
/// Mixed into the gold, to tell it from the yellow gems.
const ORANGE: vec3<f32> = vec3<f32>(1.0, 0.42, 0.08);
/// Pulses of the arrow's light per second. Shader time starts over every hour, so an hour should hold a whole
/// number of them.
const PULSE_RATE: f32 = 1.25;

/// The right half of the arrow: its tip, its barb and the notch at its back.
const TIP: vec2<f32> = vec2<f32>(0.0, -21.0);
const BARB: vec2<f32> = vec2<f32>(25.0, 19.0);
const NOTCH: vec2<f32> = vec2<f32>(0.0, 11.0);
/// Half the thickness of its outline, and how far its light reaches.
const LINE: f32 = 2.2;
const GLOW: f32 = 11.0;
const PALE: vec3<f32> = vec3<f32>(1.0, 0.97, 1.0);

/// The size of the quad, and in z whether to draw the arrow (1) or the corners (0).
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> marker: vec4<f32>;

/// The distance to the four corners.
fn corners(p: vec2<f32>) -> f32 {
    let q = abs(p);
    let across = max(q.x, q.y);
    let along = min(q.x, q.y);
    let nearest = vec2<f32>(CORNER, clamp(along, CORNER_END, CORNER));
    return length(vec2<f32>(across, along) - nearest) - CORNER_HALF;
}

fn to_segment(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let along = clamp(dot(p - a, b - a) / dot(b - a, b - a), 0.0, 1.0);
    return length(p - a - along * (b - a));
}

/// The distance to the edge of the arrow, negative inside.
fn arrow(p: vec2<f32>) -> f32 {
    let q = vec2<f32>(abs(p.x), p.y);
    let side = BARB - TIP;
    let back = BARB - NOTCH;
    let is_inside = dot(q - TIP, vec2<f32>(side.y, -side.x)) < 0.0
        && dot(q - NOTCH, vec2<f32>(-back.y, back.x)) < 0.0;
    let distance = min(to_segment(q, TIP, BARB), to_segment(q, NOTCH, BARB));
    return select(distance, -distance, is_inside);
}

fn draw_corners(p: vec2<f32>, pixel: f32) -> vec4<f32> {
    let here = corners(p);
    let under = vec4<f32>(0.0, 0.0, 0.0, shadow(corners(p - 0.5 * SHADOW_OFFSET)));

    let e = 0.5;
    let slope = vec2<f32>(
        corners(p + vec2<f32>(e, 0.0)) - corners(p - vec2<f32>(e, 0.0)),
        corners(p + vec2<f32>(0.0, e)) - corners(p - vec2<f32>(0.0, e)),
    );
    let metal = gold(wire_normal(vec2<f32>(here, CORNER_HALF), slope));
    let lit = mix(metal, ORANGE, 0.45) + 0.08;
    return over(under, lit, cover(here, pixel));
}

fn draw_arrow(p: vec2<f32>, pixel: f32, pulse: f32) -> vec4<f32> {
    let edge = arrow(p);
    // A dark ground, so that it also stands out on a white gem.
    let ground = 0.55 * smoothstep(8.0, 0.0, edge);
    var color = vec4<f32>(0.0, 0.0, 0.0, ground);
    let glow = pow(max(1.0 - abs(edge) / GLOW, 0.0), 2.0);
    color = over(color, PALE, (0.55 + 0.25 * pulse) * glow * step(0.0, edge));
    // A smaller arrow inside.
    color = over(color, PALE, (0.45 + 0.35 * pulse) * cover(edge + 7.0, pixel));
    return over(color, PALE, cover(abs(edge) - LINE, pixel));
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = (in.uv - 0.5) * vec2<f32>(1.0, -1.0) * marker.xy;
    let pixel = max(fwidth(p.x), 0.001);
    if marker.z > 0.5 {
        let pulse = 0.5 + 0.5 * sin(TAU * PULSE_RATE * globals.time);
        return to_output(draw_arrow(p, pixel, pulse));
    }
    return to_output(draw_corners(p, pixel));
}
