// One leap of the lightning from a hypercube: from there, or from a gem that it has reached, to the
// next gem. A white bolt that glows in the colour of the gem. It is there at once, thick and
// bright, then calms down and fades, while the gem charges until it breaks, with a flash.
//
// Space: 1 unit is a cell, x along the bolt, which starts at 0.

import bevy_sprite_render::mesh2d::{
    functions as mesh_functions,
    vertex_input::{Vertex, decompress_vertex},
};
import openjeweled::graphics::material::bolt::{NO_CORNERS, bolt, zigzag, zigzag_along};
import openjeweled::graphics::material::common::{hash, to_output};

// Must match CELL in layout.rs.
const CELL: f32 = 128.0;
/// How far the quad goes beyond both ends, and to either side.
const MARGIN: f32 = 1.0;
/// How long it keeps one shape, in seconds, and which part of that time it takes to jolt into it.
const SHAPE: f32 = 0.095;
const JOLT: f32 = 0.22;
/// How thick it is once it has calmed down, and how much thicker when it strikes, as parts of WIDTH.
const CALM: f32 = 0.55;
const STRIKE: f32 = 1.5;
/// How fast it calms down, in seconds.
const CALMING: f32 = 0.045;
/// How thick it is, in cells.
const WIDTH: f32 = 0.055;
/// How far it strays from the straight line, for each cell of its length and at most.
const SWAY: f32 = 0.30;
const MOST_SWAY: f32 = 0.75;
/// How many corners it has in a cell.
const CORNERS: f32 = 1.5;
/// The bolt is made of straight pieces this long, and so many of them are looked at for a pixel.
const PIECE: f32 = 0.12;
const PIECES: i32 = 6;

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> tint: vec4<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var<uniform> timing: vec4<f32>;

struct Varyings {
    @builtin(position) position: vec4<f32>,
    @location(0) at: vec2<f32>,
    /// How long the bolt is.
    @location(1) @interpolate(flat) far: f32,
    /// How long ago it struck, in seconds.
    @location(2) @interpolate(flat) age: f32,
    /// 0 if the gem does not mind, 1 if it charges.
    @location(3) @interpolate(flat) charges: f32,
    @location(4) @interpolate(flat) seed: i32,
}

@vertex
fn vertex(vertex: Vertex) -> Varyings {
    let v = decompress_vertex(vertex, vertex.instance_index);
    let world_from_local = mesh_functions::get_world_from_local(vertex.instance_index);
    let along = normalize(world_from_local[0].xy);
    // Packed by `pack` in burst.rs and `seed` in chain.rs.
    let tag = mesh_functions::get_tag(vertex.instance_index);
    var out: Varyings;
    out.far = length(world_from_local[0].xy) / CELL;
    out.at = vec2<f32>(
        mix(-MARGIN, out.far + MARGIN, v.position.x + 0.5),
        2.0 * MARGIN * v.position.y,
    );
    let place = out.at.x * along + out.at.y * vec2<f32>(-along.y, along.x);
    let middle = world_from_local[3];
    out.position = mesh_functions::mesh2d_position_world_to_clip(
        vec4<f32>(middle.xy + place * CELL, middle.z, 1.0),
    );
    out.age = f32(tag & 0xffffu) / 65535.0 * (timing.x + timing.y);
    out.charges = 1.0 - f32(tag >> 31u);
    out.seed = i32((tag >> 16u) & 1023u);
    return out;
}

/// How far to the side the bolt is at `x`. It starts and ends in the middle of a gem.
fn line(x: f32, far: f32, salt: i32, shape: vec2<i32>, jolt: f32) -> f32 {
    var bends = zigzag(x * CORNERS + 9.0, shape.y + salt);
    // At rest most of the time.
    if jolt < 1.0 {
        bends = mix(zigzag(x * CORNERS + 9.0, shape.x + salt), bends, jolt);
    }
    return sway(x, far, bends);
}

/// How far to the side it is at `x` if it `bends` this much. Not at all at the ends.
fn sway(x: f32, far: f32, bends: f32) -> f32 {
    let along = saturate(x / far);
    let loose = min(5.0 * along * (1.0 - along), 1.0);
    return 2.0 * min(SWAY * far, MOST_SWAY) * bends * loose;
}

/// How far `p` is from the bolt. Measured to short straight pieces of it on either side, as the glow
/// would have streaks if only the height at `p.x` counted. The pieces are the same for all pixels.
fn to_line(p: vec2<f32>, far: f32, shape: vec2<i32>, jolt: f32) -> f32 {
    let first = floor(p.x / PIECE) - f32(PIECES / 2 - 1);
    var before = NO_CORNERS;
    var now = NO_CORNERS;
    var a = vec2<f32>(0.0);
    var nearest = 10.0;
    for (var i = 0; i <= PIECES; i++) {
        var b = vec2<f32>((first + f32(i)) * PIECE, 0.0);
        // As `line`.
        let x = b.x * CORNERS + 9.0;
        var bends = zigzag_along(&now, x, shape.y);
        if jolt < 1.0 {
            bends = mix(zigzag_along(&before, x, shape.x), bends, jolt);
        }
        b.y = sway(b.x, far, bends);
        if i > 0 {
            let side = b - a;
            let to = p - a;
            nearest = min(nearest, length(to - side * saturate(dot(to, side) / dot(side, side))));
        }
        a = b;
    }
    return nearest;
}

