// The lightning around a lightning gem: sparks that flicker along its edge, single strands that
// jolt straight out of it, one after another, and arcs that wrap around it from one place on
// the edge to another. There is no glow around the gem, which would drown them. The lightning
// on the gem itself is in gem.wesl. This is drawn in front of the gem.
//
// Space: as in gem.wesl, 1 unit is half a cell.

import bevy_sprite_render::mesh2d::{vertex_input::Vertex, view_bindings::globals};
import openjeweled::bolt::{dim, electric, zigzag_ring};
import openjeweled::common::{hash, to_output};
import openjeweled::gem::aura::{aura_vertex, edge, edge_toward, from_gem};

/// The strands are animated in steps, like a drawing, as smooth motion would not look like
/// lightning. This is how many steps there are per second, how many there are for each strand,
/// and for how many of them it is seen. It comes at a random moment among its steps, so the
/// wait for the next one varies from nothing to twice the steps that are left over.
const STEP_RATE: f32 = 12.0;
const STEPS: i32 = 12;
const STEPS_SEEN: i32 = 6;
/// How far a strand reaches from the edge of the gem, how far it strays from the straight line,
/// and how thick it is at the root.
const SHORTEST: f32 = 0.80;
const LONGEST: f32 = 1.15;
const SWAY: f32 = 0.36;
/// How much of that changes with every step, 0 to 1. The rest stays for as long as it is seen.
const JERK: f32 = 0.55;
/// How many straight pieces a strand has.
const PIECES: i32 = 7;
const WIDTH: f32 = 0.062;
/// How often a fainter strand comes out on the other side as well, 0 to 1.
const ECHO: f32 = 0.45;
/// How many arcs can wrap around the gem at a time, and the steps of each, as above. The points of the
/// arcs come from the vertex shader, so to change WRAPS or WRAP_PIECES, change `Varyings` as well.
const WRAPS: i32 = 2;
const WRAP_STEPS: i32 = 17;
const WRAP_STEPS_SEEN: i32 = 8;
/// How far round the gem an arc goes, in radians, how far its middle is from the edge, and how
/// thick it is.
const WRAP_SHORTEST: f32 = 1.3;
const WRAP_LONGEST: f32 = 2.6;
const WRAP_LIFT: f32 = 0.34;
const WRAP_WIDTH: f32 = 0.048;
const WRAP_PIECES: i32 = 9;
/// Nothing is drawn farther from the middle than this, as the quad ends there.
const LIMIT: f32 = 2.15;
/// How many corners the rim has, and how far it strays from the gem.
const RIM_CORNERS: i32 = 28;
const RIM: f32 = 0.08;
const TAU: f32 = 6.2831853;

struct Varyings {
    @builtin(position) position: vec4<f32>,
    @location(0) local: vec2<f32>,
    /// The number of the gem.
    @location(1) @interpolate(flat) gem: u32,
    @location(2) world_y: f32,
    /// The points of each arc, two in each. They are the same for all pixels, and slow to work out.
    @location(3) @interpolate(flat) wrap_0a: vec4<f32>,
    @location(4) @interpolate(flat) wrap_0b: vec4<f32>,
    @location(5) @interpolate(flat) wrap_0c: vec4<f32>,
    @location(6) @interpolate(flat) wrap_0d: vec4<f32>,
    @location(7) @interpolate(flat) wrap_0e: vec4<f32>,
    @location(8) @interpolate(flat) wrap_1a: vec4<f32>,
    @location(9) @interpolate(flat) wrap_1b: vec4<f32>,
    @location(10) @interpolate(flat) wrap_1c: vec4<f32>,
    @location(11) @interpolate(flat) wrap_1d: vec4<f32>,
    @location(12) @interpolate(flat) wrap_1e: vec4<f32>,
}

