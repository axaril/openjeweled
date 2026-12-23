// The golden bars along the top and the bottom of the board: thicker in places, where they are
// inlaid with enamel, and rounded off at the ends.
//
// Space: design pixels. x is the distance from the middle of the board, y the distance outwards
// from its edge. One quarter is described, and mirrored for the rest; the light is not mirrored.

import bevy_render::color_operations::srgb_to_linear;
import bevy_sprite_render::mesh2d::{vertex_output::VertexOutput, view_bindings::globals};
import jewels::common::to_output;

/// Half the thickness of the bar where it is thinnest, and how far it covers the board, which
/// hides where gems are cut off.
const THIN: f32 = 7.0;
const OVERLAP: f32 = 2.0;

/// The gold from dark to light, and the enamel, in sRGB.
const BRONZE: vec3<f32> = vec3<f32>(0.30, 0.13, 0.05);
const GOLD: vec3<f32> = vec3<f32>(0.86, 0.56, 0.18);
const PALE: vec3<f32> = vec3<f32>(1.0, 0.93, 0.68);
const ENAMEL: vec3<f32> = vec3<f32>(0.50, 0.05, 0.36);

/// Where the light comes from.
const LIGHT: vec3<f32> = vec3<f32>(-0.33, 0.74, 0.58);
/// The shadow: where it falls, how soft and how dark it is.
const SHADOW_OFFSET: vec2<f32> = vec2<f32>(3.0, -6.0);
const SHADOW_SOFTNESS: f32 = 9.0;
const SHADOW: f32 = 0.55;
/// Seconds between glints that run along the bar, and their strength. Shader time starts over
/// every hour, so an hour should be a whole number of these.
const GLINT_EVERY: f32 = 10.0;
const GLINT: f32 = 0.45;

struct Board {
    middle: vec2<f32>,
    /// Half its width.
    half_size: f32,
    padding: f32,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> board: Board;

/// A smooth bump from -1 to 1, 1 high.
fn bump(x: f32) -> f32 {
    let s = max(1.0 - x * x, 0.0);
    return s * s;
}

/// Half the thickness of the bar.
fn thickness(x: f32) -> f32 {
    return THIN + 7.0 * bump(x / 190.0) + 4.5 * bump((x - 340.0) / 110.0);
}

/// The middle of the bar. Its inner side is straight, so it only swells outwards.
fn center(x: f32) -> f32 {
    return thickness(x) - OVERLAP;
}

/// The distance to the metal, negative inside, and half the thickness of the metal there.
fn metal(p: vec2<f32>) -> vec2<f32> {
    let half = thickness(p.x);
    let beyond = max(p.x - board.half_size, 0.0);
    return vec2<f32>(length(vec2<f32>(beyond, p.y - center(p.x))) - half, half);
}

/// The distance to the enamel, negative inside.
fn inlay(p: vec2<f32>) -> f32 {
    let long = 8.0 * (1.0 - pow(p.x / 130.0, 2.0));
    let short = 5.5 * (1.0 - pow((p.x - 340.0) / 62.0, 2.0));
    return abs(p.y - center(p.x)) - max(long, short);
}

/// The colour of gold that faces `normal`: a dark ground and a bright sky, as metal mirrors
/// what is around it.
fn gold(normal: vec3<f32>) -> vec3<f32> {
    let facing = dot(normal, LIGHT);
    var color = mix(BRONZE, GOLD, smoothstep(-0.35, 0.55, facing));
    color = mix(color, PALE, smoothstep(0.72, 0.98, facing));
    // Light thrown back from below.
    return color + 0.22 * GOLD * smoothstep(0.55, 0.95, -normal.y);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let from_middle = in.world_position.xy - board.middle;
    let pixel = max(fwidth(from_middle.x), 0.001);
    let side = select(vec2<f32>(-1.0), vec2<f32>(1.0), from_middle >= vec2<f32>(0.0));
    let edge = vec2<f32>(0.0, board.half_size);
    let p = abs(from_middle) - edge;

    let here = metal(p);
    let cover = clamp(0.5 - here.x / pixel, 0.0, 1.0);

    // The metal is round, like a wire.
    let step = 0.5;
    let slope = vec2<f32>(
        metal(p + vec2<f32>(step, 0.0)).x - metal(p - vec2<f32>(step, 0.0)).x,
        metal(p + vec2<f32>(0.0, step)).x - metal(p - vec2<f32>(0.0, step)).x,
    );
    let outwards = side * slope / max(length(slope), 0.001);
    let lean = clamp(1.0 + here.x / here.y, 0.0, 0.98);
    let normal = vec3<f32>(outwards * lean, sqrt(1.0 - lean * lean));
    var color = gold(normal);

    // The enamel lies in a groove, whose upper side is in the shade.
    let enamel = inlay(p);
    let up = side.y * (p.y - center(p.x));
    let glaze = ENAMEL * (0.75 + 0.05 * up)
        + vec3<f32>(0.55, 0.30, 0.50) * smoothstep(1.0, 3.0, up) * smoothstep(-1.0, -3.0, enamel);
    let rim = mix(BRONZE, PALE, smoothstep(2.0, -2.0, up));
    color = mix(color, rim, smoothstep(2.2, 1.2, enamel) * 0.8);
    color = mix(color, glaze, clamp(0.5 - enamel / pixel, 0.0, 1.0));

    // It crosses in a fraction of the time and is out of sight for the rest.
    let glint = fract(globals.time / GLINT_EVERY) * 6000.0 - 900.0;
    let away = (from_middle.x + 0.6 * from_middle.y * side.y - 0.6 * board.half_size - glint) / 60.0;
    color += GLINT * PALE * exp(-away * away) * (0.3 + 0.7 * normal.z);

    let caster = metal(abs(from_middle - SHADOW_OFFSET) - edge).x;
    let shadow = SHADOW * smoothstep(SHADOW_SOFTNESS, -SHADOW_SOFTNESS, caster);
    let linear = srgb_to_linear(clamp(color, vec3<f32>(0.0), vec3<f32>(1.0)));
    // Premultiplied: gold over its own shadow.
    return to_output(vec4<f32>(linear * cover, cover + shadow * (1.0 - cover)));
}
