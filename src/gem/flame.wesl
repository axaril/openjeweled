// The fire around a flame gem: a thin fringe of flames that follows the gem's silhouette. It
// is drawn behind the gem.
//
// Space: as in gem.wesl, 1 unit is half a cell.

import bevy_sprite_render::mesh2d::{vertex_input::Vertex, view_bindings::globals};
import openjeweled::common::{flicker, noise, to_output};
import openjeweled::gem::aura::{Varyings, aura_vertex_within, edge, from_gem};

/// How far the flames reach from the gem, at the sides and at the top.
const REACH: f32 = 0.13;
const REACH_UP: f32 = 0.34;
/// How far the glow reaches. More than the flames, so there is nothing to draw beyond it.
const GLOW_REACH: f32 = 0.42;

@vertex
fn vertex(vertex: Vertex) -> Varyings {
    return aura_vertex_within(vertex, vertex.instance_index, GLOW_REACH);
}

/// Noise that rises, the finer parts faster.
fn turbulence(p: vec2<f32>, time: f32) -> f32 {
    return 0.55 * noise(p * vec2<f32>(3.2, 1.9) - vec2<f32>(0.0, 3.4 * time))
        + 0.30 * noise(p * vec2<f32>(6.5, 3.8) - vec2<f32>(3.0, 7.5 * time))
        + 0.15 * noise(p * vec2<f32>(13.0, 8.0) - vec2<f32>(7.0, 14.0 * time));
}

/// The colour of the flames, from the tips to the hottest part.
fn fire(heat: f32) -> vec3<f32> {
    let color = mix(vec3<f32>(0.8, 0.06, 0.0), vec3<f32>(1.0, 0.30, 0.02), smoothstep(0.0, 0.5, heat));
    return mix(color, vec3<f32>(1.0, 0.72, 0.20), smoothstep(0.5, 1.0, heat));
}

@fragment
fn fragment(in: Varyings) -> @location(0) vec4<f32> {
    if in.world_y > edge.top {
        discard;
    }
    let p = in.local;
    let time = globals.time;
    // Keeps neighbouring flames from moving in step. The same phase as `light` in gem.rs.
    let seed = f32(in.gem) * 7.31;
    let away = from_gem(p);
    let distance = length(away);
    if distance >= GLOW_REACH {
        discard;
    }
    let up = max(away.y / max(distance, 0.001), 0.0);

    let rough = turbulence(p * 1.3 + vec2<f32>(seed % 97.0, 0.0), time * 0.7);
    let reach = mix(REACH, REACH_UP, up * up);
    // 1 at the gem, 0 where the longest flames end.
    let left = 1.0 - distance / reach;
    let heat = left + (rough - 0.64) * 1.3;
    let body = smoothstep(0.0, 0.35, heat) * smoothstep(0.0, 0.25, left);

    let glow = 0.40 * flicker(time, seed) * exp(-distance * 9.0) * (1.0 - smoothstep(0.25, GLOW_REACH, distance));

    // Premultiplied: the glow adds light, and the flames mostly cover what is behind them.
    var color = vec4<f32>(
        fire(heat) * body * 0.9 + vec3<f32>(1.0, 0.28, 0.03) * glow * (1.0 - body),
        0.7 * body,
    );
    return to_output(color);
}
