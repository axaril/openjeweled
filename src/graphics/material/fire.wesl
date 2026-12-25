// The fire of the flame gems and of the ignition meter, which import it as `openjeweled::graphics::material::fire`.
//
// Space: 1 unit is half a cell.

import openjeweled::graphics::material::common::{hash, noise};

/// How many embers there are in a unit, about, and the part of them that is lit.
const EMBERS: f32 = 4.2;
const LIT: f32 = 0.42;

/// Noise that rises, the finer parts faster. 0 to 1, mostly near the middle.
fn turbulence(p: vec2<f32>, time: f32) -> f32 {
    // Bent sideways, so that the tongues curl.
    let q = p + vec2<f32>(0.045 * sin(7.0 * p.y - 6.0 * time + 3.0 * p.x), 0.0);
    return 0.56 * noise(q * vec2<f32>(5.0, 3.4) - vec2<f32>(0.0, 5.0 * time))
        + 0.44 * noise(q * vec2<f32>(11.5, 7.5) - vec2<f32>(3.0, 11.5 * time));
}

/// The colour of the flames, from the tips to the edge of the gem.
fn fire(heat: f32) -> vec3<f32> {
    var color = mix(vec3<f32>(0.75, 0.07, 0.0), vec3<f32>(1.0, 0.27, 0.01), smoothstep(0.0, 0.25, heat));
    color = mix(color, vec3<f32>(1.0, 0.62, 0.07), smoothstep(0.25, 0.65, heat));
    return mix(color, vec3<f32>(1.0, 0.88, 0.36), smoothstep(0.65, 1.2, heat));
}

/// Small soft embers that rise, sway and go out.
fn embers(p: vec2<f32>, time: f32, seed: f32) -> f32 {
    var q = p * EMBERS;
    q.x += 0.35 * sin(1.7 * time + 1.3 * q.y);
    q.y -= 1.9 * time;
    let cell = vec2<i32>(floor(q));
    let one = cell + vec2<i32>(i32(seed) * 13, 0);
    let chance = hash(one);
    if chance > LIT {
        return 0.0;
    }
    // Far enough from the sides of its cell not to be cut off.
    let size = 0.14 + 0.14 * hash(one + vec2<i32>(0, 517));
    let at = mix(vec2<f32>(size), vec2<f32>(1.0 - size),
        vec2<f32>(hash(one + vec2<i32>(211, 0)), hash(one + vec2<i32>(307, 91))));
    let d = length(q - vec2<f32>(cell) - at) / size;
    let twinkle = 0.5 + 0.5 * sin(5.0 * time + 40.0 * chance);
    return pow(max(1.0 - d, 0.0), 1.3) * twinkle;
}
