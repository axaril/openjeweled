// One leap of the lightning from a hypercube: from there, or from a gem that it has reached, to the
// next gem. A white bolt that glows in the colour of the gem. It is there at once, thick and
// bright, then holds, thin, while the gem charges. With each later wave, which come
// faster and faster, it flares up again. After
// the last it holds until the gem breaks, with a flash.
//
// Space: 1 unit is a cell, x along the bolt, which starts at 0.

import bevy_sprite_render::mesh2d::{
    functions as mesh_functions,
    vertex_input::{Vertex, decompress_vertex},
};
import openjeweled::bolt::{bolt, zigzag};
import openjeweled::common::{hash, to_output};

// Must match CELL in layout.rs.
const CELL: f32 = 128.0;
/// How far the quad goes beyond both ends, and to either side.
const MARGIN: f32 = 1.0;
/// How long it keeps one shape, as a part of the whole, and which part of that time it takes to jolt
/// into it.
const SHAPE: f32 = 0.063;
const JOLT: f32 = 0.22;
/// How thick it is while it holds, and how much thicker when it strikes and when a later wave does,
/// as parts of WIDTH.
const CALM: f32 = 0.45;
const STRIKE: f32 = 1.5;
const ECHO: f32 = 0.55;
/// How fast it calms down, as a part of the whole.
const CALMING: f32 = 0.030;
/// How thick it is, in cells.
const WIDTH: f32 = 0.055;
/// How far it strays from the straight line, for each cell of its length and at most.
const SWAY: f32 = 0.30;
const MOST_SWAY: f32 = 0.75;
/// How many corners it has in a cell.
const CORNERS: f32 = 1.5;
/// The bolt is made of straight pieces this long, and so many of them are looked at for a pixel.
const PIECE: f32 = 0.06;
const PIECES: i32 = 10;

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> tint: vec4<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var<uniform> timing: vec4<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var<uniform> pace: vec4<f32>;

struct Varyings {
    @builtin(position) position: vec4<f32>,
    @location(0) at: vec2<f32>,
    /// How long the bolt is.
    @location(1) @interpolate(flat) far: f32,
    @location(2) @interpolate(flat) progress: f32,
    /// The wave that it is part of, and 1 if the lightning goes on from the gem.
    @location(3) @interpolate(flat) wave: f32,
    @location(4) @interpolate(flat) branches: f32,
    /// The progress at which the gem breaks.
    @location(5) @interpolate(flat) hit: f32,
    @location(6) @interpolate(flat) seed: i32,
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
    out.progress = f32(tag & 0xffffu) / 65535.0;
    out.wave = f32((tag >> 16u) & 63u);
    out.branches = f32((tag >> 22u) & 1u);
    out.hit = 0.4 + f32((tag >> 23u) & 63u) / 63.0 * 0.6;
    out.seed = i32(tag >> 29u) * 13 + i32(out.wave) * 7;
    return out;
}

/// How far to the side the bolt is at `x`. It starts and ends in the middle of a gem.
fn line(x: f32, far: f32, salt: i32, shape: vec2<i32>, jolt: f32) -> f32 {
    let along = saturate(x / far);
    let loose = min(5.0 * along * (1.0 - along), 1.0);
    let bends = mix(
        zigzag(x * CORNERS + 9.0, shape.x + salt),
        zigzag(x * CORNERS + 9.0, shape.y + salt),
        jolt,
    );
    return 2.0 * min(SWAY * far, MOST_SWAY) * bends * loose;
}

