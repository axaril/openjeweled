// Makes the finished picture look like a worn video tape, during a replay: washed out, with
// colours that smear, lines that jitter, and a band of bad tracking that wanders up.
//
// Distances are in heights of the picture. Nothing moves the picture up or down.

import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;
import openjeweled::graphics::material::common::{hash, noise};

/// How much of the colour is left.
const SATURATION: f32 = 0.3;
/// Lines in the height of the picture, and how dark the gaps between them are.
const LINES: f32 = 240.0;
const GAPS: f32 = 0.16;
/// How often the noise changes, per second.
const RATE: f32 = 24.0;
const GRAIN: f32 = 0.09;
/// How far the brightness and the colours are smeared, and how far the colours lag behind.
const BLUR: f32 = 0.0012;
const SMEAR: f32 = 0.007;
const LAG: f32 = 0.005;
/// How far lines move: each by itself, and as slow waves.
const JITTER: f32 = 0.0009;
const WOBBLE: f32 = 0.0022;
/// The band of bad tracking: how far it tears lines, its height, and the seconds between two.
const TEAR: f32 = 0.035;
const BAND: f32 = 0.035;
const BAND_PERIOD: f32 = 3.5;
/// The skewed strip along the bottom.
const FOOT: f32 = 0.022;

struct Tape {
    /// In seconds.
    time: f32,
    /// From 0, for an untouched picture, to 1.
    amount: f32,
    padding: vec2<f32>,
}

@group(0) @binding(0) var picture: texture_2d<f32>;
@group(0) @binding(2) var<uniform> tape: Tape;

/// A row of the picture, between pixels. `x` is in pixels. The square root is close to how
/// bright it looks.
fn sample(x: f32, row: i32) -> vec3<f32> {
    let last = i32(textureDimensions(picture).x) - 1;
    let left = i32(floor(x - 0.5));
    let color = mix(
        textureLoad(picture, vec2<i32>(clamp(left, 0, last), row), 0).rgb,
        textureLoad(picture, vec2<i32>(clamp(left + 1, 0, last), row), 0).rgb,
        fract(x - 0.5),
    );
    return sqrt(max(color, vec3<f32>(0.0)));
}

fn luma(color: vec3<f32>) -> f32 {
    return dot(color, vec3<f32>(0.299, 0.587, 0.114));
}

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let pixel = vec2<i32>(in.position.xy);
    let original = textureLoad(picture, pixel, 0);
    let amount = tape.amount;
    if amount <= 0.0 {
        return original;
    }
    let height = f32(textureDimensions(picture).y);
    let y = in.uv.y;
    let line = i32(floor(y * LINES));
    let frame = i32(floor(tape.time * RATE));

    let from_band = (y - 1.2 + 1.4 * fract(tape.time / BAND_PERIOD)) / BAND;
    let band = exp(-from_band * from_band);
    // The whole picture tears for a moment when the tape starts and stops.
    let torn = band + 3.0 * amount * (1.0 - amount);
    let foot = smoothstep(1.0 - FOOT, 1.0, y);

    var shift = WOBBLE * (2.0 * noise(vec2<f32>(y * 6.0, tape.time * 1.3)) - 1.0)
        + JITTER * (2.0 * hash(vec2<i32>(line, frame)) - 1.0)
        + TEAR * torn * (noise(vec2<f32>(y * 45.0, tape.time * 11.0)) - 0.35)
        + 0.07 * foot * (0.5 + noise(vec2<f32>(y * 200.0, tape.time * 9.0)));
    shift *= amount;
    let x = in.position.x + shift * height;

    // A tape keeps the brightness fairly sharp, but not the colours.
    let blur = BLUR * amount * height;
    let bright = luma(
        0.5 * sample(x, pixel.y) + 0.25 * (sample(x - blur, pixel.y) + sample(x + blur, pixel.y))
    );
    var tint = vec3<f32>(0.0);
    for (var i = -1; i <= 1; i++) {
        let by = (f32(i) * SMEAR - LAG) * amount * height;
        let color = sample(x + by, pixel.y);
        tint += (color - luma(color)) / 3.0;
    }
    var color = bright + tint * mix(1.0, SATURATION, amount);

    // Faded: black turns into a bluish grey, and white is dulled.
    color = mix(color, vec3<f32>(0.055, 0.065, 0.085) + 0.87 * color, amount);

    let across = in.position.x / height;
    let grain = hash(vec2<i32>(i32(across * LINES * 0.8) + frame * 131, line + frame * 317));
    color += amount * GRAIN * (1.0 + band) * (grain - 0.5);
    // Short white streaks where the tape has lost its coating.
    let start = hash(vec2<i32>(line, frame + 71));
    let streak = hash(vec2<i32>(i32(floor(across * 11.0 + start * 9.0)), line * 7 + frame * 193));
    color += amount * 0.4 * smoothstep(0.86, 1.0, streak) * min(band + foot, 1.0);

    // In a small window the lines would be too fine to draw, and leave a pattern.
    let visible = smoothstep(1.8, 3.0, height / LINES);
    color *= 1.0 - amount * GAPS * visible * (0.5 + 0.5 * cos(radians(360.0) * y * LINES));
    let edge = in.uv - 0.5;
    color *= 1.0 - amount * 0.45 * dot(edge, edge);

    color = clamp(color, vec3<f32>(0.0), vec3<f32>(1.0));
    return vec4<f32>(color * color, original.a);
}
