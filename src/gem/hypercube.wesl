// A hypercube: the shadow of a tesseract, as if cut from tinted glass. A ray is bent where it
// enters, by a different amount for red, green and blue, and picks up light and colour from every
// face it goes through on its way out.
//
// Space: as in gem.wesl, 1 unit is half a cell, x right, y up, z towards the player.

import bevy_sprite_render::mesh2d::{vertex_input::Vertex, view_bindings::globals};
import openjeweled::common::{cover, to_output};
import openjeweled::gem::aura::{Varyings, aura_vertex, edge, from_gem};

// Must match FACES and PARTS in hypercube.rs.
const FACES: u32 = 24u;
const PARTS: u32 = 5u;
/// Distance of the eye. Must match EYE in solid.rs.
const EYE: f32 = 5.0;

/// How strongly the glass bends light, and how much more so from red to green to blue.
const REFRACTION: f32 = 1.34;
const DISPERSION: f32 = 0.05;
/// How much the faces bulge, which gives them gradients.
const BULGE: f32 = 0.38;
/// How brightly the faces inside shine, and how much of the light they let through.
const FACE_LIGHT: f32 = 0.13;
const CLARITY: f32 = 0.42;
/// How much light is thrown back where it would leave, which makes the glass sparkle.
const REFLECTION: f32 = 0.75;
/// How much deeper the colours are than plain glass would show them.
const SATURATION: f32 = 1.45;
/// How deep below another a face has to sink to look like one inside. The larger, the more gently
/// faces change places as the hypercube turns inside out.
const BLEND: f32 = 0.20;
/// How thick and how bright the edges are.
const EDGE_WIDTH: f32 = 0.016;
const EDGE_LIGHT: f32 = 0.42;
/// The ring of colours around it, which swells and shrinks: how bright it is, how far from the
/// middle, how thick, how far it moves in and out, and how fast, in radians per second.
const RING_LIGHT: f32 = 0.025;
const RING: f32 = 1.00;
const RING_WIDTH: f32 = 0.24;
const RING_PULSE: f32 = 0.14;
const PULSE_RATE: f32 = 2.4;
/// How many rays there are, and how bright.
const RAYS: i32 = 5;
const RAY_LIGHT: f32 = 0.1;
/// How far the shadow falls to the lower right, as that of the gems.
const SHADOW_OFFSET: vec2<f32> = vec2<f32>(0.055, -0.065);

const TAU: f32 = 6.2831853;

