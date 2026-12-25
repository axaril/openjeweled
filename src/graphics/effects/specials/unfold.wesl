// The making of a hypercube: a flash, and rays of light that stream from it and fade, as from a new
// flame gem, but in the colours of the flares when it goes off. The picture is bent meanwhile, see
// warp.wesl.
//
// Space: 1 unit is a cell, with the middle of the hypercube at 0. Nothing may reach the edge of the
// quad, HALF_SIZE in unfold.rs.

import bevy_sprite_render::mesh2d::vertex_input::Vertex;
import openjeweled::graphics::material::common::{noise, to_output};
import openjeweled::graphics::effects::specials::burst::{Varyings, burst_vertex, corona, flash};

/// When it flashes, as a part of the whole.
const CATCH: f32 = 0.14;
/// Nothing is drawn farther from the middle than this.
const LIMIT: f32 = 1.75;

const BLUE: vec3<f32> = vec3<f32>(0.08, 0.38, 1.0);
const PINK: vec3<f32> = vec3<f32>(1.0, 0.14, 0.50);

@vertex
fn vertex(vertex: Vertex) -> Varyings {
    return burst_vertex(vertex, vertex.instance_index);
}

@fragment
fn fragment(in: Varyings) -> @location(0) vec4<f32> {
    let p = in.local;
    let r = length(p);
    if r >= LIMIT {
        return vec4<f32>(0.0);
    }
    let way = p / max(r, 0.001);
    let shift = vec2<f32>(in.seed, in.seed * 0.7);
    let gather = min(in.progress / CATCH, 1.0);
    let after = max((in.progress - CATCH) / (1.0 - CATCH), 0.0);

    var color = flash(r, gather, after, vec3<f32>(0.94, 0.96, 1.0), vec3<f32>(0.45, 0.50, 1.0));
    if after > 0.0 {
        // Some rays are blue and some pink.
        let outer = mix(BLUE, PINK, smoothstep(0.35, 0.65, noise(way * 2.2 + shift.yx + 31.0)));
        color += corona(r, way, after, shift, outer, mix(outer, vec3<f32>(1.0), 0.5));
    }
    return to_output(color * (1.0 - smoothstep(1.45, LIMIT, r)));
}
