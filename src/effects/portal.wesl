// Bends the finished picture out of shape while one scene takes the place of another, in one of three
// ways. As in a kaleidoscope, mirrors slide in and fold it into a turning star, which becomes coloured
// glass, and they unfold the next one. Or a hole opens in the middle, and the picture whirls into it
// and out again. Or it rushes past the player, between streaks of light, and the next one comes up from
// afar. In the last two all is dark in between.
//
// Space: 1 unit is half the height of the picture, with the origin in its middle and y down.

import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;
import openjeweled::common::{hash, noise};

const TAU: f32 = 6.2831853;

/// How strongly the hole pulls, which makes it larger, and how far from its middle that is evened out.
const PULL: f32 = 2.4;
const CORE: f32 = 0.18;
/// How far the picture is turned near the hole, in radians, and how quickly that falls off.
const TWIST: f32 = 5.0;
const TWIST_FALLOFF: f32 = 0.85;
/// How bright the ring of light around the hole and the arms inside it are.
const RING_LIGHT: f32 = 0.75;
const ARM_LIGHT: f32 = 0.4;

/// How near the old picture comes, as the part of it that is left in view, and how much smaller the
/// new one is at first.
const NEAREST: f32 = 0.88;
const FARTHEST: f32 = 5.0;
/// Streaks of light: how many in a circle, how far they fly and how bright they are.
const STREAKS: f32 = 90.0;
const STREAK_SPEED: f32 = 2.6;
const STREAK_LIGHT: f32 = 1.3;

/// The mirrors of the kaleidoscope. Each doubles the points of the star: 4 make 16 wedges. They come
/// one after another: how much later each does, and how long it takes to get to the middle.
const MIRRORS: i32 = 4;
const MIRROR_DELAY: f32 = 0.13;
const MIRROR_TIME: f32 = 0.55;
/// How far the star turns until it is complete, in radians. Twice this must be a multiple of an eighth
/// of a turn, as the star starts over from the other side when the scene changes.
const STAR_TURN: f32 = 1.1780972;
/// How far the picture turns behind the mirrors, and how much of it comes into view.
const INNER_TURN: f32 = 2.2;
const STAR_ZOOM: f32 = 0.35;
/// How brightly the mirrors gleam where they meet the picture, and how wide that is.
const GLEAM: f32 = 0.35;
const GLEAM_WIDTH: f32 = 0.012;
/// When the glass starts to take the place of the picture and when it has, how small its pieces are and
/// how bright they are.
const GLASS_FROM: f32 = 0.55;
const GLASS_FULL: f32 = 0.95;
const GLASS_DETAIL: f32 = 4.0;
const GLASS_LIGHT: f32 = 0.75;
const KALEIDOSCOPE_SMEAR: f32 = 0.05;

/// How far the picture is smeared along its way, compared with the amount, and in how many steps.
/// The steps go from red to blue.
const SMEAR: f32 = 0.16;
const STEPS: i32 = 10;
/// When the picture starts to get dark, and when it is.
const DUSK: f32 = 0.62;
const NIGHT: f32 = 0.98;

struct Portal {
    /// The colour of the light.
    light: vec4<f32>,
    /// From 0, for an untouched picture, to 1, when nothing of it is left.
    amount: f32,
    /// 1 while it closes, and -1 while it opens.
    way: f32,
    /// Which way it turns: 1 or -1.
    turn: f32,
    /// As the constants below.
    kind: u32,
}

const RUSH: u32 = 1u;
const KALEIDOSCOPE: u32 = 2u;

@group(0) @binding(0) var picture: texture_2d<f32>;
@group(0) @binding(2) var<uniform> portal: Portal;

/// The picture between pixels, and black beyond its edges.
fn sample(p: vec2<f32>, size: vec2<f32>, soft: f32) -> vec3<f32> {
    let uv = p * size.y / size * 0.5 + 0.5;
    let inside = min(uv, 1.0 - uv);
    let edge = min(inside.x, inside.y);
    if edge <= 0.0 {
        return vec3<f32>(0.0);
    }
    let last = vec2<i32>(size) - 1;
    let at = uv * size - 0.5;
    let corner = vec2<i32>(floor(at));
    let part = fract(at);
    let low = clamp(corner, vec2<i32>(0), last);
    let high = clamp(corner + 1, vec2<i32>(0), last);
    let color = mix(
        mix(textureLoad(picture, low, 0), textureLoad(picture, vec2<i32>(high.x, low.y), 0), part.x),
        mix(textureLoad(picture, vec2<i32>(low.x, high.y), 0), textureLoad(picture, high, 0), part.x),
        part.y,
    );
    // The edge must not be seen to come in.
    return color.rgb * smoothstep(0.0, max(soft, 0.0001), edge);
}

