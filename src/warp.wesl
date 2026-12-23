// Bends the finished picture around explosions: a ring that rides on the shock wave like a
// lens, and hot air that shimmers over the fire.
//
// Distances are in cells.

import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;

// Must match MAX_WAVES in warp.rs.
const MAX_WAVES: u32 = 8u;
// Must match SHOCK in blast.wesl.
const SHOCK: f32 = 2.3;

/// How far the ring shifts the picture, and how wide it is.
const STRENGTH: f32 = 0.26;
const WIDTH: f32 = 0.42;
/// How far hot air shifts the picture.
const HAZE: f32 = 0.016;
/// How much more blue is bent than red, which gives the ring coloured edges.
const FRINGE: f32 = 0.14;

struct Warp {
    /// The middle, 0 to 1 with y down, and the progress of the explosion.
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
    for (var i = 0u; i < warp.count; i++) {
        let p = (in.uv - warp.waves[i].xy) * warp.size;
        let t = warp.waves[i].z;
        let r = length(p);

        // The same path as the wave in blast.wesl.
        let wave = SHOCK * (1.0 - pow(1.0 - min(t * 1.5, 1.0), 2.5));
        let off = (r - wave) / WIDTH;
        let ring = STRENGTH * exp(-off * off) * (1.0 - smoothstep(0.1, 0.7, t))
            // Weak until it has left the fire, to keep the points there readable.
            * smoothstep(0.7, 2.0, wave) * smoothstep(0.0, 0.5, r);
        shift -= p / max(r, 0.001) * ring;

        let hot = HAZE * smoothstep(0.0, 0.2, t) * (1.0 - smoothstep(0.5, 1.0, t))
            * (1.0 - smoothstep(1.2, 2.4, r));
        shift += hot * vec2<f32>(
            sin(p.y * 9.0 + t * 21.0) + 0.6 * sin(p.x * 13.0 + p.y * 6.0 + t * 34.0),
            sin(p.x * 8.0 - t * 17.0) + 0.6 * sin(p.y * 14.0 - p.x * 5.0 + t * 29.0),
        );
    }
    // Most of the picture is left exactly as it was.
    if dot(shift, shift) < 0.000001 {
        return textureLoad(picture, vec2<i32>(in.position.xy), 0);
    }
    let by = shift / warp.size;
    let middle = sample(in.uv + by);
    return vec4<f32>(
        sample(in.uv + by * (1.0 - FRINGE / 2.0)).r,
        middle.g,
        sample(in.uv + by * (1.0 + FRINGE / 2.0)).b,
        middle.a,
    );
}