/// How far `p` is from the bolt. Measured to short straight pieces of it on either side, as the glow
/// would have streaks if only the height at `p.x` counted. The pieces are the same for all pixels.
fn to_line(p: vec2<f32>, far: f32, shape: vec2<i32>, jolt: f32) -> f32 {
    let first = floor(p.x / PIECE) - f32(PIECES / 2 - 1);
    var a = vec2<f32>(first * PIECE, 0.0);
    a.y = line(a.x, far, 0, shape, jolt);
    var nearest = 10.0;
    for (var i = 1; i <= PIECES; i++) {
        var b = vec2<f32>((first + f32(i)) * PIECE, 0.0);
        b.y = line(b.x, far, 0, shape, jolt);
        let side = b - a;
        let to = p - a;
        nearest = min(nearest, length(to - side * saturate(dot(to, side) / dot(side, side))));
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

/// The progress at which a wave strikes. They speed up.
fn strikes_at(wave: f32) -> f32 {
    return mix(pace.x, pace.y, 1.0 - pow(max(1.0 - wave / pace.w, 0.0), pace.z));
}

@fragment
fn fragment(in: Varyings) -> @location(0) vec4<f32> {
    let p = in.at;
    let t = in.progress;
    let own = t - strikes_at(in.wave);
    if own < 0.0 {
        discard;
    }
    // How many waves there have been, by the inverse of `strikes_at`.
    let to_go = saturate((pace.y - t) / (pace.y - pace.x));
    let clock = pace.w * (1.0 - pow(to_go, 1.0 / pace.z));
    let after = saturate((t - in.hit) / timing.x);
    let left = (1.0 - after) * (1.0 - after);

    // The latest wave, and how much of the wait after it is over. The last waits for the gem.
    let latest = floor(clock);
    let last = strikes_at(latest);
    let next = select(strikes_at(latest + 1.0), in.hit, latest == pace.w);
    let waited = saturate((t - last) / max(next - last, 0.001));
    // Both jump to 1 and die down: as this bolt strikes, and as any wave does.
    let strike = exp(-own / CALMING);
    let echo = timing.y * exp(-(t - last) / CALMING);
    // Creeps up, and is at its height just before the next.
    let tension = waited * waited * waited * select(timing.y, 1.0, latest == pace.w);

    // The shape it had and the one it takes. Mostly at rest.
    let beat = own / SHAPE;
    let step = i32(floor(beat));
    let shape = vec2<i32>(step - 1, step) * 1009 + in.seed * 40;
    // It has no shape to come from when it strikes.
    let jolt = select(smoothstep(0.0, JOLT, fract(beat)), 1.0, beat < 1.0);

    // Thinner as it dies, as a grey bolt would look like smoke.
    let kick = max(STRIKE * strike, ECHO * echo);
    let width = WIDTH * (CALM + kick + 0.25 * tension) * (0.15 + 0.85 * left);
    let off = to_line(p, in.far, shape, jolt);
    var light = plasma(off, width);
    // A thinner strand that parts from it and joins it again.
    let strand = line(p.x, in.far, 0, shape, jolt) + 0.45 * line(p.x, in.far, 300, shape, jolt);
    light = max(light, plasma(abs(p.y - strand), 0.38 * width));
    // A fork that leads nowhere.
    let one = vec2<i32>(shape.y, in.seed + 600);
    let root = in.far * (0.25 + 0.4 * hash(one));
    let side = select(-1.0, 1.0, hash(one + vec2<i32>(0, 50)) > 0.5);
    let base = vec2<f32>(root, line(root, in.far, 0, shape, jolt));
    let tip_of_fork = base + vec2<f32>(0.40, side * (0.22 + 0.2 * hash(one + vec2<i32>(0, 90))));
    let fork = bolt(p, base, tip_of_fork, 0.22, 0.0, shape.y + 77);
    let forked = plasma(fork.x, 0.42 * width * (1.0 - 0.8 * fork.y));

    // Only between the two gems. The fork is only there for the strike.
    let ends = smoothstep(-0.10, 0.04, p.x) * (1.0 - smoothstep(in.far - 0.04, in.far + 0.10, p.x));
    light = max(light, forked * smoothstep(0.1, 0.5, strike)) * ends * left;

    // The gem, lit up as it is struck, and then charging. The most if it is about to pass it on.
    let to_gem = vec2<f32>(p.x - in.far, p.y);
    let r = length(to_gem);
    let struck = max(strike, 0.35 * echo);
    let charge = tension * (0.6 + 0.6 * in.branches);
    var glow = tint.rgb * (0.25 + 1.1 * struck + charge) * exp(-6.0 * r * r);
    // Where the bolts meet.
    glow += vec3<f32>(0.3 + 1.0 * struck + charge) * exp(-45.0 * r * r);
    if after > 0.0 {
        // A star with four points.
        let star = saturate(1.0 - sqrt(abs(to_gem.x) * 1.1) - sqrt(abs(to_gem.y) * 1.1));
        glow += (0.4 + tint.rgb) * (2.5 * star + 1.1 * exp(-9.0 * r * r));
    }
    light += vec4<f32>(glow * left, 0.0);

    // Gone before the edges of the quad.
    let beyond = max(max(-p.x, p.x - in.far), 0.0);
    let inside = (1.0 - smoothstep(0.75, 0.98, abs(p.y))) * (1.0 - smoothstep(0.75, 0.98, beyond));
    return to_output(light * inside * tint.w);
}