@vertex
fn vertex(vertex: Vertex) -> Varyings {
    let aura = aura_vertex(vertex, vertex.instance_index);
    var out: Varyings;
    out.position = aura.position;
    out.local = aura.local;
    out.gem = aura.gem;
    out.world_y = aura.world_y;
    let gem = gem_key(aura.gem);
    let first = wrap_at(0, gem);
    if first.step >= 0 {
        out.wrap_0a = vec4<f32>(wrap_point(first, 0), wrap_point(first, 1));
        out.wrap_0b = vec4<f32>(wrap_point(first, 2), wrap_point(first, 3));
        out.wrap_0c = vec4<f32>(wrap_point(first, 4), wrap_point(first, 5));
        out.wrap_0d = vec4<f32>(wrap_point(first, 6), wrap_point(first, 7));
        out.wrap_0e = vec4<f32>(wrap_point(first, 8), wrap_point(first, 9));
    }
    let second = wrap_at(1, gem);
    if second.step >= 0 {
        out.wrap_1a = vec4<f32>(wrap_point(second, 0), wrap_point(second, 1));
        out.wrap_1b = vec4<f32>(wrap_point(second, 2), wrap_point(second, 3));
        out.wrap_1c = vec4<f32>(wrap_point(second, 4), wrap_point(second, 5));
        out.wrap_1d = vec4<f32>(wrap_point(second, 6), wrap_point(second, 7));
        out.wrap_1e = vec4<f32>(wrap_point(second, 8), wrap_point(second, 9));
    }
    return out;
}

/// What all randomness of a gem starts from.
fn gem_key(gem: u32) -> i32 {
    return i32(gem % 9973u) * 64;
}

fn way(angle: f32) -> vec2<f32> {
    return vec2<f32>(cos(angle), sin(angle));
}

/// What step a bolt is at, from 0, or -1 while it is not seen, and how many came before it.
/// `count` is the steps so far; each bolt gets `steps` of them, and is seen for `seen`.
fn step_of(count: i32, steps: i32, seen: i32, key: i32) -> vec2<i32> {
    let before = count / steps;
    let wait = i32(hash(vec2<i32>(before, key + 40000)) * f32(steps - seen + 1));
    let step = count % steps - min(wait, steps - seen);
    return vec2<i32>(select(-1, step, step >= 0 && step < seen), before);
}

/// From -1 to 1.
fn either_way(one: vec2<i32>) -> f32 {
    return 2.0 * hash(one) - 1.0;
}

/// The distance from `p` to the line from `a` to `b`, measured in widths of the line, which
/// goes from `width_a` to `width_b`.
fn widths_away(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>, width_a: f32, width_b: f32) -> f32 {
    let line = b - a;
    let along = saturate(dot(p - a, line) / max(dot(line, line), 0.00001));
    return distance(p, a + along * line) / mix(width_a, width_b, along);
}

/// The light of a line at this many widths from it: cyan, and white hot in the middle.
fn hot_line(widths: f32) -> vec4<f32> {
    let hot = 1.0 - smoothstep(0.15, 0.65, widths);
    let tint = mix(vec3<f32>(0.30, 0.88, 1.0), vec3<f32>(1.0), hot);
    return electric(widths, 1.0) * vec4<f32>(tint, 1.0);
}

/// One strand, from the edge of the gem in the direction of `angle`. `step` counts from 0.
fn strand(p: vec2<f32>, angle: f32, reach: f32, step: i32, seed: i32) -> vec4<f32> {
    let there = edge_toward(way(angle));
    // Straight away from the side it is on, but at a corner between its two sides.
    let out = normalize(there.zw + 0.8 * way(angle));
    let aside = vec2<f32>(-out.y, out.x);
    let root = there.xy - 0.05 * out;
    let long = min(reach, LIMIT - 0.30 - max(abs(root.x), abs(root.y)));
    let now = seed + 97 * (step + 1);

    // It gets half way in the first step.
    let pieces = select(PIECES, PIECES / 2, step == 0);
    var nearest = 100.0;
    var from_point = root;
    var from_width = WIDTH;
    for (var i = 1; i <= pieces; i++) {
        let kept = vec2<i32>(i, seed);
        let fresh = vec2<i32>(i, now);
        // Uneven pieces, that stray farther the farther out they are.
        let along = (f32(i) + 0.38 * mix(either_way(kept + 300), either_way(fresh + 300), JERK))
            / f32(PIECES);
        let stray = SWAY * mix(either_way(kept), either_way(fresh), JERK) * (0.45 + 0.55 * along);
        let point = root + long * along * out + stray * aside;
        // Thick and thin by turns, and a fine point at the end.
        let width = WIDTH * (1.0 - 0.8 * f32(i) / f32(pieces)) * (0.7 + 0.6 * hash(fresh + 700));
        nearest = min(nearest, widths_away(p, from_point, point, from_width, width));

        // A short fork, at another corner in every step.
        if hash(fresh + 900) < 0.22 && i < pieces {
            let side = select(-1.0, 1.0, stray > 0.0);
            let fork = point + long * (0.10 + 0.14 * hash(fresh + 1100))
                * normalize(out + side * (0.5 + 0.7 * hash(fresh + 1300)) * aside);
            nearest = min(nearest, widths_away(p, point, fork, 0.6 * width, 0.15 * WIDTH));
        }
        from_point = point;
        from_width = width;
    }
    return hot_line(nearest);
}