fn turned(p: vec2<f32>, angle: f32) -> vec2<f32> {
    let c = cos(angle);
    let s = sin(angle);
    return vec2<f32>(c * p.x - s * p.y, s * p.x + c * p.y);
}

/// The same, but beyond its edges the picture is mirrored.
fn sample_mirrored(p: vec2<f32>, size: vec2<f32>) -> vec3<f32> {
    let uv = p * size.y / size * 0.5 + 0.5;
    let folded = clamp(1.0 - abs(uv - 2.0 * floor(uv * 0.5) - 1.0), vec2<f32>(0.0001), vec2<f32>(0.9999));
    return sample((folded * 2.0 - 1.0) * size / size.y, size, 0.0);
}

/// A place folded by the mirrors, and how much they gleam there.
struct Folded {
    p: vec2<f32>,
    gleam: f32,
}

/// Each mirror comes in from beyond the picture, and shows what is on one side of it on the other as
/// well. At 0 they are all out of sight. `reach` is from the middle to a corner.
fn fold(start: vec2<f32>, amount: f32, reach: f32) -> Folded {
    var out: Folded;
    out.p = turned(start, portal.turn * portal.way * STAR_TURN * amount * amount);
    out.gleam = 0.0;
    // Each halves the wedge that the ones before have left.
    var facing = array<vec2<f32>, MIRRORS>(
        vec2<f32>(1.0, 0.0),
        vec2<f32>(0.0, 1.0),
        vec2<f32>(0.70710678, -0.70710678),
        vec2<f32>(0.38268343, -0.92387953),
    );
    for (var i = 0; i < MIRRORS; i++) {
        let start_at = f32(i) * MIRROR_DELAY;
        let come = smoothstep(start_at, start_at + MIRROR_TIME, amount);
        let beyond = dot(out.p, facing[i]) - (reach + 0.05) * (1.0 - come);
        out.p -= 2.0 * max(beyond, 0.0) * facing[i];
        let off = beyond / GLEAM_WIDTH;
        out.gleam += exp(-off * off) * smoothstep(0.0, 0.2, come);
    }
    return out;
}

/// The place in the picture that is seen where the mirrors have folded to `p`.
fn behind_mirrors(p: vec2<f32>, amount: f32) -> vec2<f32> {
    let power = amount * amount;
    return turned(p, portal.way * INNER_TURN * power) * (1.0 - STAR_ZOOM * power);
}

/// Three-cornered pieces of glass in the colours of the gems, that tumble as `clock` runs.
fn glass(p: vec2<f32>, clock: f32) -> vec3<f32> {
    let q = turned(p, 1.3 * clock) * GLASS_DETAIL + vec2<f32>(0.9, 0.6) * clock + 20.0;
    // A grid of squares, slanted, with each cut in two.
    let slanted = vec2<f32>(q.x - 0.57735 * q.y, 1.1547 * q.y);
    let cell = vec2<i32>(floor(slanted));
    let part = fract(slanted);
    let upper = part.x + part.y > 1.0;
    let corner = select(part, 1.0 - part, upper);
    let piece = vec2<i32>(2 * cell.x + select(0, 1, upper), cell.y);
    let hue = hash(piece);
    let own = hash(piece + 57);
    let color = 0.5 + 0.5 * cos(TAU * (hue + vec3<f32>(0.0, 0.33, 0.67)));
    // Each is cut to a point in its middle, so its three facets differ in brightness.
    let third = 1.0 - corner.x - corner.y;
    let edge = min(min(corner.x, corner.y), third);
    let facet = select(select(0.45, 0.7, corner.y == edge), 1.0, corner.x == edge);
    let glint = 0.6 + 0.4 * sin(TAU * own + 5.0 * clock);
    let rim = 1.0 - smoothstep(0.0, 0.035, edge);
    return color * color * facet * glint * GLASS_LIGHT + 0.25 * rim * portal.light.rgb;
}

/// How far the hole has pulled what is seen at this distance from its middle.
fn pulled(r: f32, power: f32) -> f32 {
    return PULL * power / (r + CORE);
}

/// The place in the picture that is seen at `p`. `power` is 0 for `p` itself.
fn source(p: vec2<f32>, power: f32) -> vec2<f32> {
    if portal.kind == RUSH {
        if portal.way > 0.0 {
            return p * (1.0 - NEAREST * power);
        }
        return p * (1.0 + FARTHEST * power);
    }
    let r = length(p);
    let angle = portal.turn * portal.way * TWIST * power * exp(-TWIST_FALLOFF * r);
    return turned(p, angle) * (1.0 + pulled(r, power) / max(r, 0.001));
}

