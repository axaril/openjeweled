// A panel: a dark, translucent ground in a thin border. Those of dialogs have brackets on two of their
// corners. Those that can be used are faintly lit around the pointer, also while it is only near them.
//
// Space: design pixels with y up, from the middle of the panel.

import bevy_sprite_render::mesh2d::vertex_output::VertexOutput;
import openjeweled::graphics::material::common::{cover, over, to_output};

/// In sRGB.
const GROUND: vec3<f32> = vec3<f32>(0.0, 0.0, 0.0);
const INK: vec3<f32> = vec3<f32>(0.906, 0.898, 0.894);
const RULE: vec3<f32> = vec3<f32>(0.33, 0.31, 0.31);

/// The thickness of the border, and of the brackets and how long those are.
const BORDER: f32 = 2.0;
const BRACKET: f32 = 4.0;
const BRACKET_LENGTH: f32 = 26.0;

/// How bright the light around the pointer is in its middle.
const GLOW: f32 = 0.03;
/// How far it reaches. Must match `GLOW_REACH` in panel.rs.
const GLOW_REACH: f32 = 260.0;

/// As `Look` in panel.rs.
struct Look {
    /// Half the size, without the border.
    half_size: vec2<f32>,
    /// Where the light is. It can be outside the panel.
    pointer: vec2<f32>,
    /// How much larger what it is drawn on is, on every side.
    margin: f32,
    /// How much the ground hides what is behind it.
    opacity: f32,
    /// 1 if it has brackets, else 0.
    brackets: f32,
    /// How much of the light there is, 0 to 1.
    glow: f32,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> look: Look;

/// The distance to a rectangle of half the size `half`, with sharp corners.
fn rectangle(p: vec2<f32>, half: vec2<f32>) -> f32 {
    let q = abs(p) - half;
    return max(q.x, q.y);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = (in.uv * 2.0 - 1.0) * vec2<f32>(1.0, -1.0) * (look.half_size + look.margin);
    let pixel = max(fwidth(p.x), 0.001);
    let edge = rectangle(p, look.half_size);
    let outer = look.half_size + BORDER;

    let away = (p - look.pointer) / GLOW_REACH;
    let falloff = max(1.0 - dot(away, away), 0.0);
    let light = GLOW * look.glow * falloff * falloff;
    let ground = over(over(vec4<f32>(0.0), GROUND, look.opacity), INK, light);
    // Most of the panel, where there is no border or bracket.
    if edge < -BRACKET - pixel {
        return to_output(ground);
    }

    var color = ground * cover(edge, pixel);
    // Outside the ground, so that no gem is behind it.
    color = over(color, RULE, cover(edge - BORDER, pixel) - cover(edge, pixel));

    if look.brackets == 0.0 {
        return to_output(color);
    }
    // The brackets: top left and bottom right.
    let q = select(-p, p, p.x - p.y > 0.0) * vec2<f32>(1.0, -1.0) - outer;
    let bracket = max(max(q.x, q.y), max(-BRACKET - max(q.x, q.y), -BRACKET_LENGTH - min(q.x, q.y)));
    color = over(color, INK, cover(bracket, pixel));
    return to_output(color);
}
