// A lightning gem going off: lightning along its row, and in a second, turned copy along its
// column. It is there all at once, to the edges of the board, and gone all at once. White bolts, which keep
// taking other shapes, tangle inside a beam that fills the row, in the colour of the gem. Each gem
// that it strikes charges, then breaks with a flash. The gem in the middle goes first, and the
// others follow outwards. The beam is gone before the last ones break.
//
// A supernova gem has such a beam in each of three rows, every one with bolts of its own.
//
// Space: 1 unit is a cell, with the gem at 0 and the row or column along x. Nothing may reach
// the long sides of the strip, HALF_WIDTH in strike.rs, farther out by the rows to the side.

import bevy_sprite_render::mesh2d::vertex_input::Vertex;
import openjeweled::graphics::material::bolt::{bolt, zigzag};
import openjeweled::graphics::material::common::{cover, hash, noise, to_output};
import openjeweled::graphics::effects::specials::burst::{Varyings, burst_vertex};

// Must match CELL in layout.rs.
const CELL: f32 = 128.0;
/// How often it takes another shape, per second.
const SHAPES: f32 = 20.0;
/// How long it takes to jolt from one shape to the next, as a part of the time each lasts, and
/// how far it shoots past before it settles.
const JOLT: f32 = 0.55;
const OVERSHOOT: f32 = 1.6;
/// How long the beam lasts, in seconds, and how much of that it takes to vanish at the end. Shorter
/// than it takes the farthest gem to break, which is at least 1.12 s.
const BEAM_LIFE: f32 = 0.85;
const VANISHING: f32 = 0.07;
/// How fast a gem calms down once it is struck, in seconds.
const CALMING: f32 = 0.06;
const STRANDS: i32 = 3;
/// Width of the thickest strand.
const WIDTH: f32 = 0.05;
/// From the middle of the beam to where it starts to fade, and to where it is gone, in cells.
const BEAM: vec2<f32> = vec2<f32>(0.18, 0.54);
/// How far the beam and its bolts bend to the sides, in cells.
const BEND: f32 = 0.6;
/// How much the edges of the beam swell and pinch, in cells.
const RAGGED: f32 = 0.35;
/// How much its brightness jumps from one shape to the next, and how much it drops during each.
const FLICKER: f32 = 0.3;
const DECAY: f32 = 0.3;
/// Brightness of the beam. It adds light, so that the gems show through it.
const BEAM_LIGHT: f32 = 0.85;
/// The light of a branch is too faint to see this far from it, in cells.
const BRANCH_GLOW: f32 = 0.4;
/// How much larger the flare of the gem is for each row to the side.
const FLARE_GROWTH: f32 = 0.8;

/// The corners of the board, in cells.
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> board: vec4<f32>;
/// In seconds: how long all of it takes, how much later each gem breaks than the one before it,
/// when the one in the middle does, and how long the flash of each lasts.
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var<uniform> timing: vec4<f32>;
/// The colour of the lightning, and how many rows it destroys to each side of its own.
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var<uniform> tint: vec4<f32>;

@vertex
fn vertex(vertex: Vertex) -> Varyings {
    return burst_vertex(vertex, vertex.instance_index);
}

/// The shape it is taking, and the one it had before.
struct Shape {
    now: i32,
    before: i32,
    /// How far it has got from one to the other: 0 to 1, and for a moment a little more.
    jolt: f32,
}

/// `t` is in seconds.
fn shape_at(t: f32, seed: f32) -> Shape {
    let step = floor(t * SHAPES);
    let now = i32(seed) * 40 + i32(step) * 1009;
    // Fast at first, then past the end and back.
    let left = min((t * SHAPES - step) / JOLT, 1.0) - 1.0;
    let jolt = 1.0 + left * left * ((OVERSHOOT + 1.0) * left + OVERSHOOT);
    return Shape(now, now - 1009, jolt);
}

/// A jagged line that jolts from shape to shape. Each `salt` gives a different one.
fn jolting(x: f32, shape: Shape, salt: i32) -> f32 {
    let now = zigzag(x, shape.now + salt);
    // At rest for about half the time.
    if shape.jolt == 1.0 {
        return now;
    }
    return mix(zigzag(x, shape.before + salt), now, shape.jolt);
}

/// Where the middle of the beam is, to the side of the straight line. It stays in the gem.
fn bend(x: f32, shape: Shape) -> f32 {
    return BEND * jolting(x * 1.1, shape, 1300) * min(abs(x), 1.0);
}

