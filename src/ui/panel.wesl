// A panel: a dark, translucent ground in a thin border, with a hard shadow. The larger ones have brackets on
// two of their corners.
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

const SHADOW_OFFSET: vec2<f32> = vec2<f32>(12.0, -12.0);
/// Pale, as what is behind is black, and faint, so that the lines there still show.
const SHADOW: f32 = 0.02;

/// As `Look` in panel.rs.
struct Look {
    /// Half the size of what it is drawn on.
    quad_half_size: vec2<f32>,
    /// Half the size, without the border.
    half_size: vec2<f32>,
    /// How much the ground hides what is behind it.
    opacity: f32,
    /// 1 if it has brackets, else 0.
    brackets: f32,
    padding: vec2<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> look: Look;

/// The distance to a rectangle of half the size `half`, with sharp corners.
fn rectangle(p: vec2<f32>, half: vec2<f32>) -> f32 {
    let q = abs(p) - half;
    return max(q.x, q.y);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = (in.uv * 2.0 - 1.0) * vec2<f32>(1.0, -1.0) * look.quad_half_size;
    let pixel = max(fwidth(p.x), 0.001);
    let edge = rectangle(p, look.half_size);
    let outer = look.half_size + BORDER;

    let ground = over(vec4<f32>(0.0), GROUND, look.opacity);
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

    if look.brackets == 0.0 {
        return to_output(color);
    }
    // The brackets: top left and bottom right.
    let q = select(-p, p, p.x - p.y > 0.0) * vec2<f32>(1.0, -1.0) - outer;
    let bracket = max(max(q.x, q.y), max(-BRACKET - max(q.x, q.y), -BRACKET_LENGTH - min(q.x, q.y)));
    color = over(color, INK, cover(bracket, pixel));
    return to_output(color);
}