/// The light of a bolt, premultiplied: a white core that glows in the colour of the gem.
fn plasma(distance: f32, width: f32) -> vec4<f32> {
    let core = 1.0 - smoothstep(0.3 * width, 1.2 * width, distance);
    let glow = exp(-distance / (1.9 * width));
    let color = mix(tint.rgb, vec3<f32>(1.0), 0.12) * glow * 1.2;
    return vec4<f32>(mix(color, vec3<f32>(1.0), core), max(core, 0.45 * glow));
}

/// The bolt, a strand beside it and a fork. `left` goes from 1 to 0 as it fades, and `strike` as it
/// calms down.
fn lightning(p: vec2<f32>, far: f32, age: f32, seed: i32, left: f32, strike: f32) -> vec4<f32> {
    // The shape it had and the one it takes. Mostly at rest.
    let beat = age / SHAPE;
    let step = i32(floor(beat));
    let shape = vec2<i32>(step - 1, step) * 1009 + seed * 40;
    // It has no shape to come from when it strikes.
    let jolt = select(smoothstep(0.0, JOLT, fract(beat)), 1.0, beat < 1.0);

    // Thinner as it dies, as a grey bolt would look like smoke.
    let width = WIDTH * (CALM + STRIKE * strike) * (0.25 + 0.75 * left);
    var light = plasma(to_line(p, far, shape, jolt), width);
    // A thinner strand that parts from it and joins it again.
    let strand = line(p.x, far, 0, shape, jolt) + 0.45 * line(p.x, far, 300, shape, jolt);
    light = max(light, plasma(abs(p.y - strand), 0.38 * width));

    // A fork that leads nowhere. It is only there for the strike.
    let forking = smoothstep(0.1, 0.5, strike);
    if forking > 0.0 {
        let one = vec2<i32>(shape.y, seed + 600);
        let root = far * (0.25 + 0.4 * hash(one));
        let side = select(-1.0, 1.0, hash(one + vec2<i32>(0, 50)) > 0.5);
        let base = vec2<f32>(root, line(root, far, 0, shape, jolt));
        let tip = base + vec2<f32>(0.40, side * (0.22 + 0.2 * hash(one + vec2<i32>(0, 90))));
        let fork = bolt(p, base, tip, 0.22, 0.0, shape.y + 77);
        light = max(light, plasma(fork.x, 0.42 * width * (1.0 - 0.8 * fork.y)) * forking);
    }
    return light;
}

@fragment
fn fragment(in: Varyings) -> @location(0) vec4<f32> {
    let p = in.at;
    // Gone before the edges of the quad.
    let beyond = max(max(-p.x, p.x - in.far), 0.0);
    let inside = (1.0 - smoothstep(0.75, 0.98, abs(p.y))) * (1.0 - smoothstep(0.75, 0.98, beyond));
    if inside <= 0.0 {
        return vec4<f32>(0.0);
    }
    // Of the bolt, and then of the flash of the gem as it breaks.
    let left = 1.0 - saturate(in.age / timing.z);
    let after = saturate((in.age - timing.x) / timing.y);
    // Jumps to 1 as it strikes, and dies down.
    let strike = exp(-in.age / CALMING);
    // Creeps up, and is at its height just before the gem breaks.
    let tension = pow(saturate(in.age / timing.x), 3.0);

    // Only between the two gems, and gone before the gem breaks.
    let ends = smoothstep(-0.10, 0.04, p.x) * (1.0 - smoothstep(in.far - 0.04, in.far + 0.10, p.x));
    let shown = ends * smoothstep(0.0, 0.5, left);
    var light = vec4<f32>(0.0);
    if shown > 0.0 {
        light = lightning(p, in.far, in.age, in.seed, left, strike) * shown;
    }

    // The gem, lit up as it is struck, and then charging.
    let to_gem = vec2<f32>(p.x - in.far, p.y);
    let r = length(to_gem);
    var glow = tint.rgb * (0.25 + 1.1 * strike + 1.1 * tension) * exp(-6.0 * r * r);
    // Where the bolts meet.
    glow += vec3<f32>(0.3 + 1.0 * strike + 1.1 * tension) * exp(-45.0 * r * r);
    // One that does not charge is only lit for as long as the bolt is there.
    glow *= mix(strike, (1.0 - after) * (1.0 - after), in.charges);
    if after > 0.0 && in.charges > 0.0 {
        // A star with four points.
        let star = saturate(1.0 - sqrt(abs(to_gem.x) * 1.1) - sqrt(abs(to_gem.y) * 1.1));
        glow += (0.4 + tint.rgb) * (2.5 * star + 1.1 * exp(-9.0 * r * r)) * (1.0 - after) * (1.0 - after);
    }
    light += vec4<f32>(glow, 0.0);
    return to_output(light * inside * tint.w);
}
