// The ignition meter: a glass tube with orange liquid that sloshes about, and that burns during blazing
// speed.
//
// Space: design pixels with y up, from the middle of the tube.

import bevy_sprite_render::mesh2d::{vertex_output::VertexOutput, view_bindings::globals};
import openjeweled::common::{cover, noise, over, to_output};

/// In sRGB, as are the others.
const GLASS: vec3<f32> = vec3<f32>(0.03, 0.02, 0.02);
const RIM: vec3<f32> = vec3<f32>(0.45, 0.40, 0.38);
const DEEP: vec3<f32> = vec3<f32>(0.80, 0.22, 0.0);
const BRIGHT: vec3<f32> = vec3<f32>(1.0, 0.60, 0.08);
const HOT: vec3<f32> = vec3<f32>(1.0, 0.93, 0.62);

const BORDER: f32 = 2.0;
/// Between the glass and the liquid.
const GAP: f32 = 2.0;
/// How high the flames get.
const FLAMES: f32 = 95.0;

/// As `Look` in meter.rs.
struct Look {
    /// The middle in the world.
    middle: vec2<f32>,
    /// Half the size of the tube.
    half_size: vec2<f32>,
    /// How much of the tube is full, from 0 to 1.
    level: f32,
    /// How much it burns, from 0 to 1.
    heat: f32,
    padding: vec2<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> look: Look;

/// The distance to a tube with round ends.
fn tube(p: vec2<f32>, half: vec2<f32>) -> f32 {
    let q = vec2<f32>(max(abs(p.x) - (half.x - half.y), 0.0), p.y);
    return length(q) - half.y;
}

/// How bright the fire above the liquid is. `end` is where the liquid ends.
fn fire(p: vec2<f32>, end: f32) -> f32 {
    let height = (p.y + 0.3 * look.half_size.y) / FLAMES;
    if height < 0.0 || height > 1.0 {
        return 0.0;
    }
    let time = globals.time;
    let sway = 14.0 * height * (noise(vec2<f32>(p.x / 60.0, time * 1.7)) - 0.5);
    let x = p.x + sway;
    let tongues = 0.65 * noise(vec2<f32>(x / 26.0, p.y / 42.0 - time * 3.4))
        + 0.35 * noise(vec2<f32>(x / 11.0 + 40.0, p.y / 20.0 - time * 5.6));
    // It goes out towards both ends.
    let sides = smoothstep(0.0, 24.0, x + look.half_size.x) * smoothstep(0.0, 24.0, end - x);
    return clamp((tongues * 1.5 - 0.25 - 1.15 * height) * 2.2, 0.0, 1.0) * sides;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = in.world_position.xy - look.middle;
    let pixel = max(fwidth(p.x), 0.001);
    let time = globals.time;
    let half = look.half_size;

    // The front of the liquid leans and wobbles.
    let slosh = 2.5 * sin(p.y * 0.35 + time * 5.0) + 1.5 * sin(p.y * 0.6 - time * 7.3);
    let inner = half - GAP - BORDER;
    let end = -inner.x + 2.0 * inner.x * look.level;
    // Nothing wobbles when it is empty or full.
    let front = end + slosh * smoothstep(0.0, 0.02, look.level) * smoothstep(1.0, 0.98, look.level);

    let glass = tube(p, half);
    var color = vec4<f32>(0.0);
    color = over(color, RIM, cover(glass, pixel));
    let inside = cover(glass + BORDER, pixel);
    color = over(color, GLASS, inside);

    let liquid = max(tube(p, inner), p.x - front);
    // Lighter at the top, with slow swirls and small bubbles that drift along.
    let swirl = noise(vec2<f32>(p.x / 38.0 - time * 0.8, p.y / 9.0 + time * 0.3));
    let bubbles = smoothstep(0.80, 0.92, noise(vec2<f32>(p.x / 6.0 - time * 3.0, p.y / 5.0 + 90.0)));
    let light = clamp(0.35 + 0.35 * p.y / inner.y + 0.6 * (swirl - 0.4) + 0.4 * bubbles, 0.0, 1.0);
    var orange = mix(DEEP, BRIGHT, light);
    orange = mix(orange, HOT, look.heat * (0.35 + 0.5 * swirl));
    // The front glows.
    orange = mix(orange, HOT, 0.6 * smoothstep(-14.0, 0.0, p.x - front));
    color = over(color, orange, cover(liquid, pixel) * smoothstep(0.0, 0.01, look.level));
    // Light on the glass.
    let shine = smoothstep(2.0, 0.0, abs(p.y - 0.45 * half.y)) * inside;
    color = over(color, vec3<f32>(1.0), 0.16 * shine);

    let burning = fire(p, end) * look.heat;
    if burning > 0.0 {
        let flame = mix(mix(DEEP, BRIGHT, smoothstep(0.1, 0.5, burning)), HOT, smoothstep(0.55, 1.0, burning));
        color = over(color, flame, smoothstep(0.0, 0.45, burning) * 0.92);
    }
    return to_output(color);
}
