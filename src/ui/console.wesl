// The console with the hint button and the menu button: two glass balls set in gold and enamel.
//
// Space: design pixels with y up, from the middle of the console.

import bevy_sprite_render::mesh2d::vertex_output::VertexOutput;
import jewels::common::to_output;
import jewels::gold::{
    ENAMEL, SHADOW_OFFSET, cover, gold, hexagon, jewel, nearer, over, shadow, wire, wire_normal,
};

/// The balls: the light that gathers in them, their body, and the dark in their depth.
const LILAC: vec3<f32> = vec3<f32>(1.0, 0.72, 1.0);
const PINK: vec3<f32> = vec3<f32>(0.97, 0.46, 0.79);
const WINE: vec3<f32> = vec3<f32>(0.47, 0.0, 0.31);
/// The line around them.
const RIM: vec3<f32> = vec3<f32>(0.68, 0.27, 0.58);
const VIOLET: vec3<f32> = vec3<f32>(0.56, 0.28, 0.86);

/// How much the edges of what is seen in the glass are bent.
const BEND: f32 = 0.24;
/// How far a ball fades to white while the pointer is over it.
const HOVER: f32 = 0.42;
/// How far the room is tipped, in radians. This is what turns its level lines into arcs.
const TIP: f32 = 0.42;
/// How far the surface in the hint button is seen from above.
const TILT: f32 = 0.16;

/// How wide the enamel around the balls is.
const HINT_MARGIN: f32 = 27.0;
const MENU_MARGIN: f32 = 20.0;
/// How smoothly the two halves of the console run into each other.
const WAIST: f32 = 34.0;
/// Half the size of the jewel at the top.
const CREST_SIZE: vec2<f32> = vec2<f32>(27.0, 11.0);

