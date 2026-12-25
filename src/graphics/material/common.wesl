// Shared by the other shaders, which import it as `openjeweled::graphics::material::common`.

@if(TONEMAP_IN_SHADER)
import bevy_core_pipeline::tonemapping;
@if(TONEMAP_IN_SHADER)
import bevy_sprite_render::mesh2d::view_bindings::view;
@if(SRGB_OUTPUT)
import bevy_render::color_operations::linear_to_srgb;
@if(OKLAB_OUTPUT)
import bevy_render::color_operations::linear_rgb_to_oklab;
import bevy_render::color_operations::srgb_to_linear;

/// How far the shock wave of an explosion gets, in cells.
const SHOCK: f32 = 2.3;

/// The last step of a fragment shader: converts the colour to what the screen expects.
fn to_output(linear: vec4<f32>) -> vec4<f32> {
    var color = linear;
@if(TONEMAP_IN_SHADER)
    color = tonemapping::tone_mapping(color, view.color_grading);
@if(SRGB_OUTPUT)
    color = vec4(linear_to_srgb(color.rgb), color.a);
@if(OKLAB_OUTPUT)
    color = vec4(linear_rgb_to_oklab(color.rgb), color.a);
    return color;
}

/// How much of a pixel is inside a shape, by the distance to its edge, negative inside.
fn cover(distance: f32, pixel: f32) -> f32 {
    return clamp(0.5 - distance / pixel, 0.0, 1.0);
}

/// Paints an sRGB colour over `under`, which is linear and premultiplied.
fn over(under: vec4<f32>, color: vec3<f32>, amount: f32) -> vec4<f32> {
    return mix(under, vec4<f32>(srgb_to_linear(color), 1.0), amount);
}

/// A random number from 0 to 1 for each cell. In whole numbers, as rounding errors would
/// show up as cuts in the flames.
fn hash(cell: vec2<i32>) -> f32 {
    var h = (bitcast<u32>(cell.x) * HASH_X) ^ (bitcast<u32>(cell.y) * HASH_Y);
    h = (h ^ (h >> 15u)) * 0x2c1b3c6du;
    h = (h ^ (h >> 12u)) * 0x297a2d39u;
    return f32((h ^ (h >> 15u)) & 0xffffu) / 65535.0;
}

const HASH_X: u32 = 0x8da6b343u;
const HASH_Y: u32 = 0xd8163841u;

/// `hash` of a cell and of the one to the right of it. The step to a neighbour is an addition, which
/// is quicker than multiplying again.
fn hash_pair(cell: vec2<i32>) -> vec2<f32> {
    let x = bitcast<u32>(cell.x) * HASH_X;
    var h = vec2<u32>(x, x + HASH_X) ^ vec2<u32>(bitcast<u32>(cell.y) * HASH_Y);
    h = (h ^ (h >> vec2<u32>(15u))) * 0x2c1b3c6du;
    h = (h ^ (h >> vec2<u32>(12u))) * 0x297a2d39u;
    return vec2<f32>((h ^ (h >> vec2<u32>(15u))) & vec2<u32>(0xffffu)) / 65535.0;
}

/// The same for four cells: this one, the one to the right, and the two above those.
fn hash_square(cell: vec2<i32>) -> vec4<f32> {
    let x = bitcast<u32>(cell.x) * HASH_X;
    let y = bitcast<u32>(cell.y) * HASH_Y;
    var h = vec4<u32>(x, x + HASH_X, x, x + HASH_X) ^ vec4<u32>(y, y, y + HASH_Y, y + HASH_Y);
    h = (h ^ (h >> vec4<u32>(15u))) * 0x2c1b3c6du;
    h = (h ^ (h >> vec4<u32>(12u))) * 0x297a2d39u;
    return vec4<f32>((h ^ (h >> vec4<u32>(15u))) & vec4<u32>(0xffffu)) / 65535.0;
}

/// Smooth noise from 0 to 1, with features about 1 unit in size.
fn noise(p: vec2<f32>) -> f32 {
    let cell = vec2<i32>(floor(p));
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let corners = hash_square(cell);
    let sides = mix(corners.xz, corners.yw, u.x);
    return mix(sides.x, sides.y, u.y);
}

/// The brightness of a flame gem's fire over time. `phase` keeps fires from flickering in
/// step.
fn flicker(time: f32, phase: f32) -> f32 {
    return 0.78 + 0.12 * sin(3.0 * time + phase) + 0.10 * sin(7.3 * time + 1.7 * phase);
}

/// How far the shock wave is from the middle of an explosion, in cells. `progress` is that
/// of the explosion, 0 to 1; the wave is quicker.
fn shock_radius(progress: f32) -> f32 {
    return SHOCK * (1.0 - pow(1.0 - min(progress * 1.5, 1.0), 2.5));
}
