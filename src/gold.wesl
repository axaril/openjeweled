// Gold, enamel and shadows, shared by everything that is made like jewellery: the frame of the
// board, the necklace and the console. Imported as `jewels::gold`. Colours are in sRGB.

import bevy_render::color_operations::srgb_to_linear;

/// The gold from dark to light, and the enamel.
const BRONZE: vec3<f32> = vec3<f32>(0.30, 0.13, 0.05);
const GOLD: vec3<f32> = vec3<f32>(0.86, 0.56, 0.18);
const PALE: vec3<f32> = vec3<f32>(1.0, 0.93, 0.68);
const ENAMEL: vec3<f32> = vec3<f32>(0.50, 0.05, 0.36);

/// Pink glass: the light that gathers in it, its body, and the dark in its depth.
const LILAC: vec3<f32> = vec3<f32>(1.0, 0.72, 1.0);
const PINK: vec3<f32> = vec3<f32>(0.97, 0.46, 0.79);
const WINE: vec3<f32> = vec3<f32>(0.47, 0.0, 0.31);

/// Where the light comes from.
const LIGHT: vec3<f32> = vec3<f32>(-0.33, 0.74, 0.58);
/// The shadow: where it falls, how soft and how dark it is.
const SHADOW_OFFSET: vec2<f32> = vec2<f32>(3.0, -6.0);
const SHADOW_SOFTNESS: f32 = 9.0;
const SHADOW: f32 = 0.55;

/// The colour of gold that faces `normal`: a dark ground and a bright sky, as metal mirrors
/// what is around it.
fn gold(normal: vec3<f32>) -> vec3<f32> {
    let facing = dot(normal, LIGHT);
    var color = mix(BRONZE, GOLD, smoothstep(-0.35, 0.55, facing));
    color = mix(color, PALE, smoothstep(0.72, 0.98, facing));
    // Light thrown back from below.
    return color + 0.22 * GOLD * smoothstep(0.55, 0.95, -normal.y);
}

/// The normal of round wire. `metal` is the distance to it, negative inside, and half its
/// thickness; `slope` points away from its middle.
fn wire_normal(metal: vec2<f32>, slope: vec2<f32>) -> vec3<f32> {
    let lean = clamp(1.0 + metal.x / metal.y, 0.0, 0.98);
    return vec3<f32>(slope / max(length(slope), 0.001) * lean, sqrt(1.0 - lean * lean));
}

/// How dark the shadow is at a distance from what casts it.
fn shadow(distance: f32) -> f32 {
    return SHADOW * smoothstep(SHADOW_SOFTNESS, -SHADOW_SOFTNESS, distance);
}

/// How much of a pixel is inside a shape.
fn cover(distance: f32, pixel: f32) -> f32 {
    return clamp(0.5 - distance / pixel, 0.0, 1.0);
}

/// Paints an sRGB colour over `under`, which is linear and premultiplied.
fn over(under: vec4<f32>, color: vec3<f32>, amount: f32) -> vec4<f32> {
    let linear = srgb_to_linear(clamp(color, vec3<f32>(0.0), vec3<f32>(1.0)));
    return mix(under, vec4<f32>(linear, 1.0), amount);
}

/// The nearer of two pieces of metal.
fn nearer(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    return select(b, a, a.x < b.x);
}

/// Wire that follows a line at `distance`.
fn wire(distance: f32, half: f32) -> vec2<f32> {
    return vec2<f32>(abs(distance) - half, half);
}

/// A long hexagonal jewel with its middle at the origin: the distance to its edge, negative
/// inside, and the way its nearest side faces.
fn hexagon(p: vec2<f32>, size: vec2<f32>) -> vec3<f32> {
    let q = abs(p);
    let slanted = normalize(vec2<f32>(size.y, 0.34 * size.x));
    let side = dot(q, slanted) - size.x * slanted.x;
    let top = q.y - size.y;
    let toward = select(vec2<f32>(1.0), vec2<f32>(-1.0), p < vec2<f32>(0.0));
    if side > top {
        return vec3<f32>(side, slanted * toward);
    }
    return vec3<f32>(top, 0.0, toward.y);
}

/// The colour of a cut jewel. `edge` is as `hexagon` returns it, `bevel` the width of the facets
/// around the flat top, and `height` runs from -1 at the bottom of the jewel to 1 at its top.
fn jewel(edge: vec3<f32>, bevel: f32, height: f32, color: vec3<f32>) -> vec3<f32> {
    let facing = dot(vec3<f32>(0.75 * edge.yz, 0.66), LIGHT);
    let facet = mix(0.35 * color, color, smoothstep(-0.3, 0.55, facing))
        + 0.55 * smoothstep(0.6, 1.0, facing);
    // Light that enters at the top comes out at the bottom.
    let table = color * (0.80 + 0.12 * height) + 0.30 * smoothstep(0.1, -1.0, height)
        + 0.22 * smoothstep(0.15, 0.25, height);
    let inside = -edge.x - bevel;
    let shine = 0.35 * smoothstep(1.6, 0.0, abs(inside));
    return mix(facet, table, smoothstep(-0.7, 0.7, inside)) + shine;
}
