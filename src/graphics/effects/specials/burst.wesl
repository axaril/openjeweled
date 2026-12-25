// Shared by the effects that are played once, which import it as `openjeweled::graphics::effects::specials::burst`.

import bevy_sprite_render::mesh2d::{
    functions as mesh_functions,
    vertex_input::{Vertex, decompress_vertex},
};
import openjeweled::graphics::material::common::noise;

/// Width of the soft edge of a shape.
const EDGE: f32 = 0.02;
const TAU: f32 = 6.2831853;
/// Radius of a gem, about, for the light around a special gem that is made.
const GEM: f32 = 0.47;
/// How bright the corona is.
const CORONA: f32 = 0.85;

struct Varyings {
    @builtin(position) position: vec4<f32>,
    @location(0) local: vec2<f32>,
    /// 0 to 1.
    @location(1) @interpolate(flat) progress: f32,
    @location(2) @interpolate(flat) seed: f32,
    @location(3) world: vec2<f32>,
}

/// The vertex shader of these effects.
/// `index` must be `vertex.instance_index`, read in the entry point itself. In a function that is given all
/// of `vertex` it is wrong on DirectX 12, see https://github.com/gfx-rs/naga/issues/2416.
fn burst_vertex(vertex: Vertex, index: u32) -> Varyings {
    let v = decompress_vertex(vertex, index);
    let world = mesh_functions::mesh2d_position_local_to_world(
        mesh_functions::get_world_from_local(index),
        vec4<f32>(v.position, 1.0),
    );
    // Packed by `pack` in burst.rs.
    let tag = mesh_functions::get_tag(index);
    var out: Varyings;
    out.position = mesh_functions::mesh2d_position_world_to_clip(world);
    out.local = v.position.xy;
    out.world = world.xy;
    out.progress = f32(tag & 0xffffu) / 65535.0;
    out.seed = f32((tag >> 16u) % 97u) * 7.0;
    return out;
}

/// 0 below `limit` and 1 above it.
fn cut(limit: f32, x: f32) -> f32 {
    return smoothstep(limit - EDGE, limit + EDGE, x);
}

/// From smoke to white hot. The colours run into each other, but still show as bands.
fn fire(heat: f32) -> vec3<f32> {
    var color = vec3<f32>(0.14, 0.012, 0.015);
    color = mix(color, vec3<f32>(0.62, 0.03, 0.008), smoothstep(0.02, 0.24, heat));
    color = mix(color, vec3<f32>(1.0, 0.17, 0.01), smoothstep(0.22, 0.44, heat));
    color = mix(color, vec3<f32>(1.0, 0.50, 0.03), smoothstep(0.44, 0.68, heat));
    color = mix(color, vec3<f32>(1.0, 0.85, 0.30), smoothstep(0.68, 0.92, heat));
    return mix(color, vec3<f32>(1.0, 1.0, 0.92), smoothstep(0.92, 1.2, heat));
}

/// Streams of light around a special gem that has just been made. Only adds light. `way` points from
/// the middle to here, `after` runs from 0 to 1, and `shift` makes each different. The light is
/// `inner` close to the gem and `outer` farther away.
fn corona(
    r: f32,
    way: vec2<f32>,
    after: f32,
    shift: vec2<f32>,
    outer: vec3<f32>,
    inner: vec3<f32>,
) -> vec4<f32> {
    let above = max(r - GEM * 0.92, 0.0);
    let drift = 0.8 * after;
    // Nearly the same all the way out, so they are rays.
    let broad = noise(way * (2.6 + 0.3 * r) + shift - drift);
    let fine = noise(way * (9.0 + 0.8 * r) - shift.yx + drift);
    let ray = 0.25 + 1.1 * broad * broad + 0.5 * broad * fine;
    let long = mix(0.10, 0.36, broad * broad) * (1.0 + 0.8 * exp(-6.0 * after));
    // Fainter over the gem, so as not to wash it out.
    let light = ray * exp(-above / long) * smoothstep(0.0, 0.08, after)
        * mix(0.3, 1.0, smoothstep(0.5 * GEM, GEM, r))
        * (1.0 - smoothstep(0.35, 1.0, after));
    let color = mix(outer, inner, exp(-9.0 * above));
    return vec4<f32>(color * light * CORONA, 0.0);
}

/// The flash as such a gem is made. Only adds light. `gather` runs from 0 to 1 before it, and `after`
/// from 0 to 1 from then on. It is `hot` in the middle, with a `halo`.
fn flash(r: f32, gather: f32, after: f32, hot: vec3<f32>, halo: vec3<f32>) -> vec4<f32> {
    let light = gather * gather * exp(-9.0 * after);
    let core = 1.2 * exp(-7.0 * r * r);
    let around = 0.55 * exp(-2.2 * r * r);
    return vec4<f32>((hot * core + halo * around) * light, 0.0);
}

/// Puts `color` over what is there. Both are premultiplied.
fn over(color: vec4<f32>, below: vec4<f32>) -> vec4<f32> {
    return color + below * (1.0 - color.a);
}
