// The name of the game in the main menu: only the outlines of its letters, in gold, with a glint that
// passes over them now and then.
//
// Space: design pixels with y up, from the middle of the name.

import bevy_sprite_render::mesh2d::vertex_output::VertexOutput;
import bevy_sprite_render::mesh2d::view_bindings::globals;
import begilded::graphics::material::common::{cover, over, to_output};

// Must match the constants in `name.rs`.
const LETTERS: u32 = 8u;
const EDGES: u32 = 100u;

/// Half the thickness of the lines.
const HALF_LINE: f32 = 2.5;

const PALE: vec3<f32> = vec3<f32>(1.0, 0.91, 0.66);
const GOLD: vec3<f32> = vec3<f32>(0.83, 0.58, 0.20);
const GLINT: vec3<f32> = vec3<f32>(1.0, 0.98, 0.92);

/// Seconds between two glints. The time starts again after an hour, which this must divide.
const PERIOD: f32 = 6.0;
/// How fast a glint is, in pixels per second, how wide, and how much it leans.
const SPEED: f32 = 900.0;
const GLINT_WIDTH: f32 = 60.0;
const LEAN: f32 = 0.5;

struct Lettering {
    /// The ends of every edge.
    edges: array<vec4<f32>, EDGES>,
    /// For each letter, where the next one begins, its first edge and the one after its last.
    letters: array<vec4<f32>, LETTERS>,
    /// The size of the quad, and in z how opaque the name is.
    look: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> name: Lettering;

fn to_segment(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let along = clamp(dot(p - a, b - a) / dot(b - a, b - a), 0.0, 1.0);
    return length(p - a - along * (b - a));
}

/// The distance to the outline of the letter that is here.
fn to_outline(p: vec2<f32>) -> f32 {
    var letter = 0u;
    while letter < LETTERS - 1u && p.x > name.letters[letter].x {
        letter += 1u;
    }
    let last = u32(name.letters[letter].z);
    var distance = 1e6;
    for (var i = u32(name.letters[letter].y); i < last; i += 1u) {
        let edge = name.edges[i];
        distance = min(distance, to_segment(p, edge.xy, edge.zw));
    }
    return distance;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = (in.uv - 0.5) * vec2<f32>(1.0, -1.0) * name.look.xy;
    let pixel = max(fwidth(p.x), 0.001);
    let line = cover(to_outline(p) - HALF_LINE, pixel);

    let height = clamp(p.y / name.look.y + 0.5, 0.0, 1.0);
    let start = -0.5 * name.look.x - 3.0 * GLINT_WIDTH - LEAN * name.look.y;
    let glint_at = start + SPEED * (globals.time % PERIOD);
    let away = (p.x + LEAN * p.y - glint_at) / GLINT_WIDTH;
    let color = mix(mix(GOLD, PALE, height), GLINT, exp(-away * away));
    return to_output(over(vec4<f32>(0.0), color, line * name.look.z));
}