/// Where a strand is, to the side of the middle of the beam. They all meet in the gem.
fn strand(x: f32, index: i32, shape: Shape) -> f32 {
    let sway = 0.55 + 0.10 * f32(index);
    return sway * jolting(x * (1.7 + 0.35 * f32(index)), shape, 31 * index) * min(abs(x) * 1.5, 1.0);
}

/// The light of a bolt, premultiplied: a white core that glows in the colour of the gem.
fn plasma(distance: f32, width: f32) -> vec4<f32> {
    let core = 1.0 - smoothstep(0.3 * width, 1.3 * width, distance);
    let glow = exp(-distance / (1.8 * width));
    let color = mix(tint.rgb, vec3<f32>(1.0), 0.25) * glow;
    return vec4<f32>(mix(color, vec3<f32>(1.0), core), max(core, 0.4 * glow));
}

/// Short branches off the first strand, at most one for each cell.
fn branches(p: vec2<f32>, shape: Shape) -> vec4<f32> {
    var light = vec4<f32>(0.0);
    let cell = i32(floor(p.x));
    for (var i = cell - 1; i <= cell + 1; i++) {
        let one = vec2<i32>(i, shape.now + 500);
        let x = f32(i) + hash(one);
        // Most are too far away to be seen, and working out a bolt takes long.
        let ahead = select(-1.0, 1.0, x > 0.0);
        let beyond = (p.x - x) * ahead;
        if beyond < -BRANCH_GLOW || beyond > 0.45 + BRANCH_GLOW {
            continue;
        }
        let root = vec2<f32>(x, strand(x, 0, shape));
        let up = select(-1.0, 1.0, hash(one + vec2<i32>(0, 700)) > 0.5);
        // It rises by up to 0.4, and strays by up to 0.125.
        let above = (p.y - root.y) * up;
        if above < -0.125 - BRANCH_GLOW || above > 0.525 + BRANCH_GLOW {
            continue;
        }
        let to = root + vec2<f32>(0.45 * ahead, (0.2 + 0.2 * hash(one + vec2<i32>(0, 900))) * up);
        let branch = bolt(p, root, to, 0.25, 0.0, shape.now + i * 7);
        light = max(light, plasma(branch.x, 0.5 * WIDTH * (1.0 - 0.8 * branch.y)));
    }
    return light;
}

/// The light of the gems that charge, and the flashes as they break. Only adds light. `age` is in
/// seconds, `world` is where `p` is on the board, and `along` the way that x runs there.
fn charges(p: vec2<f32>, age: f32, world: vec2<f32>, along: vec2<f32>) -> vec3<f32> {
    var light = vec3<f32>(0.0);
    let rows = i32(tint.w);
    let cell = vec2<i32>(round(p));
    for (var n = 0; n < 9; n++) {
        let i = cell.x + n % 3 - 1;
        let row = cell.y + n / 3 - 1;
        if abs(row) > rows {
            continue;
        }
        let to = vec2<f32>(f32(i), f32(row)) - p;
        let r = length(to);
        if r >= 1.15 {
            continue;
        }
        let far = f32(max(abs(i), abs(row)));
        let breaks = far * timing.y + timing.z;
        let after = (age - breaks) / timing.w;
        // There is no gem beyond the edge.
        let at = world + to.x * along + to.y * vec2<f32>(-along.y, along.x);
        let inside = min(at - board.xy, board.zw - at);
        if after > 1.0 || min(inside.x, inside.y) < 0.0 {
            continue;
        }
        let hit = exp(-age / CALMING);
        // Creeps up, and is at its height just before the gem breaks.
        let tension = pow(saturate(age / breaks), 3.0);
        let left = 1.0 - max(after, 0.0);
        let power = select(0.15 + 0.6 * hit + 0.5 * tension, 1.0, after >= 0.0) * left * left;
        let glow = vec3<f32>(1.1 * exp(-9.0 * r * r)) + tint.rgb * exp(-3.5 * r * r);
        // The other copy adds the same again in the middle.
        light += select(1.0, 0.5, abs(i) <= rows) * glow * power * (1.0 - smoothstep(0.7, 1.15, r));
    }
    return light;
}

