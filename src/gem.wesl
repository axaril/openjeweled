// A gem or a shard of one: a convex solid that the vertex shader turns, and that the
// fragment shader looks into by tracing a refracted ray through its facets. Gems turn about
// their vertical axis, by the angle in the tag; shards tumble, by the entity's rotation.
//
// Space: 1 unit is half a cell, x right, y up, z towards the player.

import bevy_sprite_render::mesh2d::{
    functions as mesh_functions,
    vertex_input::{Vertex, decompress_vertex},
    view_bindings::globals,
};
import openjeweled::bolt::{bolt, crackle, dim, electric, zigzag};
import openjeweled::common::{flicker, hash, to_output};

// Must match MAX_FACETS and MAX_LIGHTS in gem.rs.
const MAX_FACETS: u32 = 32u;
const MAX_LIGHTS: u32 = 16u;
// Must match CELL in layout.rs.
const HALF_CELL: f32 = 64.0;
// The layers of the mesh. Must match the constants in gem/mesh.rs.
const SOLID: u32 = 0u;
const OUTLINE: u32 = 1u;
const SHADOW: u32 = 2u;
/// The star on a shard.
const SPARKLE: u32 = 3u;
/// Distance of the eye, for a little perspective. Must match EYE in gem/solid.rs.
const EYE: f32 = 5.0;

/// How blurred the far facets look through the gem. Towards 0 they become sharp.
const SOFTNESS: f32 = 0.03;
/// How far the points of a sparkle reach from the middle of a shard.
const SPARKLE_SIZE: f32 = 1.7;
/// How far the shadow falls to the lower right.
const SHADOW_OFFSET: vec2<f32> = vec2<f32>(0.055, -0.065);
/// How brightly the facets of a flame gem or a lightning gem flash.
const SHIMMER: f32 = 0.55;
/// How many times per second a facet may flash, at least and at most, and how often it does,
/// 0 to 1.
const SLOWEST_FLASH: f32 = 1.1;
const FASTEST_FLASH: f32 = 1.9;
const FLASH_CHANCE: f32 = 0.35;
/// How strongly a flame gem lights the gems around it, and how far, in half cells.
const FIRELIGHT: f32 = 1.5;
const FIRELIGHT_REACH: f32 = 4.2;
/// The same for a lightning gem.
const STORMLIGHT: f32 = 1.3;
const STORMLIGHT_REACH: f32 = 3.6;
/// How many fronts of lightning sweep over a lightning gem in turn, how many times per second
/// each crosses it, and how thick it is.
const SWEEPS: i32 = 2;
const SWEEP_RATE: f32 = 0.75;
const SWEEP_WIDTH: f32 = 0.030;
/// How much a front leans into the gem. The more it does, the more the facets bend it. Too
/// much and it sticks to steep facets instead of crossing them: at about 0.75, to the sides
/// of the triangle.
const SWEEP_LEAN: f32 = 0.45;
/// How many small arcs crawl over the gem besides, how often each jumps to another place, per
/// second, and how thick it is.
const ARCS: i32 = 2;
const ARC_RATE: f32 = 4.5;
const ARC_WIDTH: f32 = 0.020;

const TAU: f32 = 6.2831853;

