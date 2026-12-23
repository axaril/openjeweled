// The backdrop: two dark paints, plum and slate, stirred into a slow whirl. They are kept dim
// and close to each other so that the gems stand out.
//
// Space: 1 unit is half the height of the view, with the origin near its middle.

import bevy_render::color_operations::srgb_to_linear;
import bevy_sprite_render::mesh2d::{vertex_output::VertexOutput, view_bindings::globals};
import jewels::common::to_output;

/// Half the height of the view in world units, so that the pattern has the same size in any
/// window.
const UNIT: f32 = 600.0;

/// The paints, in sRGB.
const PLUM: vec3<f32> = vec3<f32>(0.27, 0.17, 0.32);
const SLATE: vec3<f32> = vec3<f32>(0.17, 0.21, 0.35);
/// What shows between them.
const SHADE: vec3<f32> = vec3<f32>(0.10, 0.09, 0.17);

/// How far the middle is turned compared with the rim, in radians, and how quickly that falls
/// off with the distance.
const TWIST: f32 = 3.6;
const TWIST_FALLOFF: f32 = 0.9;
/// Size of the pattern: higher is finer.
const DETAIL: f32 = 2.4;
/// How often the paint is folded. Each fold adds finer threads.
const FOLDS: i32 = 5;
/// How often the paints take turns. Higher gives more, narrower bands.
const BANDS: f32 = 0.55;
/// How strong a paint must be to show at all, and to show in full. In between it is mixed with
/// the shade.
const FAINT: f32 = 0.08;
const FULL: f32 = 0.92;
/// How much brighter the strongest paint gets.
const SHINE: f32 = 0.05;

/// One round of the clock in an hour, which is when Bevy's shader time starts over. Speeds are
/// whole numbers of rounds, so that nothing jumps when it does.
const HOUR: f32 = 6.2831853 / 3600.0;
const TURN_SPEED: f32 = 6.0;
const FLOW_SPEED: f32 = 100.0;

fn turned(p: vec2<f32>, angle: f32) -> vec2<f32> {
    let c = cos(angle);
    let s = sin(angle);
    return vec2<f32>(c * p.x - s * p.y, s * p.x + c * p.y);
}

/// The paint at `start`, from -1 where it is slate to 1 where it is plum. The shade is around 0.
fn paint(start: vec2<f32>, flow: f32) -> f32 {
    var p = start;
    var drag = vec2<f32>(p.x + p.y);
    for (var i = 0; i < FOLDS; i++) {
        drag += p + sin(length(p));
        p += 0.5 * vec2<f32>(
            cos(5.1 + 0.35 * drag.y + flow),
            sin(drag.x - flow),
        );
        p -= cos(p.x + p.y) - sin(0.7 * p.x - p.y);
    }
    return -cos(BANDS * length(p));
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let clock = globals.time * HOUR;
    let p = in.world_position.xy / UNIT;
    let twist = TWIST * exp(-TWIST_FALLOFF * length(p));
    let tone = paint(DETAIL * turned(p, twist + TURN_SPEED * clock), FLOW_SPEED * clock);

    let strength = abs(tone);
    var color = mix(SHADE, select(SLATE, PLUM, tone > 0.0), smoothstep(FAINT, FULL, strength));
    color += SHINE * smoothstep(0.8, 1.0, strength);
    return to_output(vec4<f32>(srgb_to_linear(min(color, vec3<f32>(1.0))), 1.0));
}
