// Bends the finished picture out of shape while one scene takes the place of another, in one of three
// ways. A giant gem swells from the middle, with the old scene refracted in it. Once it fills the
// picture its facets turn to the new scene one by one, while it passes the player and lets go. Or a
// hole opens in the middle, and the picture whirls into it and out again. Or it rushes past the player,
// between streaks of light, and the next one comes up from afar. In the last two all is dark in between.
//
// Space: 1 unit is half the height of the picture, with the origin in its middle and y down.

import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;
import openjeweled::graphics::material::common::{hash, noise};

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

/// How large the gem is when the scene changes, compared with the way from the middle to a corner. Its
/// flat top is a little less than half as wide.
const GEM_SIZE: f32 = 1.5;
/// How far it turns while it swells, and again while it passes, in radians.
const GEM_TURN: f32 = 0.3;
/// How far its facets shift the picture, compared with its size, and how much more they do so for blue
/// than for red.
const GEM_BEND: f32 = 0.22;
const GEM_FRINGE: f32 = 0.10;
/// How deep the gem is, which sets how far light gets to the side before it meets the back, and how much
/// the facets there add to the slope of those in front.
const GEM_DEPTH: f32 = 0.55;
const INNER_BEND: f32 = 0.42;
/// How brightly the picture is mirrored inside the gem, and how much its inner facets differ in brightness.
const INNER_MIRROR: f32 = 0.40;
const INNER_SHADE: f32 = 0.45;
/// The gem lets go of the new scene from an amount of 1 down to this.
const GEM_CLEAR: f32 = 0.30;
/// How the facets turn from the old scene to the new one, in parts of the time that the gem takes to
/// pass: when the first does, how much later others do by chance and by how far out they are, how long
/// each takes, and how much light it catches meanwhile.
const FLIP_FROM: f32 = 0.03;
const FLIP_CHANCE: f32 = 0.30;
const FLIP_SPREAD: f32 = 0.14;
const FLIP_TIME: f32 = 0.16;
const FLIP_LIGHT: f32 = 0.012;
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
const GEM: u32 = 2u;

@group(0) @binding(0) var picture: texture_2d<f32>;
/// The last picture of the old scene. Only the gem looks at it, while it opens.
@group(0) @binding(1) var old_picture: texture_2d<f32>;
@group(0) @binding(2) var<uniform> portal: Portal;

/// One pixel of the picture, or of the old one.
fn texel(at: vec2<i32>, old: bool) -> vec3<f32> {
    if old {
        return textureLoad(old_picture, at, 0).rgb;
    }
    return textureLoad(picture, at, 0).rgb;
}

/// The picture between pixels, and black beyond its edges.
fn sample(p: vec2<f32>, size: vec2<f32>, soft: f32, old: bool) -> vec3<f32> {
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
        mix(texel(low, old), texel(vec2<i32>(high.x, low.y), old), part.x),
        mix(texel(vec2<i32>(low.x, high.y), old), texel(high, old), part.x),
        part.y,
    );
    // The edge must not be seen to come in.
    return color * smoothstep(0.0, max(soft, 0.0001), edge);
}

fn turned(p: vec2<f32>, angle: f32) -> vec2<f32> {
    let c = cos(angle);
    let s = sin(angle);
    return vec2<f32>(c * p.x - s * p.y, s * p.x + c * p.y);
}

/// The same, but beyond its edges the picture is mirrored.
fn sample_mirrored(p: vec2<f32>, size: vec2<f32>, old: bool) -> vec3<f32> {
    let uv = p * size.y / size * 0.5 + 0.5;
    let folded = clamp(1.0 - abs(uv - 2.0 * floor(uv * 0.5) - 1.0), vec2<f32>(0.0001), vec2<f32>(0.9999));
    return sample((folded * 2.0 - 1.0) * size / size.y, size, 0.0, old);
}

/// What the gem is like at some place.
struct Facet {
    /// How steeply it slopes there, and which way.
    slope: vec2<f32>,
    /// How far it is to the outside, which is negative beyond it. In gem sizes.
    inside: f32,
}

/// The gem from above, as large as 1: a flat top with eight sides and three rings of facets. Each lies
/// in a plane, and the lowest plane is the one that is seen.
fn facet_at(g: vec2<f32>) -> Facet {
    var lowest = vec3<f32>(0.0, 0.0, 0.42);
    var height = lowest.z;
    for (var i = 0; i < 24; i++) {
        let plane = crown(i);
        let at = plane.z - dot(plane.xy, g);
        if at < height {
            height = at;
            lowest = plane;
        }
    }
    return Facet(lowest.xy, height);
}

/// The planes around the flat top: how steeply each slopes, which way, and its height in the middle.
fn crown(i: i32) -> vec3<f32> {
    let ring = i / 8;
    // The rings are half a facet apart.
    let angle = TAU / 8.0 * (f32(i % 8) + select(0.5, 0.0, ring == 0));
    let shape = select(select(vec2<f32>(1.02, 1.0), vec2<f32>(0.45, 0.62), ring == 1), vec2<f32>(0.75, 0.75), ring == 0);
    return vec3<f32>(shape.x * vec2<f32>(cos(angle), sin(angle)), shape.y);
}

