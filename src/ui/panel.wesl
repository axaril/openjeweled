// A framed panel: a dark, translucent ground in a thin border, with brackets on two of its corners
// and a hard shadow. Those with the score and the buttons are tinted by two soft blobs that wander
// about, from one of these panels to the other.
//
// Space: design pixels with y up, from the middle of the panel.

import bevy_sprite_render::mesh2d::{vertex_output::VertexOutput, view_bindings::globals};
import openjeweled::graphics::material::common::{cover, over, to_output};

/// In sRGB.
const GROUND: vec3<f32> = vec3<f32>(0.0, 0.0, 0.0);
const INK: vec3<f32> = vec3<f32>(0.906, 0.898, 0.894);
const RULE: vec3<f32> = vec3<f32>(0.33, 0.31, 0.31);
const AZURE: vec3<f32> = vec3<f32>(0.0, 0.17, 0.36);
const TEAL: vec3<f32> = vec3<f32>(0.0, 0.34, 0.42);

/// The thickness of the border, and of the brackets and how long those are.
const BORDER: f32 = 2.0;
const BRACKET: f32 = 4.0;
const BRACKET_LENGTH: f32 = 26.0;

const SHADOW_OFFSET: vec2<f32> = vec2<f32>(12.0, -12.0);
/// Pale, as what is behind is black, and faint, so that the dots there still show.
const SHADOW: f32 = 0.02;

/// How much the tint covers.
const TINT: f32 = 0.85;
/// How far a blob reaches, as a part of the size of the area they wander in.
const BLOB: f32 = 0.8;
/// One round of the clock in an hour, which is when Bevy's shader time starts over. The blobs go
/// a whole number of rounds, different in x and y so that their path does not visibly repeat.
const HOUR: f32 = 6.2831853 / 3600.0;
const BLOB_ROUNDS: vec2<f32> = vec2<f32>(106.0, 164.0);

/// As `Look` in panel.rs.
struct Look {
    /// Half the size of what it is drawn on.
    quad_half_size: vec2<f32>,
    /// Half the size, without the border.
    half_size: vec2<f32>,
    /// How much the ground hides what is behind it.
    opacity: f32,
    /// 1 if it is tinted, else 0.
    tint: f32,
    /// How far the area in which the blobs wander starts above the panel, and its height. It is as
    /// wide as the panel.
    blobs_above: f32,
    blobs_height: f32,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> look: Look;

/// The distance to a rectangle of half the size `half`, with sharp corners.
fn rectangle(p: vec2<f32>, half: vec2<f32>) -> f32 {
    let q = abs(p) - half;
    return max(q.x, q.y);
}

/// The tint at `at`, which runs from 0 to 1 both ways.
fn tint(at: vec2<f32>) -> vec3<f32> {
    let blob = 0.5 - vec2<f32>(0.4, 0.3) * cos(BLOB_ROUNDS * HOUR * globals.time);
    let first = max(1.0 - length(at - blob) / BLOB, 0.0);
    let second = max(1.0 - length(at - 1.0 + blob) / BLOB, 0.0);
    return mix(AZURE, TEAL, 1.0 - (1.0 - 0.7 * first) * (1.0 - 0.7 * second));
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = (in.uv * 2.0 - 1.0) * vec2<f32>(1.0, -1.0) * look.quad_half_size;
    let pixel = max(fwidth(p.x), 0.001);
    let edge = rectangle(p, look.half_size);
    let outer = look.half_size + BORDER;

    var ground = vec4<f32>(0.0);
    ground = over(ground, GROUND, look.opacity);
    if look.tint > 0.0 {
        // From the top left corner.
        let place = vec2<f32>(p.x, -p.y) + look.half_size;
        let area = vec2<f32>(2.0 * look.half_size.x, look.blobs_height);
        let at = (place + vec2<f32>(0.0, look.blobs_above)) / area;
        ground = over(ground, tint(at), TINT);
    }
    // Most of the panel, where there is no border, bracket or shadow.
    if edge < -BRACKET - pixel {
        return to_output(ground);
    }

    // The shadow is not under the panel, where it would show through.
    let caster = rectangle(p - SHADOW_OFFSET, outer);
    var color = over(vec4<f32>(0.0), INK, SHADOW * cover(caster, pixel));
    color = mix(color, ground, cover(edge, pixel));
    // Outside the ground, so that no gem is behind it.
    color = over(color, RULE, cover(edge - BORDER, pixel) - cover(edge, pixel));

    // The brackets: top left and bottom right.
    let q = select(-p, p, p.x - p.y > 0.0) * vec2<f32>(1.0, -1.0) - outer;
    let bracket = max(max(q.x, q.y), max(-BRACKET - max(q.x, q.y), -BRACKET_LENGTH - min(q.x, q.y)));
    color = over(color, INK, cover(bracket, pixel));
    return to_output(color);
}