struct Gem {
    /// Outward normal and distance from the centre of each facet.
    facets: array<vec4<f32>, MAX_FACETS>,
    /// The colour at brightness 0, 1 and 2.
    dark: vec4<f32>,
    mid: vec4<f32>,
    pale: vec4<f32>,
    /// Facets seen almost from the side.
    rim: vec4<f32>,
    /// Lamps on the far and the near facets. The direction is divided by the spread, and w
    /// is the power.
    behind: array<vec4<f32>, 3>,
    front: array<vec4<f32>, 4>,
    /// The lengths of those directions.
    behind_lengths: vec4<f32>,
    front_lengths: vec4<f32>,
    /// The flame gems on the board: x and y in half cells, brightness, and a phase that
    /// keeps them from flickering in step.
    fires: array<vec4<f32>, MAX_LIGHTS>,
    /// The lightning gems, in the same way.
    storms: array<vec4<f32>, MAX_LIGHTS>,
    rim_start: f32,
    rim_width: f32,
    refraction: f32,
    bend: f32,
    base: f32,
    facet_count: u32,
    /// World height above which nothing is drawn.
    top: f32,
    fire_count: u32,
    storm_count: u32,
    padding_0: u32,
    padding_1: u32,
    padding_2: u32,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> gem: Gem;

struct Varyings {
    @builtin(position) position: vec4<f32>,
    /// On the gem, before turning.
    @location(0) local: vec3<f32>,
    @location(1) normal: vec3<f32>,
    /// Where the turn takes the x and y axes.
    @location(2) @interpolate(flat) turn_x: vec3<f32>,
    @location(8) @interpolate(flat) turn_y: vec3<f32>,
    /// SOLID, OUTLINE, SHADOW or SPARKLE.
    @location(3) @interpolate(flat) layer: u32,
    @location(4) alpha: f32,
    @location(5) glow: f32,
    @location(6) world: vec2<f32>,
    /// The middle of the gem, in half cells.
    @location(7) @interpolate(flat) middle: vec2<f32>,
    /// The number of the facet that this is on.
    @location(9) @interpolate(flat) facet: u32,
}

/// From the gem before turning to the gem as it is seen.
fn turned(v: vec3<f32>, turn: mat3x3<f32>) -> vec3<f32> {
    return turn * v;
}

fn turned_back(v: vec3<f32>, turn: mat3x3<f32>) -> vec3<f32> {
    // The transpose of a rotation undoes it.
    return v * turn;
}

@vertex
fn vertex(vertex: Vertex) -> Varyings {
    let v = decompress_vertex(vertex, vertex.instance_index);
    // Packed by `pack` in gem.rs.
    let tag = mesh_functions::get_tag(vertex.instance_index);
    let angle = f32(tag & 0xffffu) / 65536.0 * TAU;

    var out: Varyings;
    let world_from_local = mesh_functions::get_world_from_local(vertex.instance_index);
    // The scale is the same in x and y. In z it is not used.
    let scale = length(world_from_local[0].xyz);
    let entity_x = world_from_local[0].xyz / max(scale, 0.0001);
    let entity_y = world_from_local[1].xyz / max(scale, 0.0001);
    let entity_z = cross(entity_x, entity_y);
    out.turn_x = cos(angle) * entity_x - sin(angle) * entity_z;
    out.turn_y = entity_y;
    let turn = mat3x3<f32>(out.turn_x, out.turn_y, cross(out.turn_x, out.turn_y));
    out.alpha = f32((tag >> 16u) & 0xffu) / 255.0;
    out.glow = f32(tag >> 24u) / 255.0;
    out.local = v.position;
    out.normal = v.normal;
    out.layer = u32(v.uv.x + 0.5);
    out.facet = u32(v.uv.y + 0.5);

    let p = turned(v.position, turn);
    // Everything is drawn flat at the depth of the entity.
    let w = select(1.0 - p.z / EYE, 1.0, out.layer == SPARKLE);
    var flat_position = p.xy / w;
    if out.layer == SPARKLE {
        // Always faces the player.
        flat_position = v.position.xy * SPARKLE_SIZE * (0.5 + 0.5 * out.glow);
    } else if out.layer == SHADOW {
        flat_position += SHADOW_OFFSET;
    }
    let middle = world_from_local[3];
    let world = vec4<f32>(middle.xy + flat_position * scale, middle.z, 1.0);
    // Scaling by w changes nothing on screen, but makes interpolation correct.
    out.position = mesh_functions::mesh2d_position_world_to_clip(world) * w;
    out.world = world.xy;
    out.middle = middle.xy / HALF_CELL;
    // Nothing to see, as with a gem under a hypercube, and a shard while it does not sparkle.
    if out.alpha <= 0.0 || (out.layer == SPARKLE && out.glow <= 0.0) {
        out.position = vec4<f32>(0.0, 0.0, 0.0, 1.0);
    }
    return out;
}

/// Brightness that a lamp gives a facet facing this way. `long` is the length of its direction.
fn lit(facing: vec3<f32>, lamp: vec4<f32>, long: f32) -> f32 {
    return lamp.w * exp(dot(facing, lamp.xyz) - long);
}

/// Where a ray from inside the gem leaves it.
struct Exit {
    /// Near an edge this is a blend of the facets that meet there, which makes everything
    /// seen through the gem soft.
    normal: vec3<f32>,
    /// The facet it leaves by, and the one it would meet next.
    facet: u32,
    next: u32,
    /// How much of the next one is seen: from 0 to a half, at the edge between them.
    share: f32,
}

fn exit(origin: vec3<f32>, direction: vec3<f32>) -> Exit {
    var out: Exit;
    var nearest = 100.0;
    var second = 100.0;
    // Each facet is weighted by how much farther it is than the nearest. The plain distance would
    // make all the weights round to zero in the thick parts of a gem. The nearest is only known at
    // the end, so whenever there is a nearer one, the sum so far is scaled down to match.
    var blend = vec3<f32>(0.0);
    for (var i = 0u; i < gem.facet_count; i++) {
        let facet = gem.facets[i];
        let far = distance_to(facet, origin, direction);
        let weight = exp(-abs(far - nearest) / SOFTNESS);
        if far < nearest {
            blend = blend * weight + facet.xyz;
            second = nearest;
            out.next = out.facet;
            nearest = far;
            out.facet = i;
        } else {
            blend += weight * facet.xyz;
            if far < second {
                second = far;
                out.next = i;
            }
        }
    }
    out.normal = normalize(blend);
    let weight = exp(-(second - nearest) / SOFTNESS);
    out.share = weight / (1.0 + weight);
    return out;
}

/// How far a ray from inside the gem goes before it meets a facet.
fn distance_to(facet: vec4<f32>, origin: vec3<f32>, direction: vec3<f32>) -> f32 {
    let speed = dot(facet.xyz, direction);
    if speed < 0.0001 {
        return 100.0;
    }
    return max(facet.w - dot(facet.xyz, origin), 0.0) / speed;
}

/// How brightly a facet flashes at this moment, 0 to 1. Each does so at random moments of its
/// own, whichever way it faces: if neighbours took turns, it would look like a moving lamp.
fn flash(facet: u32, phase: f32) -> f32 {
    let key = i32(facet) + 64 * i32(phase * 1000.0);
    let rate = mix(SLOWEST_FLASH, FASTEST_FLASH, hash(vec2<i32>(key, -1)));
    let beat = globals.time * rate + hash(vec2<i32>(key, -2));
    let now = vec2<i32>(key, i32(floor(beat)));
    if hash(now) > FLASH_CHANCE {
        return 0.0;
    }
    // Lights up quickly, then fades.
    let progress = fract(beat);
    let strength = 0.6 + 0.4 * hash(now + vec2<i32>(0, 50000));
    return strength * smoothstep(0.0, 0.15, progress) * (1.0 - smoothstep(0.15, 0.9, progress));
}

/// The flashes seen at a point: of the near facet it is on, and of the far one behind it.
fn shimmer(facet: u32, behind: Exit, phase: f32) -> f32 {
    let far = mix(flash(behind.facet, phase), flash(behind.next, phase), behind.share);
    return 0.6 * flash(facet, phase) + 0.8 * far;
}

/// Light from the flame gems nearby, and how much they make the facets shimmer. For looks
/// only: it passes through whatever is between.
fn firelight(
    at: vec2<f32>,
    middle: vec2<f32>,
    near: vec3<f32>,
    far: vec3<f32>,
    facet: u32,
    behind: Exit,
) -> vec2<f32> {
    var light = 0.0;
    var flashes = 0.0;
    for (var i = 0u; i < gem.fire_count; i++) {
        let fire = gem.fires[i];
        // Its own fire is behind it.
        if distance(fire.xy, middle) < 0.1 {
            continue;
        }
        let to = fire.xy - at;
        let fade = saturate(1.0 - length(to) / FIRELIGHT_REACH);
        if fade <= 0.0 {
            continue;
        }
        // From a little in front of the board, or the faces of the gems would stay dark.
        let toward = normalize(vec3<f32>(to, 0.9));
        let shine = 0.45 * saturate(dot(near, toward))
            + 1.3 * pow(saturate(dot(near, toward)), 10.0)
            // The far side, seen through the gem, catches it as well.
            + 0.7 * pow(saturate(dot(far, -toward)), 4.0);
        light += fire.z * flicker(globals.time, fire.w) * fade * fade * shine;
        flashes += fire.z * fade * shimmer(facet, behind, fire.w);
    }
    return vec2<f32>(light * FIRELIGHT, flashes);
}

/// The brightness and phase of the gem's own fire. The brightness is 0 if it has none.
fn own_fire(middle: vec2<f32>) -> vec2<f32> {
    for (var i = 0u; i < gem.fire_count; i++) {
        if distance(gem.fires[i].xy, middle) < 0.1 {
            return gem.fires[i].zw;
        }
    }
    return vec2<f32>(0.0);
}

/// The brightness and phase of the gem's own lightning. The brightness is 0 if it has none.
fn own_storm(middle: vec2<f32>) -> vec2<f32> {
    for (var i = 0u; i < gem.storm_count; i++) {
        if distance(gem.storms[i].xy, middle) < 0.1 {
            return gem.storms[i].zw;
        }
    }
    return vec2<f32>(0.0);
}

/// Light from the lightning gems nearby, and how much they make the facets shimmer, as
/// `firelight` does for flame gems.
fn stormlight(
    at: vec2<f32>,
    middle: vec2<f32>,
    near: vec3<f32>,
    facet: u32,
    behind: Exit,
) -> vec2<f32> {
    var light = 0.0;
    var flashes = 0.0;
    for (var i = 0u; i < gem.storm_count; i++) {
        let storm = gem.storms[i];
        if distance(storm.xy, middle) < 0.1 {
            continue;
        }
        let to = storm.xy - at;
        let fade = saturate(1.0 - length(to) / STORMLIGHT_REACH);
        if fade <= 0.0 {
            continue;
        }
        let facing = saturate(dot(near, normalize(vec3<f32>(to, 0.9))));
        light += storm.z * crackle(globals.time, storm.w) * fade * fade
            * (0.45 * facing + 1.3 * pow(facing, 10.0));
        flashes += storm.z * fade * shimmer(facet, behind, storm.w);
    }
    return vec2<f32>(light * STORMLIGHT, flashes);
}

/// Arcs that crawl over the side of the gem that is seen, premultiplied. `p` is on the
/// surface, after turning.
fn arcs(p: vec3<f32>, phase: f32) -> vec4<f32> {
    let d = normalize(p);
    var light = vec4<f32>(0.0);
    for (var i = 0; i < ARCS; i++) {
        let key = i32(phase * 1000.0) + 37 * i;
        let beat = globals.time * ARC_RATE + hash(vec2<i32>(key, 5));
        let jump = i32(floor(beat));
        let one = vec2<i32>(jump, key);
        // Laid out on a sphere around the gem, so that the facets bend it.
        let place = TAU * hash(one);
        let off = 0.75 * sqrt(hash(one + vec2<i32>(0, 11000)));
        let middle = normalize(vec3<f32>(off * cos(place), off * sin(place), 0.7));
        let course = TAU * hash(one + vec2<i32>(0, 23000));
        let along = normalize(cross(middle, vec3<f32>(cos(course), sin(course), 0.0)));
        let aside = cross(middle, along);
        let half_length = 0.45 + 0.4 * hash(one + vec2<i32>(0, 31000));
        // It writhes while it lasts.
        let shape = key + 7 * jump + 1000 * i32(floor(fract(beat) * 3.0));
        let at = vec2<f32>(dot(d, along), dot(d, aside));
        let arc = bolt(at, vec2<f32>(-half_length, 0.0), vec2<f32>(half_length, 0.0), 0.5, 0.0, shape);
        let thin = 0.35 + 0.65 * (1.0 - abs(2.0 * arc.y - 1.0));
        let strength = (1.0 - smoothstep(0.55, 1.0, fract(beat))) * step(0.0, dot(d, middle));
        light = max(light, dim(electric(arc.x, ARC_WIDTH * thin), strength));
    }
    return light;
}

/// How far a point on a facet is from the nearest edge of that facet. Before turning.
fn to_facet_edge(p: vec3<f32>, normal: vec3<f32>) -> f32 {
    var nearest = 1.0;
    for (var i = 0u; i < gem.facet_count; i++) {
        let facet = gem.facets[i];
        let cosine = dot(facet.xyz, normal);
        // Not the facet that it is on.
        if cosine < 0.999 {
            let below = max(facet.w - dot(facet.xyz, p), 0.0);
            nearest = min(nearest, below / sqrt(1.0 - cosine * cosine));
        }
    }
    return nearest;
}

/// Lightning that sweeps over the gem from one side to the other, premultiplied. Each front is
/// where a leaning, jagged sheet cuts the surface, so it bends at every facet. The edges of the
/// facets light up as it passes. `p` and `normal` are after turning.
fn sweeps(p: vec3<f32>, normal: vec3<f32>, to_edge: f32, phase: f32) -> vec4<f32> {
    let steepness = normal.xy / max(normal.z, 0.25);
    var light = vec4<f32>(0.0);
    for (var i = 0; i < SWEEPS; i++) {
        let beat = globals.time * SWEEP_RATE + phase + f32(i) / f32(SWEEPS);
        let one = vec2<i32>(i32(floor(beat)), i32(phase * 1000.0) + 41 * i);
        let course = TAU * hash(one);
        let forward = vec2<f32>(cos(course), sin(course));
        let x = dot(p.xy, vec2<f32>(-forward.y, forward.x));
        // From just off one side of the gem to just off the other. The sides are farther back
        // than the face, so the lean makes this lopsided.
        let at = mix(-1.15, 1.0, fract(beat));
        // How far the front has yet to go to get here. Below 0 once it has passed.
        let left = dot(p.xy, forward) + SWEEP_LEAN * (p.z - 0.4) - at;
        // Keeps the front equally thick on flat and on steep facets.
        let stretch = max(length(forward - SWEEP_LEAN * steepness), 0.4);

        // It keeps its shape on the way, but trembles.
        let shape = one.y + 53 * one.x;
        let tremble = shape + 7 + i32(floor(globals.time * 16.0)) % 1000 * 3;
        let front = 0.34 * zigzag(x * 2.6 + 20.0, shape) + 0.16 * zigzag(x * 5.0 + 20.0, tremble);
        light = max(light, electric(abs(left - front) / stretch, SWEEP_WIDTH));
        // A thinner strand twists around it.
        let strand = 0.55 * zigzag(x * 3.4 + 50.0, shape + 1) + 0.16 * zigzag(x * 6.0, tremble + 1);
        light = max(light, electric(abs(left - strand) / stretch, 0.5 * SWEEP_WIDTH));

        let behind = front - left;
        let passing = exp(-abs(behind) * select(14.0, 3.6, behind > 0.0));
        light = max(light, dim(electric(to_edge, 0.017), passing));
    }
    return light;
}

/// The colour of the gem itself, at a point on its surface. `p` and `normal` are before
/// turning.
fn shade(
    p: vec3<f32>,
    normal: vec3<f32>,
    facet: u32,
    turn: mat3x3<f32>,
    glow: f32,
    world: vec2<f32>,
    middle: vec2<f32>,
) -> vec3<f32> {
    let eye = turned_back(vec3<f32>(0.0, 0.0, EYE), turn);
    let ray = normalize(p - eye);
    // Bent slightly, so that a facet is not one flat colour.
    let near = normalize(turned(normal, turn) + gem.bend * turned(p, turn));
    let behind = exit(p, refract(ray, normal, gem.refraction));
    let far = turned(behind.normal, turn);

    var light = gem.base + 0.15 * glow;
    var highlights = 0.0;
    for (var i = 0u; i < 3u; i++) {
        highlights += lit(far, gem.behind[i], gem.behind_lengths[i]);
    }
    for (var i = 0u; i < 4u; i++) {
        highlights += lit(near, gem.front[i], gem.front_lengths[i]);
    }
    let own = own_fire(middle);
    let others = firelight(world / HALF_CELL, middle, near, far, facet, behind);
    let storm = own_storm(middle);
    let storms = stormlight(world / HALF_CELL, middle, near, facet, behind);
    // Added to the highlights, so that facets without one light up as well.
    var flashes = 0.8 * (others.y + storms.y);
    // Most gems have neither, and working out the shimmer is slow.
    if own.x > 0.0 {
        flashes += own.x * shimmer(facet, behind, own.y);
    }
    if storm.x > 0.0 {
        flashes += storm.x * shimmer(facet, behind, storm.y);
    }
    light += highlights + SHIMMER * min(flashes, 1.5) + 0.35 * (others.x + storms.x);
    var color = mix(gem.dark.rgb, gem.mid.rgb, saturate(light));
    color = mix(color, gem.pale.rgb, saturate(light - 1.0));
    // Partly in the colour of the gem, so that it is not simply painted orange.
    let warm = vec3<f32>(1.0, 0.42, 0.10);
    color += warm * (0.35 + 0.9 * color) * others.x;

    let cool = vec3<f32>(0.22, 0.50, 1.0);
    color += cool * (0.35 + 0.9 * color) * storms.x;

    let rim = smoothstep(0.0, 1.0, (gem.rim_start - dot(normal, -ray)) / gem.rim_width);
    color = mix(color, gem.rim.rgb, rim);

    if storm.x > 0.0 {
        // The highlights flare up with the current.
        color += cool * 0.12 * highlights * storm.x * crackle(globals.time, storm.y);
        let seen = turned(p, turn);
        let sweep = sweeps(seen, turned(normal, turn), to_facet_edge(p, normal), storm.y);
        let light = max(sweep, arcs(seen, storm.y)) * storm.x;
        color = color * (1.0 - light.a) + light.rgb;
    }
    return color;
}

/// A star with four points and a bright middle. `at` runs from -1 to 1.
fn sparkle(at: vec2<f32>) -> f32 {
    let star = saturate(1.0 - sqrt(abs(at.x)) - sqrt(abs(at.y)));
    return saturate(2.5 * star + exp(-30.0 * dot(at, at)));
}

@fragment
fn fragment(in: Varyings) -> @location(0) vec4<f32> {
    if in.world.y > gem.top {
        discard;
    }
    var color: vec4<f32>;
    if in.layer == SPARKLE {
        // Its strength is in the glow.
        let strength = sparkle(in.local.xy) * in.glow * in.alpha;
        color = vec4<f32>(mix(gem.pale.rgb, vec3<f32>(1.0), 0.7), strength);
    } else if in.layer == SHADOW {
        // Several of these overlap, which softens the edge.
        color = vec4<f32>(0.0, 0.0, 0.0, 0.20 * in.alpha);
    } else if in.layer == OUTLINE {
        color = vec4<f32>(gem.dark.rgb * 0.25, 0.85 * in.alpha);
    } else {
        let turn = mat3x3<f32>(in.turn_x, in.turn_y, cross(in.turn_x, in.turn_y));
        let shaded = shade(in.local, normalize(in.normal), in.facet, turn, in.glow, in.world, in.middle);
        color = vec4<f32>(shaded, in.alpha);
    }
    return to_output(color);
}