/// The strand of this moment, and sometimes its echo.
fn jolt(p: vec2<f32>, gem: i32) -> vec4<f32> {
    // Gems do not strike together.
    let count = i32(floor(globals.time * STEP_RATE + 97.0 * hash(vec2<i32>(gem, 3))));
    let at = step_of(count, STEPS, STEPS_SEEN, gem);
    let step = at.x;
    if step < 0 {
        return vec4<f32>(0.0);
    }
    let one = vec2<i32>(at.y, gem);
    let seed = gem + 2003 * (one.x % 5000);
    // Steps on by about a third of a turn, so that it never strikes the same place twice in a row.
    let angle = TAU * (0.382 * f32(one.x % 1000) + 0.16 * hash(one));
    let reach = mix(SHORTEST, LONGEST, hash(one + vec2<i32>(0, 11000)));
    // Full at first, then it stutters, and the last step is faint.
    var strength = 1.0;
    if step == STEPS_SEEN - 1 {
        strength = 0.45;
    } else if step > 1 {
        strength = 0.82 + 0.18 * hash(vec2<i32>(count, gem + 19));
    }
    var light = dim(strand(p, angle, reach, step, seed), strength);
    if hash(one + vec2<i32>(0, 13000)) < ECHO {
        let other = angle + 0.5 * TAU + 0.8 * (hash(one + vec2<i32>(0, 17000)) - 0.5);
        light = max(light, dim(strand(p, other, 0.6 * reach, step, seed + 400), 0.7 * strength));
    }
    return light;
}

/// An arc that leaves the edge of the gem, wraps around a part of it, and lands on it again, at this
/// moment.
struct Wrap {
    /// As in `step_of`.
    step: i32,
    count: i32,
    key: i32,
    /// For what stays for as long as it is seen, and for what changes with every step.
    seed: i32,
    now: i32,
    /// Where it starts and how far it goes, in radians.
    start: f32,
    span: f32,
}

fn wrap_at(index: i32, gem: i32) -> Wrap {
    var out: Wrap;
    let key = gem + 11 + index;
    // They take turns.
    let offset = 97.0 * hash(vec2<i32>(gem, 5)) + f32(index * WRAP_STEPS) / f32(WRAPS);
    let count = i32(floor(globals.time * STEP_RATE + offset));
    let at = step_of(count, WRAP_STEPS, WRAP_STEPS_SEEN, key);
    out.step = at.x;
    out.count = count;
    out.key = key;
    let one = vec2<i32>(at.y, key);
    out.seed = key + 2003 * (one.x % 5000);
    out.now = out.seed + 97 * (at.x + 1);
    let direction = select(-1.0, 1.0, hash(one + vec2<i32>(0, 400)) > 0.5);
    out.span = direction * mix(WRAP_SHORTEST, WRAP_LONGEST, hash(one + vec2<i32>(0, 500)));
    // Opposite the last one, and creeping on around the gem with every step.
    out.start = TAU * (0.5 * f32(one.x % 2 + index) + 0.45 * hash(one)) + 0.07 * f32(at.x) * direction;
    return out;
}

/// Whether point `i` of an arc is on the edge of the gem.
fn is_wrap_end(i: i32) -> bool {
    return i == 0 || i == WRAP_PIECES;
}

/// How far along the arc its point `i` is, 0 to 1.
fn wrap_along(arc: Wrap, i: i32) -> f32 {
    let uneven = 0.35 * mix(either_way(vec2<i32>(i, arc.seed) + 300), either_way(vec2<i32>(i, arc.now) + 300), JERK);
    return (f32(i) + select(uneven, 0.0, is_wrap_end(i))) / f32(WRAP_PIECES);
}

