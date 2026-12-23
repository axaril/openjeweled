// What shows the score and the level: a plate, and a jewel under it.
//
// Space: design pixels with y up, from the middle of the picture. It is symmetric, so shapes
// take the distance from the middle as x.

import bevy_sprite_render::mesh2d::vertex_output::VertexOutput;
import jewels::common::to_output;
import jewels::gold::{
    ENAMEL, SHADOW_OFFSET, cover, gold, jewel, nearer, over, shadow, wire, wire_normal,
};

const PINK: vec3<f32> = vec3<f32>(0.92, 0.20, 0.76);
/// Behind the score.
const FIELD: vec3<f32> = vec3<f32>(0.36, 0.05, 0.22);

/// The middles of the parts.
const PLATE: vec2<f32> = vec2<f32>(0.0, 50.0);
const LEVEL: vec2<f32> = vec2<f32>(0.0, -74.0);

/// The middle in the world.
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> place: vec4<f32>;

fn mirrored(p: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(abs(p.x), p.y);
}

/// A box with rounded corners.
fn rounded(p: vec2<f32>, half: vec2<f32>, radius: f32) -> f32 {
    let q = abs(p) - half + radius;
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - radius;
}

/// Where the score is.
fn field(p: vec2<f32>) -> f32 {
    return rounded(p - PLATE, vec2<f32>(108.0, 27.0), 20.0);
}

/// The outside of the plate: pointed at the ends and a little higher in the middle.
fn plate(p: vec2<f32>) -> f32 {
    let q = abs(p - PLATE);
    let slanted = normalize(vec2<f32>(0.80, 0.60));
    return max(
        dot(q, slanted) - 120.0,
        q.y - 39.0 - 6.0 * smoothstep(80.0, 0.0, q.x),
    );
}

/// The jewel with the level, a kite with its corners cut off. As `hexagon` in gold.wesl.
fn kite(from_middle: vec2<f32>) -> vec3<f32> {
    let p = mirrored(from_middle) - LEVEL;
    let toward = vec2<f32>(select(1.0, -1.0, from_middle.x < 0.0), 1.0);
    let upper = vec2<f32>(0.723, 0.691);
    let lower = vec2<f32>(0.675, -0.738);
    var edge = vec3<f32>(dot(p, upper) - 47.0, upper * toward);
    let below = dot(p, lower) - 76.0;
    if below > edge.x {
        edge = vec3<f32>(below, lower * toward);
    }
    if -p.y - 44.0 > edge.x {
        edge = vec3<f32>(-p.y - 44.0, 0.0, -1.0);
    }
    return edge;
}

/// All solid gold, as distance and half thickness.
fn metal(from_middle: vec2<f32>) -> vec2<f32> {
    let p = mirrored(from_middle);
    let around_plate = nearer(wire(plate(p), 5.0), wire(field(p), 4.0));
    return nearer(around_plate, wire(kite(p).x - 4.0, 5.0));
}

/// Everything, for the shadow.
fn silhouette(from_middle: vec2<f32>) -> f32 {
    let p = mirrored(from_middle);
    return min(plate(p) - 5.0, kite(p).x - 9.0);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = in.world_position.xy - place.xy;
    let pixel = max(fwidth(p.x), 0.001);
    let half = mirrored(p);
    var color = vec4<f32>(0.0, 0.0, 0.0, shadow(silhouette(p - SHADOW_OFFSET)));

    let here = metal(p);
    // What is set in gold is darker next to it.
    let inset = mix(0.55, 1.0, smoothstep(0.0, 7.0, here.x));

    let height = (p.y - PLATE.y) / 40.0;
    color = over(color, ENAMEL * (0.62 + 0.25 * height) * inset, cover(plate(half), pixel));
    let glow = FIELD * (1.0 - 0.45 * height) * inset;
    color = over(color, glow, cover(field(half), pixel));

    let level = kite(p);
    let level_height = clamp((p.y - LEVEL.y) / 44.0, -1.0, 1.0);
    color = over(color, jewel(level, 13.0, level_height, PINK), cover(level.x, pixel));
    let step = 0.5;
    let slope = vec2<f32>(
        metal(p + vec2<f32>(step, 0.0)).x - metal(p - vec2<f32>(step, 0.0)).x,
        metal(p + vec2<f32>(0.0, step)).x - metal(p - vec2<f32>(0.0, step)).x,
    );
    color = over(color, gold(wire_normal(here, slope)), cover(here.x, pixel));

    return to_output(color);
}