/// As `ConsoleMaterial` in console.rs.
struct Console {
    /// The middle in the world.
    middle: vec2<f32>,
    /// How far the hint has recharged, 0 to 1.
    charge: f32,
    padding: f32,
    /// The height of the middle of each ball, its radius, and 1 if the pointer is over it.
    hint: vec4<f32>,
    menu: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> console: Console;

/// The distance to a ball.
fn ball(p: vec2<f32>, which: vec4<f32>) -> f32 {
    return length(p - vec2<f32>(0.0, which.x)) - which.y;
}

/// The outside of the console.
fn body(p: vec2<f32>) -> f32 {
    let a = ball(p, console.hint) - HINT_MARGIN;
    let b = ball(p, console.menu) - MENU_MARGIN;
    let h = max(WAIST - abs(a - b), 0.0) / WAIST;
    return min(a, b) - 0.25 * h * h * WAIST;
}

fn crest(p: vec2<f32>) -> vec3<f32> {
    let top = console.hint.x + console.hint.y + HINT_MARGIN;
    return hexagon(p - vec2<f32>(0.0, top), CREST_SIZE);
}

/// All gold, as distance and half thickness.
fn metal(p: vec2<f32>) -> vec2<f32> {
    var best = wire(body(p), 6.0);
    best = nearer(best, wire(ball(p, console.hint) - 3.0, 5.0));
    best = nearer(best, wire(ball(p, console.menu) - 3.0, 4.0));
    return nearer(best, wire(crest(p).x - 3.0, 4.0));
}

/// A streak of light that follows the rim, around `angle`, thinner towards its ends.
fn streak(q: vec2<f32>, angle: f32) -> f32 {
    let middle = vec2<f32>(cos(angle), sin(angle));
    let along = abs(atan2(q.x * middle.y - q.y * middle.x, dot(q, middle)));
    let width = 0.055 * sqrt(max(1.0 - along * along / 0.30, 0.0));
    return smoothstep(0.02, -0.02, abs(length(q) - 0.82) - width) * smoothstep(0.55, 0.1, along);
}

/// The inside of a ball of glass. `q` runs from -1 to 1 across it. The bright sky above and the
/// dark ground below are bent towards each other in the middle, as a thick lens would do.
fn inside(q: vec2<f32>) -> vec3<f32> {
    let r = length(q);
    let depth = q.x * q.x;
    // Between sky and ground, darker towards the sides.
    var color = mix(PINK, 0.80 * PINK, smoothstep(0.35, 0.0, abs(q.y)) * smoothstep(0.95, 0.5, r));

    let sky = smoothstep(-0.03, 0.03, q.y - 0.05 - BEND * depth) * smoothstep(0.92, 0.45, r);
    color = mix(color, LILAC, sky * (0.95 - 0.35 * q.y));

    let ground = smoothstep(0.02, -0.02, q.y + 0.07 + BEND * depth) * smoothstep(0.90, 0.62, r);
    // Some light reaches the middle of the ground.
    let lit = 0.16 * smoothstep(0.75, 0.0, length(q - vec2<f32>(0.0, -0.18)));
    color = mix(color, mix(WINE, PINK, lit), 0.96 * ground);

    // The rim glows, and ends in a thin line.
    color = mix(color, vec3<f32>(1.0, 0.56, 0.86), 0.7 * smoothstep(0.82, 0.93, r));
    return mix(color, RIM, smoothstep(0.945, 0.97, r));
}

/// The light on the surface of a ball.
fn gloss(q: vec2<f32>) -> f32 {
    let pool = length((q - vec2<f32>(0.0, -0.80)) / vec2<f32>(0.31, 0.115));
    return 0.62 * streak(q, 0.72) + 0.42 * streak(q, 3.86) + 0.42 * smoothstep(1.04, 0.96, pool);
}

fn shine(color: vec3<f32>, q: vec2<f32>, hover: f32) -> vec3<f32> {
    let glossy = mix(color, vec3<f32>(1.0, 0.86, 1.0), gloss(q));
    return mix(glossy, vec3<f32>(1.0, 0.92, 1.0), HOVER * hover * smoothstep(1.0, 0.9, length(q)));
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = in.world_position.xy - console.middle;
    let pixel = max(fwidth(p.x), 0.001);
    let lifted = p - SHADOW_OFFSET;
    var color = vec4<f32>(0.0, 0.0, 0.0, shadow(min(body(lifted) - 6.0, crest(lifted).x - 7.0)));

    let here = metal(p);
    let inset = mix(0.5, 1.0, smoothstep(0.0, 7.0, here.x));
    let enamel = ENAMEL * (0.72 + 0.0014 * p.y) * inset;
    color = over(color, enamel, cover(body(p), pixel));

    let menu = (p - vec2<f32>(0.0, console.menu.x)) / console.menu.y;
    let menu_glass = shine(inside(menu), menu, console.menu.z);
    color = over(color, menu_glass, cover(ball(p, console.menu), pixel));

    // The hint button fills up like a flask. The surface is a disc, seen a little from above.
    let hint = (p - vec2<f32>(0.0, console.hint.x)) / console.hint.y;
    let level = 2.0 * console.charge - 1.0;
    let bulge = TILT * sqrt(max(1.0 - level * level - hint.x * hint.x, 0.0));
    let blur = pixel / console.hint.y;
    let above_front = smoothstep(-blur, blur, hint.y - level + bulge);
    let above_back = smoothstep(-blur, blur, hint.y - level - bulge);
    let full = inside(hint);
    var flask = mix(full, mix(PINK, LILAC, 0.5), above_front);
    flask = mix(flask, 0.34 * full, above_back);
    flask = shine(flask, hint, console.hint.z);
    color = over(color, flask, cover(ball(p, console.hint), pixel));

    let e = 0.5;
    let slope = vec2<f32>(
        metal(p + vec2<f32>(e, 0.0)).x - metal(p - vec2<f32>(e, 0.0)).x,
        metal(p + vec2<f32>(0.0, e)).x - metal(p - vec2<f32>(0.0, e)).x,
    );
    color = over(color, gold(wire_normal(here, slope)), cover(here.x, pixel));

    let top = crest(p);
    color = over(color, jewel(top, 5.0, 0.0, VIOLET), cover(top.x, pixel));
    return to_output(color);
}
