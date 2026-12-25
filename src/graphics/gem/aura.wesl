// Shared by flame.wesl and lightning.wesl, which import it as `openjeweled::graphics::gem::aura`: what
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
/// `index` must be `vertex.instance_index`, read in the entry point itself. In a function that is given all
/// of `vertex` it is wrong on DirectX 12, see https://github.com/gfx-rs/naga/issues/2416.
fn aura_vertex(vertex: Vertex, index: u32) -> Varyings {
    let v = decompress_vertex(vertex, index);
    return aura_corner(index, v.position.xy);
}

/// The same for what reaches no farther than `reach` from the gem, on a rectangle that just fits.
fn aura_vertex_within(vertex: Vertex, index: u32, reach: f32) -> Varyings {
    let v = decompress_vertex(vertex, index);
    var low = edge.corners[0].xy;
    var high = low;
    for (var i = 1u; i < edge.corner_count; i++) {
        low = min(low, edge.corners[i].xy);
        high = max(high, edge.corners[i].xy);
    }
    return aura_corner(index, select(low - reach, high + reach, v.position.xy > vec2<f32>(0.0)));
}

/// A corner of the rectangle that it is drawn on, at `local`.
fn aura_corner(index: u32, local: vec2<f32>) -> Varyings {
    let world = mesh_functions::mesh2d_position_local_to_world(
        mesh_functions::get_world_from_local(index),
        vec4<f32>(local, 0.0, 1.0),
    );
    var out: Varyings;
    out.position = mesh_functions::mesh2d_position_world_to_clip(world);
    out.local = local;
    out.gem = mesh_functions::get_tag(index);
    out.world_y = world.y;
    return out;
}

/// The way from the nearest point of the gem's edge to `p`, and in z how far that is, negative inside
/// the gem.
fn from_edge(p: vec2<f32>) -> vec3<f32> {
    var nearest = vec2<f32>(100.0);
    var least = 20000.0;
    var inside = true;
    var a = edge.corners[0].xy;
    for (var i = 1u; i <= edge.corner_count; i++) {
        let b = edge.corners[select(i, 0u, i == edge.corner_count)].xy;
        let side = b - a;
        let to = p - a;
        if side.x * to.y - side.y * to.x < 0.0 {
            inside = false;
        }
        let away = to - side * saturate(dot(to, side) / dot(side, side));
        let far = dot(away, away);
        if far < least {
            least = far;
            nearest = away;
        }
        a = b;
    }
    let far = sqrt(least);
    return vec3<f32>(nearest, select(far, -far, inside));
}

/// The way from the nearest point of the gem to `p`. Zero inside the gem.
fn from_gem(p: vec2<f32>) -> vec2<f32> {
    let away = from_edge(p);
    return select(vec2<f32>(0.0), away.xy, away.z > 0.0);
}

/// The point on the edge of the gem in this direction from its middle, and in z and w the way
/// out of the gem there.
fn edge_toward(direction: vec2<f32>) -> vec4<f32> {
    var nearest = 4.0;
    var out = direction;
    var a = edge.corners[0].xy;
    for (var i = 1u; i <= edge.corner_count; i++) {
        let b = edge.corners[select(i, 0u, i == edge.corner_count)].xy;
        let side = b - a;
        let outwards = vec2<f32>(side.y, -side.x);
        let speed = dot(direction, outwards);
        if speed > 0.0001 {
            let far = dot(a - edge.middle, outwards) / speed;
            if far < nearest {
                nearest = far;
                out = outwards;
            }
        }
        a = b;
    }
    return vec4<f32>(edge.middle + nearest * direction, normalize(out));
}
