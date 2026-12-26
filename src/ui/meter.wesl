// A bar that grows in a dark setting. The ignition meter is of cut amber: when it ignites, for blazing
// speed, it burns with the fire of a flame gem. The progress is plain teal, and turns red.
//
// Space: 1 unit is half a cell, as for the gems, with y up, from the middle of the bar.

import bevy_sprite_render::mesh2d::{vertex_output::VertexOutput, view_bindings::globals};
import openjeweled::graphics::material::common::{cover, flicker, hash, over, to_output};
import openjeweled::graphics::material::fire::{embers, fire, turbulence};

/// Half a cell in design pixels.
const UNIT: f32 = 64.0;

/// In sRGB, as are the others. The setting:
const SETTING: vec3<f32> = vec3<f32>(0.03, 0.02, 0.02);
const RIM: vec3<f32> = vec3<f32>(0.45, 0.40, 0.38);
/// The amber, from its darkest facets to its lightest.
const DARK: vec3<f32> = vec3<f32>(0.66, 0.17, 0.0);
const AMBER: vec3<f32> = vec3<f32>(1.0, 0.48, 0.04);
const LIGHT: vec3<f32> = vec3<f32>(1.0, 0.86, 0.42);
/// The progress, and what it turns to.
const TEAL: vec3<f32> = vec3<f32>(0.0, 0.66, 0.71);
const RED: vec3<f32> = vec3<f32>(1.0, 0.42, 0.32);

/// Of the setting, and the room between it and the amber.
const BORDER: f32 = 0.025;
const GAP: f32 = 0.03;
/// How long the facets are.
const FACET: f32 = 0.28;

/// How far the longest flames reach, at the bottom, at the ends and at the top.
const REACH_DOWN: f32 = 0.10;
const REACH: f32 = 0.16;
const REACH_UP: f32 = 0.50;
/// How ragged the flames are and how fast they rise, as in flame.wesl.
const SPEED: f32 = 0.65;
const RAGGED: f32 = 1.4;
/// How much the fire hides, how bright its glow is, and its embers.
const FLAMES: f32 = 0.75;
const GLOW: f32 = 0.22;
const EMBER: f32 = 0.6;
/// How far wisps reach over the amber. Little, as the bar is narrow.
const OVERLAP: f32 = 0.09;
/// How far the glow and the embers reach. More than the flames, so there is nothing to draw beyond it.
const GLOW_REACH: f32 = 0.70;

