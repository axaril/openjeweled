// A hypercube: a cube with a smaller one inside, as if cut from tinted glass. A ray is bent where it
// enters, by a different amount for red, green and blue, and picks up light and colour from every
// face it goes through on its way out.
//
// Space: as in gem.wesl, 1 unit is half a cell, x right, y up, z towards the player.

import bevy_sprite_render::mesh2d::{vertex_input::Vertex, view_bindings::globals};
import openjeweled::graphics::material::common::{cover, to_output};
import openjeweled::graphics::gem::aura::{Varyings, aura_vertex, edge, from_gem};

// Must match FACES and PARTS in hypercube.rs.
const FACES: u32 = 24u;
const PARTS: u32 = 5u;
/// The faces of the outer cube come first. See `face_corners` in hypercube.rs.
const OUTER_FACES: u32 = 6u;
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
/// How blurred the faces inside look, as SOFTNESS in gem.wesl. Towards 0 they become sharp.
const SOFTNESS: f32 = 0.05;
/// How far a ray goes before the faces it meets count in full, or the one it starts on would too.
const CLEARANCE: f32 = 0.08;
/// How thick and how bright the edges in front are, and those inside, which are blurred.
const EDGE_WIDTH: f32 = 0.016;
const EDGE_LIGHT: f32 = 0.42;
const INNER_EDGE_WIDTH: f32 = 0.035;
const INNER_EDGE_LIGHT: f32 = 0.2;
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

/// Nothing is drawn farther from the middle than this.
const LIMIT: f32 = 2.15;

const TAU: f32 = 6.2831853;