/// Where point `i` of an arc is.
fn wrap_point(arc: Wrap, i: i32) -> vec2<f32> {
    let along = wrap_along(arc, i);
    let out = way(arc.start + arc.span * along);
    // Leaves the edge steeply, then runs beside it.
    let lift = WRAP_LIFT * pow(max(sin(0.5 * TAU * along), 0.0), 0.6)
        * (1.0 + 0.75 * mix(either_way(vec2<i32>(i, arc.seed)), either_way(vec2<i32>(i, arc.now)), JERK));
    return edge_toward(out).xy + select(lift, -0.04, is_wrap_end(i)) * out;
}

/// The light of an arc with these points.
fn wrap(p: vec2<f32>, index: i32, gem: i32, points: array<vec4<f32>, 5>) -> vec4<f32> {
    let arc = wrap_at(index, gem);
    let step = arc.step;
    if step < 0 {
        return vec4<f32>(0.0);
    }
    var pairs = points;

    // Like a strand, it needs a step to get there. At the end it lets go of where it began.
    let last = select(WRAP_PIECES, WRAP_PIECES / 2, step == 0);
    let first = select(0, WRAP_PIECES / 2, step == WRAP_STEPS_SEEN - 1);
    var nearest = 100.0;
    var from_point = vec2<f32>(0.0);
    var from_width = WRAP_WIDTH;
    for (var i = first; i <= last; i++) {
        let fresh = vec2<i32>(i, arc.now);
        let is_end = is_wrap_end(i);
        let pair = pairs[i / 2];
        let point = select(pair.xy, pair.zw, i % 2 == 1);
        let width = WRAP_WIDTH * (0.65 + 0.6 * hash(fresh + 700)) * select(1.0, 0.5, is_end);
        if i > first {
            nearest = min(nearest, widths_away(p, from_point, point, from_width, width));
            // Now and then a spark flies off outwards.
            if hash(fresh + 900) < 0.12 && !is_end {
                let out = way(arc.start + arc.span * wrap_along(arc, i));
                let tip = point + 0.22 * normalize(out + 0.6 * either_way(fresh + 1100) * vec2<f32>(-out.y, out.x));
                nearest = min(nearest, widths_away(p, point, tip, 0.6 * width, 0.15 * WRAP_WIDTH));
            }
        }
        from_point = point;
        from_width = width;
    }
    let strength = select(0.80 + 0.20 * hash(vec2<i32>(arc.count, arc.key)), 0.5, step == WRAP_STEPS_SEEN - 1);
    return dim(hot_line(nearest), strength);
}

/// The sparks along the edge: short pieces of a jagged line around the gem. `away` is the
/// distance from the gem.
fn rim(p: vec2<f32>, away: f32, seed: i32) -> vec4<f32> {
    let around = p - edge.middle;
    let turn = atan2(around.y, around.x) / TAU + 0.5;
    var light = vec4<f32>(0.0);
    for (var i = 0; i < 2; i++) {
        let shape = seed + 500 * i + i32(floor(globals.time * 12.0 + 0.5 * f32(i))) % 1000;
        // Dark in most places.
        let strength = 2.4 * zigzag_ring(turn, 9, shape + 21) - 0.1;
        if strength <= 0.0 {
            continue;
        }
        let off = 0.75 * zigzag_ring(turn, RIM_CORNERS, shape)
            + 0.25 * zigzag_ring(turn, 3 * RIM_CORNERS, shape + 9);
        light = max(light, dim(electric(abs(away - RIM * (0.42 + off)), 0.015), saturate(strength)));
    }
    return light;
}

@fragment
fn fragment(in: Varyings) -> @location(0) vec4<f32> {
    if in.world_y > edge.top {
        discard;
    }
    let p = in.local;
    let gem = gem_key(in.gem);
    let away = length(from_gem(p));
    // Not on the gem, where the distance is 0 all over.
    if away <= 0.0 {
        discard;
    }
    let outside = smoothstep(0.0, 0.02, away);

    var light = max(rim(p, away, gem), jolt(p, gem));
    light = max(light, wrap(p, 0, gem, array<vec4<f32>, 5>(in.wrap_0a, in.wrap_0b, in.wrap_0c, in.wrap_0d, in.wrap_0e)));
    light = max(light, wrap(p, 1, gem, array<vec4<f32>, 5>(in.wrap_1a, in.wrap_1b, in.wrap_1c, in.wrap_1d, in.wrap_1e)));
    light *= outside;
    return to_output(light * (1.0 - smoothstep(LIMIT - 0.16, LIMIT, max(abs(p.x), abs(p.y)))));
}
