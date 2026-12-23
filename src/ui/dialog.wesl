// The panel of the menu: a frame of copper with scooped corners, edged with gold, around a warm
// field, and a plaque of pink glass for the title.
//
// Space: design pixels with y up, from the middle of the panel. It is symmetric, so shapes take
// the distance from the middle as x.

import bevy_sprite_render::mesh2d::vertex_output::VertexOutput;
import jewels::common::to_output;
import jewels::gold::{
    LIGHT, LILAC, PINK, SHADOW_OFFSET, WINE, cover, gold, nearer, over, shadow, wire, wire_normal,
};

/// The copper from dark to light.
const RUST: vec3<f32> = vec3<f32>(0.33, 0.13, 0.07);
const COPPER: vec3<f32> = vec3<f32>(0.74, 0.39, 0.22);
const GLEAM: vec3<f32> = vec3<f32>(1.0, 0.76, 0.52);
/// The field: its middle, its sides and its bottom.
const APRICOT: vec3<f32> = vec3<f32>(1.0, 0.76, 0.51);
const AMBER: vec3<f32> = vec3<f32>(1.0, 0.56, 0.25);
const UMBER: vec3<f32> = vec3<f32>(0.62, 0.30, 0.10);

/// Half the sizes, and how large a bite is taken out of the corners.
const FRAME: vec2<f32> = vec2<f32>(202.0, 206.0);
const FRAME_SCOOP: f32 = 34.0;
const FIELD: vec2<f32> = vec2<f32>(174.0, 149.0);
const FIELD_SCOOP: f32 = 34.0;
/// The middles of the field and the plaque. The title is in the middle of the plaque.
const FIELD_Y: f32 = -31.0;
const PLAQUE_Y: f32 = 160.0;
const PLAQUE: vec2<f32> = vec2<f32>(118.0, 31.0);

/// How wide the rounded edge of the copper is.
const BEVEL: f32 = 13.0;
/// Half the thickness of the gold.
const RIM: f32 = 3.0;
const THIN_RIM: f32 = 2.2;

/// The middle in the world.
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> place: vec4<f32>;

fn mirrored(p: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(abs(p.x), p.y);
}

/// A box whose corners are bitten off.
fn scooped(p: vec2<f32>, half: vec2<f32>, scoop: f32) -> f32 {
    let side = abs(p) - half;
    return max(max(side.x, side.y), scoop - length(side));
}

/// The outside of the frame.
fn body(p: vec2<f32>) -> f32 {
    return scooped(p, FRAME, FRAME_SCOOP);
}

fn field(p: vec2<f32>) -> f32 {
    return scooped(p - vec2<f32>(0.0, FIELD_Y), FIELD, FIELD_SCOOP);
}

/// The plaque, narrower at the top. All its corners are round.
fn plaque(p: vec2<f32>) -> f32 {
    let q = p - vec2<f32>(0.0, PLAQUE_Y);
    let radius = mix(6.0, 20.0, smoothstep(-PLAQUE.y, PLAQUE.y, q.y));
    let slanted = normalize(vec2<f32>(1.0, 0.24));
    let side = dot(q - vec2<f32>(PLAQUE.x, -PLAQUE.y), slanted) + radius;
    let end = abs(q.y) - PLAQUE.y + radius;
    let outside = length(max(vec2<f32>(side, end), vec2<f32>(0.0)));
    return outside + min(max(side, end), 0.0) - radius;
}

/// All gold, as distance and half thickness.
fn metal(from_middle: vec2<f32>) -> vec2<f32> {
    let p = mirrored(from_middle);
    let edges = nearer(wire(body(p), RIM), wire(field(p), THIN_RIM));
    return nearer(edges, wire(plaque(p) - 1.0, RIM));
}

/// The copper, which is round at its edge and flat further in.
fn copper(p: vec2<f32>, edge: f32) -> vec3<f32> {
    let e = 0.5;
    let slope = vec2<f32>(
        body(mirrored(p + vec2<f32>(e, 0.0))) - body(mirrored(p - vec2<f32>(e, 0.0))),
        body(mirrored(p + vec2<f32>(0.0, e))) - body(mirrored(p - vec2<f32>(0.0, e))),
    );
    let lean = 0.9 * clamp(1.0 + edge / BEVEL, 0.0, 1.0);
    let normal = vec3<f32>(slope / max(length(slope), 0.001) * lean, sqrt(1.0 - lean * lean));
    let facing = dot(normal, LIGHT);
    let color = mix(RUST, COPPER, smoothstep(-0.45, 0.65, facing));
    // Darker towards the bottom.
    return mix(color, GLEAM, 0.7 * smoothstep(0.72, 1.0, facing)) * (0.92 + 0.0006 * p.y);
}

/// The field, lit from the middle. `depth` is how far inside its edge this is.
fn ground(p: vec2<f32>, depth: f32) -> vec3<f32> {
    var color = mix(AMBER, APRICOT, smoothstep(0.0, 62.0, depth));
    let height = (p.y - FIELD_Y) / FIELD.y;
    return mix(color, UMBER, 0.75 * smoothstep(-0.45, -1.05, height));
}

/// The glass of the plaque, like that of the buttons but darker, so that it does not look like one.
fn glass(p: vec2<f32>, edge: f32) -> vec3<f32> {
    let height = (p.y - PLAQUE_Y) / PLAQUE.y;
    let body = mix(WINE, PINK, 0.50 + 0.18 * height);
    let dark = smoothstep(0.10, -0.02, height) * smoothstep(5.0, 13.0, -edge);
    var color = mix(body, WINE, 0.85 * dark);
    // The light on top.
    let sheen = smoothstep(4.0, 7.0, -edge) * smoothstep(0.22, 0.30, height);
    color = mix(color, LILAC, (0.12 + 0.35 * max(height, 0.0)) * sheen);
    return color * mix(0.6, 1.0, smoothstep(0.0, 5.0, -edge));
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = in.world_position.xy - place.xy;
    let pixel = max(fwidth(p.x), 0.001);
    let half = mirrored(p);
    let caster = body(mirrored(p - SHADOW_OFFSET)) - RIM;
    var color = vec4<f32>(0.0, 0.0, 0.0, shadow(caster));

    let edge = body(half);
    let here = metal(p);
    // What is set in gold is darker next to it.
    let inset = mix(0.6, 1.0, smoothstep(0.0, 6.0, here.x));
    color = over(color, copper(p, edge) * inset, cover(edge, pixel));

    let field_edge = field(half);
    color = over(color, ground(p, -field_edge) * inset, cover(field_edge, pixel));
    // The plaque lies on the frame, and shades what is under it.
    let shaded = cover(edge, pixel) * 0.8 * shadow(plaque(mirrored(p - SHADOW_OFFSET)) - RIM);
    color = over(color, vec3<f32>(0.10, 0.02, 0.02), shaded);
    let plaque_edge = plaque(half);
    color = over(color, glass(p, plaque_edge), cover(plaque_edge, pixel));

    let e = 0.5;
    let slope = vec2<f32>(
        metal(p + vec2<f32>(e, 0.0)).x - metal(p - vec2<f32>(e, 0.0)).x,
        metal(p + vec2<f32>(0.0, e)).x - metal(p - vec2<f32>(0.0, e)).x,
    );
    color = over(color, gold(wire_normal(here, slope)), cover(here.x, pixel));
    return to_output(color);
}
