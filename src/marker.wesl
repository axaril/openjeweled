// The markers on the board: corners around the selected gem or the four to twist, and
//  the arrow that points down at the gem to move.
//
// Space: design pixels with y up, from the middle of the marker. Both are symmetric.

import bevy_sprite_render::mesh2d::vertex_output::VertexOutput;
import openjeweled::common::{cover, over, to_output};

/// The corners: how far their middle line is from the middle of the cell, where they end, and half
/// their thickness.
const CORNER: f32 = 57.0;
const CORNER_END: f32 = 40.0;
const CORNER_HALF: f32 = 2.5;
/// The right half of the arrow: its tip, its barb and the middle of its back.
const TIP: vec2<f32> = vec2<f32>(0.0, -21.0);
const BARB: vec2<f32> = vec2<f32>(25.0, 19.0);
const BACK: vec2<f32> = vec2<f32>(0.0, 19.0);

const INK: vec3<f32> = vec3<f32>(0.906, 0.898, 0.894);
const BLACK: vec3<f32> = vec3<f32>(0.0, 0.0, 0.0);
/// The width of the black outline, which makes both stand out on a white gem.
const OUTLINE: f32 = 4.0;

/// The size of the quad, and in z whether to draw the arrow (1) or the corners (0), and in w how much
/// further out than around a single gem the corners are.
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> marker: vec4<f32>;

/// The distance to the four corners, which have square ends.
fn corners(p: vec2<f32>) -> f32 {
    let q = abs(p) - marker.w;
    let across = abs(max(q.x, q.y) - CORNER) - CORNER_HALF;
    return max(across, CORNER_END - min(q.x, q.y));
}

fn to_segment(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let along = clamp(dot(p - a, b - a) / dot(b - a, b - a), 0.0, 1.0);
    return length(p - a - along * (b - a));
}

/// The distance to the edge of the arrow, negative inside.
fn arrow(p: vec2<f32>) -> f32 {
    let q = vec2<f32>(abs(p.x), p.y);
    let side = BARB - TIP;
    let is_inside = dot(q - TIP, vec2<f32>(side.y, -side.x)) < 0.0 && q.y < BACK.y;
    let distance = min(to_segment(q, TIP, BARB), to_segment(q, BACK, BARB));
    return select(distance, -distance, is_inside);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = (in.uv - 0.5) * vec2<f32>(1.0, -1.0) * marker.xy;
    let pixel = max(fwidth(p.x), 0.001);
    let edge = select(corners(p), arrow(p), marker.z > 0.5);
    let outline = over(vec4<f32>(0.0), BLACK, cover(edge - OUTLINE, pixel));
    return to_output(over(outline, INK, cover(edge, pixel)));
}