/// The beam and its bolts, premultiplied.
fn beam(p: vec2<f32>, age: f32, shape: Shape) -> vec4<f32> {
    // How strong it is: the same all along it. It flares up with each new shape.
    let fading = 1.0 - smoothstep(BEAM_LIFE - VANISHING, BEAM_LIFE, age);
    if fading <= 0.0 {
        return vec4<f32>(0.0);
    }
    let flare = 1.0 - FLICKER * hash(vec2<i32>(shape.now, 1700));
    let power = fading * flare * (1.0 - DECAY * fract(age * SHAPES));

    // The beam and its bolts bend together.
    let q = vec2<f32>(p.x, p.y - bend(p.x, shape));

    // The bolts get thinner as they die, as grey ones would look like smoke.
    let thin = 0.25 + 0.75 * fading;
    var light = branches(q, shape);
    var nearest = 10.0;
    for (var i = 0; i < STRANDS; i++) {
        let away = abs(q.y - strand(q.x, i, shape));
        // Uneven, so that it swells in places.
        let swell = 1.05 + 1.1 * jolting(p.x * 2.3, shape, 2700 + 17 * i);
        light = max(light, plasma(away, WIDTH * thin * max(swell, 0.3) / (1.0 + 0.45 * f32(i))));
        nearest = min(nearest, away);
    }
    light *= smoothstep(0.0, 0.35, power);

    // The beam, with a white haze around the bolts. Its two edges are uneven, each in its own way.
    // They blend in the middle, or there would be a seam. Elsewhere only one of them counts.
    // Beyond where they can get there is only the light of the bolts.
    if abs(q.y) >= BEAM.y + 0.65 * RAGGED {
        return light;
    }
    let upper = smoothstep(-0.15, 0.15, q.y);
    var above = 0.0;
    var below = 0.0;
    if upper > 0.0 {
        above = jolting(p.x * 1.9, shape, 1900);
    }
    if upper < 1.0 {
        below = jolting(p.x * 1.9, shape, 2300);
    }
    let uneven = RAGGED * mix(below, above, upper);
    let beam = 1.0 - smoothstep(BEAM.x, BEAM.y, abs(q.y) - uneven * smoothstep(0.0, 0.2, abs(q.y)));
    if beam <= 0.0 {
        return light;
    }
    let clouds = noise(vec2<f32>(p.x * 3.0, p.y * 5.0 + f32(shape.now % 997)));
    let haze = 0.4 * exp(-nearest * 11.0) * clouds * beam;
    // Pale colours would hide the gems and the bolts at full strength.
    let paleness = dot(tint.rgb, vec3<f32>(1.0)) - 1.0;
    let gain = 1.0 / (1.0 + 0.9 * max(paleness, 0.0));
    let filled = (tint.rgb * BEAM_LIGHT * beam + vec3<f32>(haze)) * gain * power;
    light += vec4<f32>(filled, 0.25 * beam * power) * (1.0 - light.a);
    return light;
}

/// The beams of all the rows, premultiplied.
fn beams(p: vec2<f32>, age: f32, seed: f32) -> vec4<f32> {
    let rows = i32(tint.w);
    let shape = shape_at(age, seed);
    var light = vec4<f32>(0.0);
    for (var row = -rows; row <= rows; row++) {
        let q = vec2<f32>(p.x, p.y - f32(row));
        // The bolts stray into the rows beside theirs, but no farther.
        let near = 1.0 - smoothstep(1.0, 1.18, abs(q.y));
        if near <= 0.0 {
            continue;
        }
        let own = Shape(shape.now + 50021 * row, shape.before + 50021 * row, shape.jolt);
        // Where they meet, the brighter one counts, or the gems there would be washed out.
        light = max(light, beam(q, age, own) * near);
    }
    return light;
}

@fragment
fn fragment(in: Varyings) -> @location(0) vec4<f32> {
    let p = in.local;
    let world = in.world / CELL;
    // World space has y up, the screen has it down.
    let along = normalize(vec2<f32>(dpdx(p.x), -dpdy(p.x)));
    let inside = min(world - board.xy, board.zw - world);
    // A sharp edge, softened by no more than a pixel.
    let on_board = cover(-min(inside.x, inside.y), fwidth(world.x));
    let rows = tint.w;
    let sides = 1.0 - smoothstep(1.0, 1.18, abs(p.y) - rows);
    // The strip crosses the board from any cell, so about half of it is beyond the edge.
    let shown = on_board * sides;
    if shown <= 0.0 {
        return vec4<f32>(0.0);
    }

    let age = in.progress * timing.x;
    var light = beams(p, age, in.seed);

    // The gem flares up. The other copy adds the same again.
    let r = length(p) / (1.0 + FLARE_GROWTH * rows);
    let burst = (1.0 - smoothstep(0.0, timing.w, age)) * (1.0 - smoothstep(0.7, 1.15, r));
    light += vec4<f32>(vec3<f32>(0.6 * exp(-9.0 * r * r)) + tint.rgb * 0.5 * exp(-3.0 * r * r), 0.0) * burst;
    light += vec4<f32>(charges(p, age, world, along), 0.0);
    return to_output(light * shown);
}
