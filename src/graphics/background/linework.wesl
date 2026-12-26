// A drawing of thin lines and small marks, turned in space and seen through a lens: what is out of
// focus is wider and softer. The blur is worked out for each line, so nothing is drawn twice and
// only the pixels near a line cost anything.
//
// Space: that of the world, with the middle of the drawing at the origin and z towards the player.

import bevy_sprite_render::mesh2d::{
    functions as mesh_functions,
    view_bindings::{globals, view},
};
import openjeweled::graphics::material::common::to_output;

// Must match the constants in linework.rs.
const LINE: f32 = 0.0;
const DISC: f32 = 1.0;

/// How much of its light a line keeps as it is blurred. At 0 a wide blur is too faint to see, and at 1 it
/// is as bright as if it were sharp.
const BLOOM: f32 = 0.36;
/// The most that something near the eye is enlarged.
const NEAREST: f32 = 4.0;
/// Where the blur towards the edges of the window begins and is full. The middle of an edge is at 1.
const EDGE_START: f32 = 0.6;
const EDGE_END: f32 = 1.3;
/// How far a line sticks out at a sharp corner, compared with its width.
const LONGEST_MITER: f32 = 3.0;

/// One round of the clock in an hour, which is when Bevy's shader time starts over. Everything turns
/// a whole number of times in it, so that nothing jumps when it does.
const HOUR: f32 = 6.2831853 / 3600.0;
/// A faint wave of light that goes outwards: how strong it is, how many go by in an hour, and how far
/// apart they are, in radians for each unit.
const WAVE: f32 = 0.28;
const WAVE_SPEED: f32 = 260.0;
const WAVE_DETAIL: f32 = 0.006;

struct Look {
    /// How the drawing is turned, by columns.
    turn_x: vec4<f32>,
    turn_y: vec4<f32>,
    turn_z: vec4<f32>,
    /// The distance of the eye, how much larger or smaller than at the origin things are where they are in
    /// focus, the blur for each unit of difference from that, and the blur at the edges of the window.
    lens: vec4<f32>,
    /// The inks, linear.
    colors: array<vec4<f32>, 2>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> look: Look;

struct Vertex {
    @builtin(instance_index) instance: u32,
    @location(0) position: vec3<f32>,
    /// On a line, the points before and after this one. On a mark, points 1 unit from it along its two axes.
    @location(1) before: vec3<f32>,
    @location(2) after: vec3<f32>,
    /// Which corner of the mark, half its width, and its shape. On a line, x is only used for the round caps at
    /// its ends, and y is the side.
    @location(3) stroke: vec4<f32>,
    /// Brightness, which of the inks, rounds in an hour, and the most blur there is room for.
    @location(4) paint: vec4<f32>,
}

struct Varyings {
    @builtin(position) position: vec4<f32>,
    /// From the middle of the line or mark, in the world.
    @location(0) away: vec2<f32>,
    /// Half the width, and how far the blur reaches on both sides of the edge.
    @location(1) edge: vec2<f32>,
    @location(2) color: vec3<f32>,
    @location(3) @interpolate(flat) shape: f32,
}

/// Where a point is seen, and how much larger things are there than at the origin.
fn seen(p: vec3<f32>, turn: vec2<f32>) -> vec3<f32> {
    let x = turn.x * p.x - turn.y * p.y;
    let y = turn.y * p.x + turn.x * p.y;
    let q = look.turn_x.xyz * x + look.turn_y.xyz * y + look.turn_z.xyz * p.z;
    let eye = look.lens.x;
    let size = eye / max(eye - q.z, eye / NEAREST);
    return vec3<f32>(q.xy * size, size);
}

fn direction(v: vec2<f32>, otherwise: vec2<f32>) -> vec2<f32> {
    let l = length(v);
    return select(otherwise, v / max(l, 0.0001), l > 0.0001);
}

@vertex
fn vertex(in: Vertex) -> Varyings {
    let clock = globals.time * HOUR;
    let turn = vec2<f32>(cos(in.paint.z * clock), sin(in.paint.z * clock));
    let here = seen(in.position, turn);
    let before = seen(in.before, turn);
    let after = seen(in.after, turn);
    let size = here.z;

    let world_from_local = mesh_functions::get_world_from_local(in.instance);
    let scale = length(world_from_local[0].xyz);
    // The height of a pixel, in units of the drawing.
    let pixel = 2.0 / (abs(view.clip_from_world[1][1]) * view.viewport.w * scale);

    let radius = in.stroke.z * size;
    let on_screen = mesh_functions::mesh2d_position_world_to_clip(
        world_from_local * vec4<f32>(here.xy, 0.0, 1.0)
    );
    let edge = smoothstep(EDGE_START, EDGE_END, length(on_screen.xy));
    let defocus = look.lens.z * abs(size - look.lens.y) + look.lens.w * edge;
    let blur = max(min(defocus, in.paint.w * size), 0.75 * pixel);
    let reach = radius + blur;

    var out: Varyings;
    var place = here.xy;
    if in.stroke.w == LINE {
        let along_after = direction(after.xy - here.xy, vec2<f32>(1.0, 0.0));
        let along_before = direction(here.xy - before.xy, along_after);
        let along = direction(along_before + along_after, along_after);
        let normal = vec2<f32>(-along.y, along.x);
        let miter = 1.0 / max(dot(along, along_after), 1.0 / LONGEST_MITER);
        place += (normal * in.stroke.y * miter + along * in.stroke.x) * reach;
        out.away = in.stroke.xy * reach;
    } else {
        // It lies in the drawing, but a blur is round whichever way it is turned.
        let round = blur / reach;
        let upright = direction(after.xy - here.xy, vec2<f32>(1.0, 0.0)) * size;
        let x_axis = mix(after.xy - here.xy, upright, round);
        let y_axis = mix(before.xy - here.xy, vec2<f32>(-upright.y, upright.x), round);
        place += (x_axis * in.stroke.x + y_axis * in.stroke.y) * reach / size;
        out.away = in.stroke.xy * reach;
    }

    let wave = 1.0 + WAVE * sin(WAVE_DETAIL * length(in.position) - WAVE_SPEED * clock);
    let kept = pow(max(blur / max(radius, pixel), 1.0), BLOOM);
    let color = mix(look.colors[0].rgb, look.colors[1].rgb, in.paint.y);
    out.color = color * in.paint.x * wave * kept;
    out.edge = vec2<f32>(radius, blur);
    out.shape = in.stroke.w;
    let world = world_from_local * vec4<f32>(place, 0.0, 1.0);
    out.position = mesh_functions::mesh2d_position_world_to_clip(world);
    return out;
}

@fragment
fn fragment(in: Varyings) -> @location(0) vec4<f32> {
    // A square has straight edges, and the others go by the distance. So does a square that is blurred.
    let round = select(in.edge.y / (in.edge.x + in.edge.y), 1.0, in.shape <= DISC);
    let away = mix(max(abs(in.away.x), abs(in.away.y)), length(in.away), round);
    // Both edges, softened. A line that is thinner than its blur gets fainter by as much.
    let sides = smoothstep(vec2<f32>(-1.0), vec2<f32>(1.0), (in.edge.x + vec2<f32>(away, -away)) / in.edge.y);
    let amount = max(sides.x + sides.y - 1.0, 0.0);
    // Adds light, so that it does not matter what is drawn first.
    return vec4<f32>(to_output(vec4<f32>(in.color * amount, 1.0)).rgb, 0.0);
}