/// As `Look` in meter.rs.
struct Look {
    /// The middle in the world.
    middle: vec2<f32>,
    /// Half the size of the bar, in design pixels.
    half_size: vec2<f32>,
    /// How much of the bar is full, from 0 to 1.
    level: f32,
    /// How much it burns, from 0 to 1.
    heat: f32,
    /// 1 if it is plain teal, 0 if it is of cut amber.
    teal: f32,
    /// How far the teal has turned red, from 0 to 1.
    red: f32,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> look: Look;

/// The way from the edge of the bar to `p`, and in z how far that is, negative inside.
fn from_bar(p: vec2<f32>, half: vec2<f32>) -> vec3<f32> {
    let q = abs(p) - half;
    let away = max(q, vec2<f32>(0.0)) * sign(p);
    return vec3<f32>(away, length(away) + min(max(q.x, q.y), 0.0));
}

/// How light a facet is, from 0 to 1. Now and then one lights up, as those of a flame gem do.
fn facet(which: vec2<i32>, base: f32) -> f32 {
    let chance = hash(which);
    let flash = pow(max(sin((1.1 + 1.3 * chance) * globals.time + 40.0 * chance), 0.0), 14.0);
    return base + 0.22 * (chance - 0.5) + (0.35 + 0.25 * look.heat) * flash;
}

/// The amber at `p`, cut like a gem: a bevel along the top and the bottom, and triangles between them.
fn amber(p: vec2<f32>, high: f32, pixel: f32) -> vec3<f32> {
    let u = p.x / FACET;
    let column = i32(floor(u));
    let across = fract(u);
    let bevel = 0.45 * high;
    // The triangles point up and down in turn.
    let v = clamp(0.5 + 0.5 * p.y / bevel, 0.0, 1.0);
    let ridge = 1.0 - abs(2.0 * across - 1.0);
    let half_column = column + select(0, 1, across > 0.5);
    let up = facet(vec2<i32>(column, 1), 0.42);
    let down = facet(vec2<i32>(half_column, 2), 0.62);
    var light = mix(down, up, cover((v - ridge) * bevel, pixel));
    light = mix(light, facet(vec2<i32>(half_column, 3), 0.88), cover(bevel - p.y, pixel));
    light = mix(light, facet(vec2<i32>(half_column, 4), 0.16), cover(p.y + bevel, pixel));
    light = clamp(light, 0.0, 1.0);
    return mix(mix(DARK, AMBER, smoothstep(0.0, 0.55, light)), LIGHT, smoothstep(0.55, 1.1, light));
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = (in.world_position.xy - look.middle) / UNIT;
    let pixel = max(fwidth(p.x), 0.0001);
    let time = globals.time;
    let half = look.half_size / UNIT;

    let setting = from_bar(p, half).z;
    // The filling grows in the setting from the left.
    let room = half - BORDER - GAP;
    let grown = vec2<f32>(room.x * look.level, room.y);
    let middle = grown.x - room.x;
    let away = from_bar(p - vec2<f32>(middle, 0.0), grown);
    let distance = away.z;
    // Before anything slow.
    if setting > pixel && distance >= GLOW_REACH {
        discard;
    }
    let there = smoothstep(0.0, 0.01, look.level);

    var color = vec4<f32>(0.0);
    color = over(color, RIM, cover(setting, pixel));
    color = over(color, SETTING, cover(setting + BORDER, pixel));
    let covered = cover(distance, pixel) * there;
    if covered > 0.0 {
        // While it burns, the end that moves is the hottest.
        let end = look.heat * smoothstep(0.7, 0.0, middle + grown.x - p.x);
        var filling = mix(TEAL, RED, look.red);
        if look.teal == 0.0 {
            filling = mix(amber(p, room.y, pixel), LIGHT, 0.4 * end);
        }
        color = over(color, filling, covered);
    }

    let burning = smoothstep(0.0, 0.4, look.heat) * there;
    if burning <= 0.0 {
        return to_output(color);
    }

    // The fire, as in flame.wesl. It grows as it catches.
    let strength = mix(0.3, 1.0, look.heat);
    let up = away.y / max(distance, 0.001);
    let reach = strength * mix(REACH, select(REACH_DOWN, REACH_UP, up > 0.0), up * up);
    let left = 1.0 - select(-distance / OVERLAP, distance / reach, distance > 0.0);
    var flames = vec4<f32>(0.0);
    if left > 0.0 {
        let rough = turbulence(p + 50.0, SPEED * time);
        let over_bar = 1.0 - smoothstep(-0.05, 0.03, distance);
        let heat = 0.85 * left + (rough - 0.55) * RAGGED * mix(1.0, 1.6, over_bar) - 0.38 * over_bar;
        let body = smoothstep(0.0, 0.7, heat) * smoothstep(0.0, 0.5, left);
        flames = vec4<f32>(fire(heat), 1.0) * body * burning * FLAMES;
    }
    // It flares up when it ignites.
    let flare = 4.0 * look.heat * (1.0 - look.heat);
    let outside = max(distance, 0.0);
    let glow = (GLOW * flicker(time, 0.0) + 0.35 * flare) * exp(-outside * 5.0 / (0.4 + 0.6 * strength))
        * (1.0 - smoothstep(0.05, GLOW_REACH, outside)) * smoothstep(-OVERLAP, 0.0, distance) * burning;
    // They rise from the bar, and stay off the gems below it.
    let ember = EMBER * embers(p, time, 3.0) * burning * (1.0 - smoothstep(0.4, 0.95, outside / GLOW_REACH))
        * smoothstep(-half.y - 0.12, -half.y, p.y);

    // Premultiplied: the glow and the embers add light, and the flames cover what is behind them.
    let light = vec3<f32>(1.0, 0.28, 0.03) * glow * (1.0 - flames.a) + vec3<f32>(1.0, 0.62, 0.16) * ember;
    let cover_up = 0.85 * flames.a;
    return to_output(vec4<f32>(
        color.rgb * (1.0 - cover_up) + flames.rgb + light,
        color.a * (1.0 - cover_up) + cover_up,
    ));
}
