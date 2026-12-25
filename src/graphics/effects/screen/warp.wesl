// Bends the finished picture around explosions: a ring that rides on the shock wave like a
// lens and splits light into its colours like one, and hot air that shimmers over the fire.
//
// Distances are in cells.

import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;
import openjeweled::graphics::material::common::shock_radius;

// Must match MAX_WAVES in warp.rs.
const MAX_WAVES: u32 = 24u;

/// How far the ring shifts the picture, and how wide it is.
const STRENGTH: f32 = 0.26;
const WIDTH: f32 = 0.42;
/// How far hot air shifts the picture.
const HAZE: f32 = 0.016;
/// How far apart the ring pulls red and blue, and how much wider than the ring that reaches.
const FRINGE: f32 = 0.18;
const FRINGE_WIDTH: f32 = 1.5;
/// In how many steps it goes from red to blue. Few would show as separate copies.
const COLORS: i32 = 5;
/// Beyond this an explosion bends nothing that can be seen.
const LIMIT: f32 = 3.5;

struct Warp {
    /// The middle, 0 to 1 with y down, the progress of the explosion, and its size.
    waves: array<vec4<f32>, MAX_WAVES>,
    /// Size of the picture in cells.
    size: vec2<f32>,
    count: u32,
    padding: u32,
}

@group(0) @binding(0) var picture: texture_2d<f32>;
@group(0) @binding(2) var<uniform> warp: Warp;

/// The picture between pixels. Bevy's sampler for this pass would take the nearest one,
/// which makes bent edges jagged.
fn sample(uv: vec2<f32>) -> vec4<f32> {
    let last = vec2<i32>(textureDimensions(picture)) - 1;
    let at = uv * vec2<f32>(last + 1) - 0.5;
    let corner = vec2<i32>(floor(at));
    let part = fract(at);
    let low = clamp(corner, vec2<i32>(0), last);
    let high = clamp(corner + 1, vec2<i32>(0), last);
    return mix(
        mix(textureLoad(picture, low, 0), textureLoad(picture, vec2<i32>(high.x, low.y), 0), part.x),
        mix(textureLoad(picture, vec2<i32>(low.x, high.y), 0), textureLoad(picture, high, 0), part.x),
        part.y,
    );
}

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    var shift = vec2<f32>(0.0);
    // From where red is taken to where blue is.
    var split = vec2<f32>(0.0);
    var overlap = 0.0;
    for (var i = 0u; i < warp.count; i++) {
        // A smaller one is the same picture, scaled down.
        let size = warp.waves[i].w;
        let p = (in.uv - warp.waves[i].xy) * warp.size / size;
        let t = warp.waves[i].z;
        let r = length(p);
        // The ring is gone before the hot air, which stays close.
        if r > select(LIMIT, 2.4, t >= 0.7) {
            continue;
        }

        let wave = shock_radius(t);
        let off = (r - wave) / WIDTH;
        let power = (1.0 - smoothstep(0.1, 0.7, t))
            // Weak until it has left the fire, to keep the points there readable.
            * smoothstep(0.7, 2.0, wave) * smoothstep(0.0, 0.5, r);
        let inwards = -p / max(r, 0.001) * power * size;
        shift += inwards * STRENGTH * exp(-off * off);
        let wide = off / FRINGE_WIDTH;
        let near = exp(-wide * wide);
        split += inwards * FRINGE * near;
        overlap += near * power;

        let hot = HAZE * smoothstep(0.0, 0.2, t) * (1.0 - smoothstep(0.5, 1.0, t))
            * (1.0 - smoothstep(1.2, 2.4, r));
        shift += size * hot * vec2<f32>(
            sin(p.y * 9.0 + t * 21.0) + 0.6 * sin(p.x * 13.0 + p.y * 6.0 + t * 34.0),
            sin(p.x * 8.0 - t * 17.0) + 0.6 * sin(p.y * 14.0 - p.x * 5.0 + t * 29.0),
        );
    }
    // Lightning sets off many side by side, which together would smear the gems.
    split /= max(1.0, 1.6 * overlap);
    // Most of the picture is left exactly as it was.
    if dot(shift, shift) + dot(split, split) < 0.000001 {
        return textureLoad(picture, vec2<i32>(in.position.xy), 0);
    }
    // Hot air bends all colours alike.
    let apart = split / warp.size * vec2<f32>(textureDimensions(picture));
    if dot(apart, apart) < 0.0004 {
        return sample(in.uv + shift / warp.size);
    }
    // Each colour is a little farther along than the one before.
    var color = vec4<f32>(0.0);
    var total = vec4<f32>(0.0);
    for (var i = 0; i < COLORS; i++) {
        let hue = 2.0 * f32(i) / f32(COLORS - 1) - 1.0;
        let weight = vec4<f32>(max(-hue, 0.0), 1.0 - abs(hue), max(hue, 0.0), 1.0);
        color += weight * sample(in.uv + (shift + 0.5 * hue * split) / warp.size);
        total += weight;
    }
    return color / total;
}
