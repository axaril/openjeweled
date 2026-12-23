// A regular button: a pill of pink glass in a ring of gold.
//
// Space: design pixels with y up, from the middle of the button.

import bevy_sprite_render::mesh2d::vertex_output::VertexOutput;
import jewels::common::to_output;
import jewels::gold::{
    LILAC, PINK, SHADOW_OFFSET, WINE, cover, gold, over, shadow, wire, wire_normal,
};

/// Half the thickness of the gold.
const RING: f32 = 3.5;
/// How far the glass brightens while the pointer is over it.
const HOVER: f32 = 0.5;

/// As `Look` in pill.rs.
struct Look {
    /// The middle in the world.
    middle: vec2<f32>,
    /// Half the size, with the gold.
    half_size: vec2<f32>,
    /// 1 if the pointer is over it.
    hover: f32,
    padding_a: f32,
    padding_b: vec2<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> look: Look;

/// The distance to a pill of half the size `half`.
fn pill(p: vec2<f32>, half: vec2<f32>) -> f32 {
    return length(vec2<f32>(max(abs(p.x) - half.x + half.y, 0.0), p.y)) - half.y;
}

/// The colour of the glass. `depth` runs from 0 at the rim to 1 in the middle.
fn glass(p: vec2<f32>, half: vec2<f32>, depth: f32) -> vec3<f32> {
    let height = p.y / half.y;
    // Light above, dark below; the line between them sinks towards the ends.
    let end = max(abs(p.x) / half.x - 0.55, 0.0) / 0.45;
    let line = height + 0.02 + 0.35 * end * end;
    var color = mix(PINK, 0.80 * PINK, smoothstep(0.35, 0.0, height));
    let ground = smoothstep(0.04, -0.04, line) * smoothstep(0.12, 0.42, depth);
    // Some light gathers at the bottom.
    let dark = mix(WINE, 0.70 * PINK, 0.55 * smoothstep(-0.35, -0.95, height));
    color = mix(color, dark, 0.95 * ground);
    // The rim is darker right next to the gold.
    color *= mix(0.72, 1.0, smoothstep(0.0, 0.14, depth));

    // The light on top.
    let sheen = pill(p - vec2<f32>(0.0, 0.50 * half.y), vec2<f32>(half.x - 0.45 * half.y, 0.24 * half.y));
    let fade = 0.35 + 0.45 * smoothstep(0.25, 0.75, height);
    color = mix(color, LILAC, fade * smoothstep(0.8, -0.8, sheen));
    return mix(color, mix(color, LILAC, 0.5) + vec3<f32>(0.18, 0.02, 0.14), HOVER * look.hover);
}

fn ring(p: vec2<f32>) -> vec2<f32> {
    return wire(pill(p, look.half_size - RING), RING);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = in.world_position.xy - look.middle;
    let pixel = max(fwidth(p.x), 0.001);
    let caster = pill(p - SHADOW_OFFSET, look.half_size);
    var color = vec4<f32>(0.0, 0.0, 0.0, shadow(caster));

    let half = look.half_size - 2.0 * RING;
    let edge = pill(p, half);
    let body = glass(p, half, clamp(-edge / half.y, 0.0, 1.0));
    // Reaches under the ring, so that nothing shows between them.
    color = over(color, body, cover(edge - RING, pixel));

    let here = ring(p);
    let e = 0.5;
    let slope = vec2<f32>(
        ring(p + vec2<f32>(e, 0.0)).x - ring(p - vec2<f32>(e, 0.0)).x,
        ring(p + vec2<f32>(0.0, e)).x - ring(p - vec2<f32>(0.0, e)).x,
    );
    color = over(color, gold(wire_normal(here, slope)), cover(here.x, pixel));
    return to_output(color);
}
