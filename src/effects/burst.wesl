// Shared by the effects that are played once, which import it as `openjeweled::effects::burst`.

import bevy_sprite_render::mesh2d::{
    functions as mesh_functions,
    vertex_input::{Vertex, decompress_vertex},
};

/// Width of the soft edge of a shape.
const EDGE: f32 = 0.02;
const TAU: f32 = 6.2831853;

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

/// Puts `color` over what is there. Both are premultiplied.
fn over(color: vec4<f32>, below: vec4<f32>) -> vec4<f32> {
    return color + below * (1.0 - color.a);
}