struct Cube {
    /// For each face a plane, and then its four sides.
    faces: array<vec4<f32>, 120>,
    alpha: f32,
    glow: f32,
    charge: f32,
    phase: f32,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(1) var<uniform> cube: Cube;

@vertex
fn vertex(vertex: Vertex) -> Varyings {
    return aura_vertex(vertex);
}

/// The colours of the rainbow, from red over green and blue to red again as `turn` goes from 0
/// to 1. Linear.
fn rainbow(turn: f32) -> vec3<f32> {
    let wave = 0.5 + 0.5 * cos(TAU * (vec3<f32>(turn) - vec3<f32>(0.0, 0.333, 0.667)));
    return wave * wave;
}

/// Each face has a colour of its own, and neighbours differ. It drifts slowly.
fn face_color(face: u32) -> vec3<f32> {
    let turn = f32(face) * 0.381966 + 0.03 * globals.time + 0.16 * cube.phase;
    return mix(vec3<f32>(0.035), vec3<f32>(1.0), rainbow(turn));
}

/// Where a ray meets a face: how far away, and how far from the nearest side of the face. The
/// first is negative if it misses.
fn meet(face: u32, origin: vec3<f32>, direction: vec3<f32>) -> vec2<f32> {
    let plane = cube.faces[face * PARTS];
    let speed = dot(plane.xyz, direction);
    if abs(speed) < 0.0001 {
        return vec2<f32>(-1.0);
    }
    let far = (plane.w - dot(plane.xyz, origin)) / speed;
    let p = origin + far * direction;
    var inside = 10.0;
    for (var i = 1u; i < PARTS; i++) {
        let side = cube.faces[face * PARTS + i];
        inside = min(inside, dot(side.xyz, p) - side.w);
    }
    return vec2<f32>(select(-1.0, far, inside >= 0.0), inside);
}

/// Lamps around the hypercube, by the way a face is turned. They are small, so faces flash as
/// they turn past.
fn lamps(facing: vec3<f32>) -> f32 {
    return 1.1 * pow(saturate(dot(facing, vec3<f32>(-0.48, 0.64, 0.60))), 18.0)
        + 0.7 * pow(saturate(dot(facing, vec3<f32>(0.70, 0.10, 0.707))), 26.0)
        + 0.5 * pow(saturate(dot(facing, vec3<f32>(0.0, -0.80, 0.60))), 14.0);
}

/// How brightly a face is lit by the room, by the way it is turned. Neighbours differ clearly.
fn room(facing: vec3<f32>) -> f32 {
    return 0.35 + 1.5 * smoothstep(-0.6, 1.0, dot(facing, vec3<f32>(-0.45, 0.72, 0.53)));
}

/// How nearly two faces are one, from 0 to 1, by how far apart a ray meets them. When a part of the
/// hypercube turns inside out, it is flat for a moment, and the faces on either side of it change
/// places. Only then are they parallel as well as close.
fn flush(a: u32, b: u32, apart: f32) -> f32 {
    let parallel = abs(dot(cube.faces[a * PARTS].xyz, cube.faces[b * PARTS].xyz));
    return smoothstep(0.70, 0.97, parallel) * exp(-apart / BLEND);
}

/// What one of the three colours of light shows along a ray inside the glass.
struct Path {
    light: f32,
    /// How much of what is behind comes through.
    through: f32,
    /// Where it leaves, by which face, and the way out there.
    end: vec3<f32>,
    face: u32,
    out: vec3<f32>,
}

/// `skip` is the face that the ray starts on.
fn trace(origin: vec3<f32>, direction: vec3<f32>, skip: u32, channel: u32) -> Path {
    var through = 1.0;
    var light = 0.0;
    var farthest = 0.0;
    var out = direction;
    var face = skip;
    for (var i = 0u; i < FACES; i++) {
        if i == skip {
            continue;
        }
        let hit = meet(i, origin, direction);
        if hit.x <= 0.0005 {
            continue;
        }
        let normal = cube.faces[i * PARTS].xyz;
        let away = normal * sign(dot(normal, direction));
        let tint = face_color(i)[channel];
        // One that is about to change places with the face the ray starts on fades in or out.
        let share = 1.0 - flush(i, skip, hit.x);
        // Light gathers near the sides, as in a facet that is polished.
        let rounded = normalize(-away + BULGE * (origin + hit.x * direction));
        light += share * tint * (FACE_LIGHT * room(rounded) + 1.6 * lamps(rounded));
        light += share * EDGE_LIGHT * (0.35 + 0.65 * tint) * exp(-hit.y / EDGE_WIDTH);
        through *= mix(1.0, mix(CLARITY, 1.0, tint), share);
        if hit.x > farthest {
            farthest = hit.x;
            out = away;
            face = i;
        }
    }
    let end = origin + farthest * direction;
    return Path(light * (0.45 + 0.55 * through), through, end, face, out);
}

/// The same, with what is seen where it leaves, and what is reflected there.
fn look_through(origin: vec3<f32>, direction: vec3<f32>, skip: u32, channel: u32) -> f32 {
    let first = trace(origin, direction, skip, channel);
    // Bulging as well, so that the reflection is not flat.
    let out = normalize(first.out + BULGE * first.end);
    let back = trace(first.end, reflect(direction, -out), first.face, channel);
    let sky = 0.16 * room(-first.out);
    let again = 0.16 * room(back.out) + 1.2 * lamps(back.out);
    return first.light + first.through * (sky + REFLECTION * (back.light + back.through * again));
}

/// `color` as seen through the face in front: a film of its own colour, reflections, a rim where
/// it turns away, and its edges. `side` is how far the nearest edge is.
fn film(color: vec3<f32>, face: u32, side: f32, entry: vec3<f32>, ray: vec3<f32>) -> vec3<f32> {
    let plane = cube.faces[face * PARTS].xyz;
    let near = normalize(-plane * sign(dot(plane, ray)) + BULGE * entry);
    let tint = face_color(face);
    let grazing = pow(1.0 - saturate(dot(near, -ray)), 3.0);
    return mix(color, color * (0.25 + 1.3 * tint) + 0.07 * tint, 0.7) * (0.45 + 0.55 * room(near))
        + (0.35 + 0.65 * tint) * 1.5 * lamps(near)
        + 0.45 * grazing * mix(vec3<f32>(0.6, 0.8, 1.0), tint, 0.5)
        + vec3<f32>(0.9, 0.95, 1.0) * EDGE_LIGHT * exp(-side / EDGE_WIDTH);
}

/// The hypercube itself, at a point inside its outline.
fn glass(p: vec2<f32>) -> vec3<f32> {
    let eye = vec3<f32>(0.0, 0.0, EYE);
    let ray = normalize(vec3<f32>(p, 0.0) - eye);
    // The face in front, and the one behind it.
    var nearest = 100.0;
    var side = 0.0;
    var face = 0u;
    var second = 100.0;
    var second_side = 0.0;
    var second_face = 0u;
    for (var i = 0u; i < FACES; i++) {
        let hit = meet(i, eye, ray);
        if hit.x <= 0.0 {
            continue;
        }
        if hit.x < nearest {
            second = nearest;
            second_side = side;
            second_face = face;
            nearest = hit.x;
            side = hit.y;
            face = i;
        } else if hit.x < second {
            second = hit.x;
            second_side = hit.y;
            second_face = i;
        }
    }
    if nearest > 99.0 {
        return vec3<f32>(0.05);
    }
    let entry = eye + nearest * ray;
    let plane = cube.faces[face * PARTS].xyz;
    let normal = -plane * sign(dot(plane, ray));
    let near = normalize(normal + BULGE * entry);

    var color = vec3<f32>(0.0);
    for (var channel = 0u; channel < 3u; channel++) {
        let bend = 1.0 / (REFRACTION + DISPERSION * f32(channel));
        color[channel] = look_through(entry, refract(ray, near, bend), face, channel);
    }
    // Where the two are about to change places, or just have, both are seen as the one in front:
    // equally at the moment that they do, so nothing jumps.
    let other = 0.5 * flush(face, second_face, second - nearest);
    color = mix(
        film(color, face, side, entry, ray),
        film(color, second_face, second_side, entry, ray),
        other,
    );

    let gray = dot(color, vec3<f32>(0.3, 0.55, 0.15));
    color = max(mix(vec3<f32>(gray), color, SATURATION), vec3<f32>(0.0));

    // Lit up from within.
    let core = exp(-2.2 * dot(p, p));
    color *= 1.0 + 0.35 * cube.glow + 0.35 * cube.charge;
    color += 0.18 * cube.charge * core * vec3<f32>(0.75, 0.8, 0.9);
    // Rolls off, so that bright faces keep their colour.
    return color / (1.0 + 0.22 * max(color.r, max(color.g, color.b)));
}

/// The light around it: a pulsing ring of colours, and rays that a prism would throw. Goes by the
/// distance from the middle and not from the outline, so it stays a circle as the hypercube turns.
fn halo(p: vec2<f32>) -> vec3<f32> {
    let r = length(p);
    let turn = atan2(p.y, p.x);
    let pulse = sin(PULSE_RATE * globals.time + cube.phase);
    // When it goes off, flare.wesl takes over.
    let power = (1.0 + 0.6 * cube.glow) * (1.0 - cube.charge);
    // As in a rainbow, from red on the inside to violet on the outside.
    let off = (r - RING - RING_PULSE * pulse) / RING_WIDTH;
    let bands = (vec3<f32>(off) - vec3<f32>(-0.65, 0.0, 0.65)) * 1.25;
    let ring = exp(-bands * bands) * (0.7 + 0.3 * pulse);
    var rays = vec3<f32>(0.0);
    for (var i = 0; i < RAYS; i++) {
        let one = f32(i);
        // Some turn one way and some the other.
        let speed = select(-0.13, 0.17, i % 2 == 0) * (1.0 + 0.2 * one);
        let at = one * 2.399 + speed * globals.time + cube.phase;
        let off = turn - at;
        let across = atan2(sin(off), cos(off)) / (0.09 + 0.02 * one);
        // The three colours leave side by side.
        let split = vec3<f32>(across) - vec3<f32>(-0.7, 0.0, 0.7);
        let shimmer = 0.6 + 0.4 * sin(globals.time * (0.9 + 0.23 * one) + 2.0 * one);
        rays += exp(-split * split) * shimmer;
    }
    rays *= RAY_LIGHT * exp(-2.0 * max(r - 0.8, 0.0));
    // Gone before the edge of the quad.
    return (RING_LIGHT * ring + rays) * power * (1.0 - smoothstep(1.7, 2.15, r));
}

@fragment
fn fragment(in: Varyings) -> @location(0) vec4<f32> {
    if in.world_y > edge.top {
        discard;
    }
    let p = in.local;
    let pixel = fwidth(p.x);
    let away = from_gem(p);
    let outside = length(away);

    // Back to front, premultiplied: shadow, light, outline, glass.
    let shadow = 0.42 * exp(-length(from_gem(p - SHADOW_OFFSET)) / 0.05);
    var color = vec4<f32>(halo(p), shadow);
    let outline = cover(outside - 0.028, pixel) * 0.85;
    color = mix(color, vec4<f32>(0.01, 0.012, 0.03, 1.0), outline);
    let inside = cover(outside, pixel);
    if inside > 0.0 {
        // Half a pixel outside there is nothing for a ray to hit, so look just inside.
        let at = mix(p - away, edge.middle, 0.004);
        color = mix(color, vec4<f32>(glass(at), 1.0), min(1.0, 2.0 * inside));
    }
    return to_output(color * cube.alpha);
}