/// Which way the facet at the back slopes that light meets at `q`. Eight large ones meet in a point, with
/// sixteen narrow and steeper ones around them.
fn back_at(q: vec2<f32>) -> vec2<f32> {
    // `atan2` has no answer in the very middle.
    let angle = atan2(q.y, q.x + select(0.0, 0.00001, abs(q.x) < 0.00001));
    let large = TAU / 8.0 * (floor(angle / TAU * 8.0) + 0.5);
    let narrow = TAU / 16.0 * (floor(angle / TAU * 16.0) + 0.5);
    let a = vec2<f32>(cos(large), sin(large));
    let b = 1.3 * vec2<f32>(cos(narrow), sin(narrow));
    return select(a, b, dot(b, q) - 0.12 > dot(a, q));
}

/// How large the gem is. It swells quickly, slows down as it fills the picture, and then rushes past.
/// `reach` is from the middle to a corner.
fn gem_size(amount: f32, reach: f32) -> f32 {
    if portal.way > 0.0 {
        return reach * GEM_SIZE * amount * (1.6 - 0.6 * amount);
    }
    let gone = 1.0 - amount;
    return reach * GEM_SIZE * exp(0.7 * gone + 1.2 * gone * gone);
}

/// The picture shifted by a facet, with its colours spread out.
fn refracted(p: vec2<f32>, shift: vec2<f32>, size: vec2<f32>, jitter: f32, old: bool) -> vec3<f32> {
    var color = vec3<f32>(0.0);
    var total = vec3<f32>(0.0);
    for (var i = 0; i < STEPS; i++) {
        let hue = 2.0 * (f32(i) + 0.5) / f32(STEPS) - 1.0;
        let weight = vec3<f32>(max(-hue, 0.0), 1.0 - abs(hue), max(hue, 0.0)) + 0.12;
        let step = hue + 2.0 * jitter / f32(STEPS);
        color += weight * sample_mirrored(p + shift * (1.0 + GEM_FRINGE * step), size, old);
        total += weight;
    }
    return color / total;
}

/// The picture with the gem in front of it.
fn through_gem(p: vec2<f32>, size: vec2<f32>, original: vec3<f32>, jitter: f32) -> vec3<f32> {
    let amount = portal.amount;
    let gem = max(gem_size(amount, length(size) / size.y), 0.0001);
    let angle = portal.turn * GEM_TURN * portal.way * (amount - 1.0);
    let g = turned(p, angle) / gem;
    let pixel = 2.0 / size.y;
    let facet = facet_at(g);
    let cover = smoothstep(-pixel, pixel, facet.inside * gem);
    if cover <= 0.0 {
        return original;
    }
    // Light is bent by the front, meets the back, and is thrown across to another facet there. So each
    // facet in front shows a pattern of its own.
    let first_at = g * 0.9 - GEM_DEPTH * facet.slope;
    let first = back_at(first_at);
    let second = back_at(first_at - GEM_DEPTH * first);
    let inner = first + 0.6 * second;
    let slope = turned(facet.slope + INNER_BEND * inner, -angle);

    // It bends the old picture from the start, but lets go of the new one.
    let hold = select(smoothstep(GEM_CLEAR, 1.0, amount), 1.0, portal.way > 0.0);
    let shift = -GEM_BEND * hold * min(gem, 1.6) * slope;

    // How far this facet has turned to the new scene. All that light meets on its way tells it apart.
    let opens = portal.way < 0.0;
    var flip = 0.0;
    if opens {
        let chance = hash(vec2<i32>(round(100.0 * (facet.slope + 3.0 * first + 7.0 * second))));
        let out = min(length(p) * size.y / length(size), 1.0);
        let start = FLIP_FROM + FLIP_CHANCE * chance + FLIP_SPREAD * out;
        flip = smoothstep(start, start + FLIP_TIME, 1.0 - amount);
    }
    var color = vec3<f32>(0.0);
    if flip < 1.0 {
        color += (1.0 - flip) * refracted(p, shift, size, jitter, opens);
    }
    if flip > 0.0 {
        color += flip * refracted(p, shift, size, jitter, false);
    }

    // The light comes from the upper left.
    let to_light = vec2<f32>(-0.45, -0.65);
    let glow = dot(turned(second - 0.5 * first, -angle), to_light);
    let lit = max(1.0 + dot(slope, to_light) + INNER_SHADE * glow, 0.15);
    color *= mix(1.0, lit, 0.5 * hold);
    // Some of the inner facets mirror another part of the old picture. The new one is to clear up.
    if flip < 1.0 {
        let across = 0.45 * min(gem, 1.6) * turned(first - second, -angle);
        let mirrored = sample_mirrored(across - 0.7 * p, size, opens);
        color += INNER_MIRROR * (1.0 - flip) * smoothstep(0.1, 0.9, glow) * mirrored;
    }
    color += portal.light.rgb * FLIP_LIGHT * 4.0 * flip * (1.0 - flip) * lit;
    return mix(original, color, cover);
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
    if portal.kind == GEM {
        let color = through_gem(p, size, original.rgb, jitter);
        return vec4<f32>(min(color, vec3<f32>(1.0)), original.a);
    }
    let soft = 0.16 * smoothstep(0.0, 0.25, power);
    var color = vec3<f32>(0.0);
    var total = vec3<f32>(0.0);
    for (var i = 0; i < STEPS; i++) {
        let hue = 2.0 * (f32(i) + 0.5) / f32(STEPS) - 1.0;
        let weight = vec3<f32>(max(-hue, 0.0), 1.0 - abs(hue), max(hue, 0.0)) + 0.12;
        let step = hue + 2.0 * jitter / f32(STEPS);
        color += weight * sample(source(p, power * (1.0 + SMEAR * step)), size, soft, false);
        total += weight;
    }
    color /= total;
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
