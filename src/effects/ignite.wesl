// The making of a flame gem: it lights up and ignites with a flash, like a new star. That leaves it in
// a corona that fades, while the light blows a shell of glowing gas away. Nothing goes round the gem,
// which would make the whole effect seem to rotate.
//
// Space: 1 unit is a cell, with the middle of the gem at 0. Nothing may reach the edge of the
// quad, HALF_SIZE in ignite.rs.

import bevy_sprite_render::mesh2d::vertex_input::Vertex;
import openjeweled::common::{noise, to_output};
import openjeweled::effects::burst::{Varyings, burst_vertex, fire};

/// When the gem ignites, as a part of the whole.
const CATCH: f32 = 0.14;
/// Radius of the gem, about.
const GEM: f32 = 0.47;
/// How far the gas is blown.
const BLOWN: f32 = 1.45;
/// How many times quicker the gas is gone than the corona.
const GUST: f32 = 1.8;
/// How bright the corona is.
const CORONA: f32 = 0.85;
/// Nothing is drawn farther from the middle than this.
const LIMIT: f32 = 1.75;

@vertex
fn vertex(vertex: Vertex) -> Varyings {
    return burst_vertex(vertex, vertex.instance_index);
}

/// Cloudy noise, 0 to 1, mostly near the middle. Each layer is turned, to hide the grid.
fn clouds(p: vec2<f32>) -> f32 {
    let turn = mat2x2<f32>(1.6, 1.2, -1.2, 1.6);
    let q = turn * p + 17.3;
    return (0.5 * noise(p) + 0.25 * noise(q) + 0.125 * noise(turn * q + 17.3)) / 0.875;
}

/// The colour of thin gas that is lit from within: dark dust, then the red of hydrogen, then fire.
fn gas(heat: f32) -> vec3<f32> {
    let cold = mix(vec3<f32>(0.035, 0.012, 0.05), vec3<f32>(0.42, 0.035, 0.10), smoothstep(0.0, 0.4, heat));
    return mix(cold, fire(heat), smoothstep(0.3, 0.6, heat));
}

/// The gas around the gem, blown away as it ignites. `blown` runs from 0 to 1.
fn blown_gas(p: vec2<f32>, r: f32, way: vec2<f32>, blown: f32, shift: vec2<f32>) -> vec4<f32> {
    let left = 1.0 - blown;
    let radius = mix(GEM * 0.8, BLOWN, 1.0 - left * left * left);
    let puffs = clouds(p / radius * 3.2 + shift) - 0.5;
    let threads = noise(way * (5.0 + 1.5 * r / radius) + shift.yx) - 0.5;
    // A sharp front, and wisps that trail behind it.
    let d = r - radius - 0.5 * puffs * radius - 0.16 * threads;
    let shell = select(exp(d / (0.10 + 0.22 * blown)), exp(-d * d / 0.003), d > 0.0);
    let thin = smoothstep(-0.25, 0.3, puffs + 0.6 * threads + 0.35 - 0.75 * blown);
    let cover = shell * thin * left * smoothstep(0.0, 0.06, blown);
    let heat = 0.62 * left * left * left + 0.4 * puffs + 0.16;
    // Thin gas mostly glows, and hides little.
    return vec4<f32>(gas(heat), 0.35) * cover * 0.8;
}

/// Streams of light around the gem.
fn corona(r: f32, way: vec2<f32>, after: f32, shift: vec2<f32>) -> vec4<f32> {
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
    let color = mix(vec3<f32>(1.0, 0.24, 0.04), vec3<f32>(1.0, 0.68, 0.30), exp(-9.0 * above));
    return vec4<f32>(color * light * CORONA, 0.0);
}

/// The flash as it ignites. Only adds light.
fn flash(r: f32, gather: f32, after: f32) -> vec4<f32> {
    let light = gather * gather * exp(-9.0 * after);
    let core = 1.2 * exp(-7.0 * r * r);
    let halo = 0.55 * exp(-2.2 * r * r);
    return vec4<f32>(
        (vec3<f32>(1.0, 0.93, 0.80) * core + vec3<f32>(1.0, 0.55, 0.22) * halo) * light,
        0.0,
    );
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

    var color = flash(r, gather, after);
    if after > 0.0 {
        color += blown_gas(p, r, way, min(GUST * after, 1.0), shift) + corona(r, way, after, shift);
    }
    return to_output(color * (1.0 - smoothstep(1.45, LIMIT, r)));
}