struct Cube {
    /// For each face a plane, and then its four sides.
    faces: array<vec4<f32>, 120>,
    /// The colour of each face, as they are the same for all pixels. See `face_colors` in hypercube.rs.
    colors: array<vec4<f32>, FACES>,
    alpha: f32,
    glow: f32,
    charge: f32,
    phase: f32,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(1) var<uniform> cube: Cube;

@vertex
fn vertex(vertex: Vertex) -> Varyings {
    return aura_vertex(vertex, vertex.instance_index);
}

/// How far away a ray meets the plane of a face, by `speed`, which is how directly it goes towards it.
/// Negative if it does not.
fn distance_to(plane: vec4<f32>, speed: f32, origin: vec3<f32>) -> f32 {
    if abs(speed) < 0.0001 {
        return -1.0;
    }
    return (plane.w - dot(plane.xyz, origin)) / speed;
}

/// How far a point on the plane of a face is inside the nearest side of the face. Negative if it is
/// beyond one. Then it may be beyond another by more.
fn inside_face(face: u32, p: vec3<f32>) -> f32 {
    var least = 10.0;
    for (var i = 1u; i < PARTS && least >= 0.0; i++) {
        let side = cube.faces[face * PARTS + i];
        least = min(least, dot(side.xyz, p) - side.w);
    }
    return least;
}

/// The same, but measured across the ray that meets the face there. Two faces that share a side agree
/// on this, except that one is hit where the other is missed. It stops at a side that the ray misses
/// by more than SOFTNESS, as the face is then not seen at all.
fn across_face(face: u32, p: vec3<f32>, direction: vec3<f32>, speed: f32) -> f32 {
    var least = 10.0;
    for (var i = 1u; i < PARTS && least > -SOFTNESS; i++) {
        let side = cube.faces[face * PARTS + i];
        let slant = dot(side.xyz, direction) / speed;
        least = min(least, (dot(side.xyz, p) - side.w) / sqrt(1.0 + slant * slant));
    }
    return least;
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

/// What light of all three colours shows along a ray inside the glass.
struct Path {
    light: vec3<f32>,
    /// How much of what is behind comes through.
    through: vec3<f32>,
    /// Where it leaves, and the way out there. Near an edge this is a blend of the faces that meet
    /// there, which keeps what is reflected soft.
    end: vec3<f32>,
    out: vec3<f32>,
}

fn trace(origin: vec3<f32>, direction: vec3<f32>) -> Path {
    var through = vec3<f32>(1.0);
    var light = vec3<f32>(0.0);
    // Sums over the faces it leaves by. The first keeps them from being 0.
    var total = 0.0001;
    var far = 0.0;
    var out = 0.0001 * direction;
    for (var i = 0u; i < FACES; i++) {
        let plane = cube.faces[i * PARTS];
        let speed = dot(plane.xyz, direction);
        let distance = distance_to(plane, speed, origin);
        // About half the faces are behind.
        if distance <= 0.0 {
            continue;
        }
        let p = origin + distance * direction;
        let across = across_face(i, p, direction, speed);
        if across <= -SOFTNESS {
            continue;
        }
        // Goes over from one face to the next, and adds up to 1 where two meet.
        let covered = smoothstep(-SOFTNESS, SOFTNESS, across);
        let away = plane.xyz * sign(speed);
        // On the outer cube, a ray leaves where the way out is also the way away from the middle.
        if i < OUTER_FACES && dot(away, plane.xyz) * plane.w > 0.0 {
            total += covered;
            far += covered * distance;
            out += covered * away;
        }
        let share = covered * smoothstep(0.0, CLEARANCE, distance);
        let tint = cube.colors[i].rgb;
        // Light gathers near the sides, as in a facet that is polished.
        let rounded = normalize(-away + BULGE * p);
        light += share * tint * (FACE_LIGHT * room(rounded) + 1.6 * lamps(rounded));
        light += share * INNER_EDGE_LIGHT * (0.35 + 0.65 * tint)
            * exp(-abs(across) / INNER_EDGE_WIDTH);
        through *= mix(vec3<f32>(1.0), mix(vec3<f32>(CLARITY), vec3<f32>(1.0), tint), share);
    }
    let end = origin + far / total * direction;
    return Path(light * (0.45 + 0.55 * through), through, end, normalize(out));
}

/// What is seen through a point of the face in front. Each colour of light goes its own way to where it
/// leaves. What is reflected there comes from the way of green alone, which is hard to tell apart.
fn look_through(entry: vec3<f32>, ray: vec3<f32>, near: vec3<f32>) -> vec3<f32> {
    let red = trace(entry, refract(ray, near, 1.0 / REFRACTION));
    let direction = refract(ray, near, 1.0 / (REFRACTION + DISPERSION));
    let green = trace(entry, direction);
    let blue = trace(entry, refract(ray, near, 1.0 / (REFRACTION + 2.0 * DISPERSION)));
    let light = vec3<f32>(red.light.r, green.light.g, blue.light.b);
    let through = vec3<f32>(red.through.r, green.through.g, blue.through.b);
    let out = normalize(green.out + BULGE * green.end);
    let back = trace(green.end, reflect(direction, -out));
    let sky = 0.16 * vec3<f32>(room(-red.out), room(-green.out), room(-blue.out));
    let again = 0.16 * room(back.out) + 1.2 * lamps(back.out);
    return light + through * (sky + REFLECTION * (back.light + back.through * again));
}

/// `color` as seen through the face in front: a film of its own colour, reflections, a rim where
/// it turns away, and its edges. `side` is how far the nearest edge is.
fn film(color: vec3<f32>, face: u32, side: f32, entry: vec3<f32>, ray: vec3<f32>) -> vec3<f32> {
    let plane = cube.faces[face * PARTS].xyz;
    let near = normalize(-plane * sign(dot(plane, ray)) + BULGE * entry);
    let tint = cube.colors[face].rgb;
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
    // The face in front.
    var nearest = 100.0;
    var side = 0.0;
    var face = 0u;
    for (var i = 0u; i < FACES; i++) {
        let plane = cube.faces[i * PARTS];
        let far = distance_to(plane, dot(plane.xyz, ray), eye);
        if far > 0.0 && far < nearest {
            let inside = inside_face(i, eye + far * ray);
            if inside >= 0.0 {
                nearest = far;
                side = inside;
                face = i;
            }
        }
    }
    if nearest > 99.0 {
        return vec3<f32>(0.05);
    }
    let entry = eye + nearest * ray;
    let plane = cube.faces[face * PARTS].xyz;
    let normal = -plane * sign(dot(plane, ray));
    let near = normalize(normal + BULGE * entry);

    var color = look_through(entry, ray, near);
    color = film(color, face, side, entry, ray);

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
        // The shorter way round.
        let across = (off - TAU * round(off / TAU)) / (0.09 + 0.02 * one);
        // The three colours leave side by side.
        let split = vec3<f32>(across) - vec3<f32>(-0.7, 0.0, 0.7);
        let shimmer = 0.6 + 0.4 * sin(globals.time * (0.9 + 0.23 * one) + 2.0 * one);
        rays += exp(-split * split) * shimmer;
    }
    rays *= RAY_LIGHT * exp(-2.0 * max(r - 0.8, 0.0));
    // Gone before the edge of the quad.
    return (RING_LIGHT * ring + rays) * power * (1.0 - smoothstep(1.7, LIMIT, r));
}

@fragment
fn fragment(in: Varyings) -> @location(0) vec4<f32> {
    if in.world_y > edge.top {
        discard;
    }
    let p = in.local;
    let pixel = fwidth(p.x);
    if dot(p, p) >= LIMIT * LIMIT {
        discard;
    }
    let away = from_gem(p);
    let outside = length(away);

    // Back to front, premultiplied: shadow, light, outline, glass.
    let inside = cover(outside, pixel);
    var color = vec4<f32>(0.0);
    // The glass hides the others, except at its edge.
    if inside < 0.5 {
        let shadow = 0.42 * exp(-length(from_gem(p - SHADOW_OFFSET)) / 0.05);
        color = vec4<f32>(halo(p), shadow);
        let outline = cover(outside - 0.028, pixel) * 0.85;
        color = mix(color, vec4<f32>(0.01, 0.012, 0.03, 1.0), outline);
    }
    if inside > 0.0 {
        // Half a pixel outside there is nothing for a ray to hit, so look just inside.
        let at = mix(p - away, edge.middle, 0.004);
        color = mix(color, vec4<f32>(glass(at), 1.0), min(1.0, 2.0 * inside));
    }
    return to_output(color * cube.alpha);
}