/// The light of the hole: a ragged ring where it swallows the picture, and arms that wind into it.
/// `clock` runs from -1 to 1 over the whole transition.
fn hole_light(p: vec2<f32>, power: f32, clock: f32) -> f32 {
    let r = length(p);
    // Wound up more towards the middle.
    let q = turned(p / max(r, 0.001), portal.turn * (2.2 * log(r + 0.05) - 3.5 * clock));
    let ragged = noise(q * 2.6 + 11.0) * 0.65 + noise(q * 7.0 + 5.0 * r + 31.0) * 0.35;
    let depth = pulled(r, power);
    let off = (depth - 0.95 - 0.5 * (ragged - 0.5)) / 0.34;
    let ring = exp(-off * off) * (0.35 + 1.3 * ragged * ragged);
    let arms = ragged * ragged * ragged * smoothstep(0.9, 2.2, depth) * exp(-0.8 * r);
    return RING_LIGHT * ring + ARM_LIGHT * arms;
}

/// Streaks that fly outwards, each at a moment and a speed of its own.
fn streaks(p: vec2<f32>, power: f32, clock: f32) -> f32 {
    let r = length(p);
    let across = (atan2(p.y, p.x) / TAU + 0.5) * STREAKS;
    let lane = i32(floor(across));
    let from_middle = abs(fract(across) - 0.5) * 2.0;
    let chance = hash(vec2<i32>(lane, 7));
    let own = hash(vec2<i32>(lane, 19));
    // The logarithm makes them longer and quicker the farther out they are.
    let along = fract(0.42 * log(r + 0.02) - STREAK_SPEED * (0.6 + 0.6 * own) * clock * 0.5 + own * 7.0);
    let streak = smoothstep(0.35, 0.95, along) * (1.0 - smoothstep(0.95, 1.0, along));
    let thin = exp(-6.0 * from_middle * from_middle) * smoothstep(0.35, 0.9, chance);
    return STREAK_LIGHT * streak * thin * smoothstep(0.04, 0.5, r) * smoothstep(0.02, 0.5, power);
}

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let original = textureLoad(picture, vec2<i32>(in.position.xy), 0);
    let amount = portal.amount;
    if amount <= 0.0 {
        return original;
    }
    let size = vec2<f32>(textureDimensions(picture));
    let p = (in.uv * 2.0 - 1.0) * size / size.y;
    let power = amount * amount;
    let clock = portal.way * (amount - 1.0);

    // Each step is a little farther along the way than the one before. Where in its step a pixel
    // looks is random, which hides that there are only a few.
    let jitter = hash(vec2<i32>(in.position.xy)) - 0.5;
    let is_kaleidoscope = portal.kind == KALEIDOSCOPE;
    let reach = length(size) / size.y;
    let soft = 0.16 * smoothstep(0.0, 0.25, power);
    var color = vec3<f32>(0.0);
    var total = vec3<f32>(0.0);
    for (var i = 0; i < STEPS; i++) {
        let hue = 2.0 * (f32(i) + 0.5) / f32(STEPS) - 1.0;
        let weight = vec3<f32>(max(-hue, 0.0), 1.0 - abs(hue), max(hue, 0.0)) + 0.12;
        let step = hue + 2.0 * jitter / f32(STEPS);
        if is_kaleidoscope {
            let along = amount * (1.0 + KALEIDOSCOPE_SMEAR * step);
            color += weight * sample_mirrored(behind_mirrors(fold(p, along, reach).p, along), size);
        } else {
            color += weight * sample(source(p, power * (1.0 + SMEAR * step)), size, soft);
        }
        total += weight;
    }
    color /= total;
    if is_kaleidoscope {
        let folded = fold(p, amount, reach);
        let shade = 1.0 - 0.3 * power * length(p) / reach;
        color = mix(color, glass(folded.p, clock), smoothstep(GLASS_FROM, GLASS_FULL, amount)) * shade;
        color += portal.light.rgb * GLEAM * folded.gleam;
        return vec4<f32>(min(color, vec3<f32>(1.0)), original.a);
    }
    color *= 1.0 - smoothstep(DUSK, NIGHT, amount);

    var light = 0.0;
    if portal.kind == RUSH {
        let r = length(p);
        light = streaks(p, power, clock) + 0.5 * power * exp(-5.0 * r * r);
    } else {
        light = hole_light(p, power, clock) * smoothstep(0.0, 0.2, power);
    }
    // Where it is brightest it turns white.
    color += portal.light.rgb * light + 0.35 * light * light * light;
    return vec4<f32>(min(color, vec3<f32>(1.0)), original.a);
}
