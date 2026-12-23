// Shared by flame.wesl and lightning.wesl, which import it as `openjeweled::gem::aura`: what
// surrounds a special gem and follows its silhouette.
//
// Space: as in gem.wesl, 1 unit is half a cell.

import bevy_sprite_render::mesh2d::{
    functions as mesh_functions,
    vertex_input::{Vertex, decompress_vertex},
};

// Must match MAX_CORNERS in aura.rs.
const MAX_CORNERS: u32 = 24u;

struct Edge {
    /// The gem's silhouette, anticlockwise.
    corners: array<vec4<f32>, MAX_CORNERS>,
    corner_count: u32,
    /// World height above which nothing is drawn.
    top: f32,
    /// The middle of the silhouette, which need not be that of the cell.
    middle: vec2<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> edge: Edge;

struct Varyings {
    @builtin(position) position: vec4<f32>,
    @location(0) local: vec2<f32>,
    /// The number of the gem.
    @location(1) @interpolate(flat) gem: u32,
    @location(2) world_y: f32,
}

/// The vertex shader of these.
fn aura_vertex(vertex: Vertex) -> Varyings {
    let v = decompress_vertex(vertex, vertex.instance_index);
    let world = mesh_functions::mesh2d_position_local_to_world(
        mesh_functions::get_world_from_local(vertex.instance_index),
        vec4<f32>(v.position, 1.0),
    );
    var out: Varyings;
    out.position = mesh_functions::mesh2d_position_world_to_clip(world);
    out.local = v.position.xy;
    out.gem = mesh_functions::get_tag(vertex.instance_index);
    out.world_y = world.y;
    return out;
}

/// The way from the nearest point of the gem to `p`. Zero inside the gem.
fn from_gem(p: vec2<f32>) -> vec2<f32> {
    var nearest = vec2<f32>(100.0);
    var inside = true;
    for (var i = 0u; i < edge.corner_count; i++) {
        let a = edge.corners[i].xy;
        let side = edge.corners[(i + 1u) % edge.corner_count].xy - a;
        let to = p - a;
        if side.x * to.y - side.y * to.x < 0.0 {
            inside = false;
        }
        let away = to - side * saturate(dot(to, side) / dot(side, side));
        if dot(away, away) < dot(nearest, nearest) {
            nearest = away;
        }
    }
    return select(nearest, vec2<f32>(0.0), inside);
}

/// The point on the edge of the gem in this direction from its middle, and in z and w the way
/// out of the gem there.
fn edge_toward(direction: vec2<f32>) -> vec4<f32> {
    var nearest = 4.0;
    var out = direction;
    for (var i = 0u; i < edge.corner_count; i++) {
        let a = edge.corners[i].xy;
        let side = edge.corners[(i + 1u) % edge.corner_count].xy - a;
        let outwards = vec2<f32>(side.y, -side.x);
        let speed = dot(direction, outwards);
        if speed > 0.0001 {
            let far = dot(a - edge.middle, outwards) / speed;
            if far < nearest {
                nearest = far;
                out = normalize(outwards);
            }
        }
    }
    return vec4<f32>(edge.middle + nearest * direction, out);
}
