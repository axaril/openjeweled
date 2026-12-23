// The golden bars along the top and the bottom of the board: thicker in places, where they are
// inlaid with enamel, and rounded off at the ends.
//
// Space: design pixels. x is the distance from the middle of the board, y the distance outwards
// from its edge. One quarter is described, and mirrored for the rest; the light is not mirrored.

import bevy_sprite_render::mesh2d::{vertex_output::VertexOutput, view_bindings::globals};
import jewels::common::to_output;
import jewels::gold::{BRONZE, ENAMEL, PALE, SHADOW_OFFSET, cover, gold, over, shadow, wire_normal};

/// Half the thickness of the bar where it is thinnest, and how far it covers the board, which
/// hides where gems are cut off.
const THIN: f32 = 7.0;
const OVERLAP: f32 = 2.0;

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

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let from_middle = in.world_position.xy - board.middle;
    let pixel = max(fwidth(from_middle.x), 0.001);
    let side = select(vec2<f32>(-1.0), vec2<f32>(1.0), from_middle >= vec2<f32>(0.0));
    let edge = vec2<f32>(0.0, board.half_size);
    let p = abs(from_middle) - edge;

    let here = metal(p);

    // The metal is round, like a wire.
    let step = 0.5;
    let slope = vec2<f32>(
        metal(p + vec2<f32>(step, 0.0)).x - metal(p - vec2<f32>(step, 0.0)).x,
        metal(p + vec2<f32>(0.0, step)).x - metal(p - vec2<f32>(0.0, step)).x,
    );
    let normal = wire_normal(here, side * slope);
    var color = gold(normal);

    // The enamel lies in a groove, whose upper side is in the shade.
    let enamel = inlay(p);
    let up = side.y * (p.y - center(p.x));
    let glaze = ENAMEL * (0.75 + 0.05 * up)
        + vec3<f32>(0.55, 0.30, 0.50) * smoothstep(1.0, 3.0, up) * smoothstep(-1.0, -3.0, enamel);
    let rim = mix(BRONZE, PALE, smoothstep(2.0, -2.0, up));
    color = mix(color, rim, smoothstep(2.2, 1.2, enamel) * 0.8);
    color = mix(color, glaze, cover(enamel, pixel));

    // It crosses in a fraction of the time and is out of sight for the rest.
    let glint = fract(globals.time / GLINT_EVERY) * 6000.0 - 900.0;
    let away = (from_middle.x + 0.6 * from_middle.y * side.y - 0.6 * board.half_size - glint) / 60.0;
    color += GLINT * PALE * exp(-away * away) * (0.3 + 0.7 * normal.z);

    let caster = metal(abs(from_middle - SHADOW_OFFSET) - edge).x;
    let under = vec4<f32>(0.0, 0.0, 0.0, shadow(caster));
    return to_output(over(under, color, cover(here.x, pixel)));
}
