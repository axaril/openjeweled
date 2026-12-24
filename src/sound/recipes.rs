//! The recipe of each sound. They imitate those the game had before: their pitches, overtones,
//! timing and noise were measured, and are set here by hand. `synth` has the instruments.
//!
//! `t.name(at, life or decay, pitch, ..., loudness, shape)`: times are in seconds and pitches in
//! hertz, and a pair of pitches is where a slide begins and ends.

use super::{
    MATCHES, Sound,
    synth::{AH, OH, Track, fade, fall, hold, linger, snap, sustain, swell},
};
use crate::effects::COMPLIMENTS;

/// The notes of the scale that all the music uses, in semitones. Any of them sound well
/// together, so it does not matter which sounds overlap.
const SCALE: [i32; 5] = [0, 2, 4, 7, 9];

/// The frequency of a note of [`SCALE`], counted from a low D. It goes on into higher octaves.
fn note(step: usize) -> f32 {
    let semitones = 12 * (step / SCALE.len()) as i32 + SCALE[step % SCALE.len()];
    146.83 * 2.0_f32.powf(semitones as f32 / 12.0)
}

/// One channel, or two for a sound in stereo. `loudness` is that of the loudest moment; see
/// [`Track::finish`].
pub fn channels(sound: Sound, loudness: f32) -> Vec<Vec<f32>> {
    match sound {
        Sound::Jolt => arc(true, loudness),
        Sound::Arc => arc(false, loudness),
        Sound::MakeFlame => make_flame(loudness),
        _ => vec![samples(sound, loudness)],
    }
}

/// An electric arc that jumps to a gem: a hiss that throbs, two whistles that dive through it, and a
/// flurry of thumps. A heavy one has far more of the latter. Both sides have the same tones, but
/// only some of their noise in common, so that it is as wide as a spark that is close.
fn arc(is_heavy: bool, loudness: f32) -> Vec<Vec<f32>> {
    const TIMES: [f32; 10] = [0.0, 0.007, 0.02, 0.06, 0.1, 0.16, 0.25, 0.35, 0.44, 0.48];
    // How loud the noise is around each pitch at these times, in decibels, after its sharpness and how
    // much louder it is in a light one.
    const HISS: [(f32, f32, f32, [f32; 10]); 10] = [
        (
            65.0,
            1.2,
            -8.0,
            [
                -25.0, -18.0, -18.0, -28.0, -18.0, -20.0, -37.0, -20.0, -41.0, -37.0,
            ],
        ),
        (
            150.0,
            1.4,
            -5.0,
            [
                -22.0, -28.0, -19.0, -29.0, -31.0, -42.0, -27.0, -28.0, -47.0, -59.0,
            ],
        ),
        (
            320.0,
            1.5,
            -2.0,
            [
                -38.0, -28.0, -24.0, -28.0, -32.0, -24.0, -40.0, -58.0, -66.0, -54.0,
            ],
        ),
        (
            640.0,
            1.5,
            0.0,
            [
                -49.0, -33.0, -30.0, -40.0, -31.0, -38.0, -39.0, -69.0, -57.0, -90.0,
            ],
        ),
        (
            1270.0,
            1.5,
            0.0,
            [
                -66.0, -52.0, -41.0, -43.0, -54.0, -48.0, -56.0, -55.0, -58.0, -90.0,
            ],
        ),
        (
            2500.0,
            1.5,
            0.0,
            [
                -52.0, -41.0, -34.0, -31.0, -36.0, -45.0, -41.0, -46.0, -45.0, -79.0,
            ],
        ),
        (
            4600.0,
            1.8,
            0.0,
            [
                -41.0, -29.0, -21.0, -30.0, -25.0, -33.0, -36.0, -37.0, -35.0, -61.0,
            ],
        ),
        (
            7350.0,
            2.2,
            0.0,
            [
                -32.0, -24.0, -19.0, -24.0, -27.0, -31.0, -32.0, -37.0, -33.0, -49.0,
            ],
        ),
        (
            10800.0,
            2.4,
            0.0,
            [
                -33.0, -27.0, -21.0, -23.0, -30.0, -30.0, -30.0, -31.0, -31.0, -45.0,
            ],
        ),
        (
            16200.0,
            2.2,
            0.0,
            [
                -41.0, -33.0, -28.0, -32.0, -31.0, -30.0, -31.0, -31.0, -31.0, -46.0,
            ],
        ),
    ];
    // When, how long, how high, and how loud in a heavy and in a light one.
    const THUMPS: [(f32, f32, f32, f32, f32); 18] = [
        (0.0, 0.2, 62.0, 0.1, 0.021),
        (0.0, 0.1, 143.0, 0.247, 0.162),
        (0.0, 0.13, 121.0, 0.073, 0.045),
        (0.0, 0.13, 163.0, 0.042, 0.03),
        (0.0, 0.08, 225.0, 0.07, 0.058),
        (0.002, 0.06, 276.0, 0.068, 0.061),
        (0.005, 0.1, 201.0, 0.09, 0.07),
        (0.005, 0.1, 342.0, 0.047, 0.045),
        (0.001, 0.02, 448.0, 0.045, 0.045),
        (0.006, 0.035, 564.0, 0.035, 0.035),
        (0.054, 0.06, 82.0, 0.174, 0.06),
        (0.068, 0.06, 144.0, 0.055, 0.034),
        (0.073, 0.06, 61.0, 0.373, 0.12),
        (0.115, 0.06, 424.0, 0.056, 0.055),
        (0.117, 0.1, 74.0, 0.072, 0.03),
        (0.134, 0.06, 345.0, 0.037, 0.035),
        (0.245, 0.16, 59.0, 0.065, 0.02),
        (0.276, 0.1, 77.0, 0.041, 0.015),
    ];
    // In seconds and hertz.
    const DIVES: [&[(f32, f32)]; 3] = [
        &[(0.0, 3050.0), (0.03, 2350.0), (0.062, 1500.0)],
        &[
            (0.055, 5600.0),
            (0.1, 4715.0),
            (0.12, 3908.0),
            (0.14, 2933.0),
            (0.16, 2061.0),
            (0.19, 1430.0),
        ],
        &[
            (0.06, 5100.0),
            (0.1, 3999.0),
            (0.12, 3466.0),
            (0.14, 2417.0),
            (0.16, 1658.0),
            (0.18, 1300.0),
        ],
    ];
    let bands = HISS.map(|(pitch, sharpness, light, levels)| {
        let more = if is_heavy { 0.0 } else { light };
        (pitch, sharpness, levels.map(|level| level + more))
    });
    wide(0.22, |t| hiss(t, TIMES, &bands))
        .map(|mut t| {
            t.throb(142.0, (0.35, 0.9));
            for curve in DIVES {
                t.dive(curve, 0.028, |x| swell(x).powf(0.35));
            }
            for (at, life, pitch, heavy, light) in THUMPS {
                let level = if is_heavy { heavy } else { light };
                // Not quite the same on either side.
                let level = level * (0.7 + 0.6 * t.random());
                t.glide(at, life, (pitch, pitch), level, swell);
            }
            t.finish(loudness)
        })
        .into()
}

/// Noise around a pitch: the pitch, its sharpness, and how loud it is at a number of times, in decibels.
type Band<const N: usize> = (f32, f32, [f32; N]);

/// When a tone starts, how long it lasts, its pitch and how loud it is.
type Tone = (f32, f32, f32, f32);

/// Noise that changes its colour over time. All bands share the same `times`.
fn hiss<const N: usize>(t: &mut Track, times: [f32; N], bands: &[Band<N>]) {
    for &(pitch, sharpness, levels) in bands {
        let curve: Vec<_> = times.into_iter().zip(levels).collect();
        t.sizzle(pitch, sharpness, &curve);
    }
}

/// Two sides whose noise differs, but which are heard in each other by `common`. That makes them wide
/// without a hole in the middle.
fn wide(common: f32, lay: impl Fn(&mut Track)) -> [Track; 2] {
    let [mut left, mut right] = [1, 2].map(|seed| {
        let mut t = Track::seeded(seed);
        lay(&mut t);
        t
    });
    let dry = left.clone();
    left.bleed(&right, common);
    right.bleed(&dry, common);
    [left, right]
}

/// The making of a flame gem: fire that flares up at once and roars in uneven gusts, while the hot
/// metal under it sings, one note after another. In stereo.
fn make_flame(loudness: f32) -> Vec<Vec<f32>> {
    const TIMES: [f32; 15] = [
        0.0, 0.01, 0.03, 0.06, 0.1, 0.17, 0.25, 0.4, 0.5, 0.7, 0.9, 1.2, 1.6, 2.1, 2.7,
    ];
    const FIRE: [Band<15>; 10] = [
        (
            65.0,
            1.2,
            [
                -31.0, -32.0, -20.0, -20.0, -21.0, -21.0, -22.0, -20.0, -21.0, -24.0, -30.0, -42.0,
                -54.0, -64.0, -75.0,
            ],
        ),
        (
            150.0,
            1.4,
            [
                -21.0, -20.0, -26.0, -21.0, -19.0, -16.0, -18.0, -18.0, -22.0, -23.0, -34.0, -44.0,
                -47.0, -56.0, -75.0,
            ],
        ),
        (
            320.0,
            1.5,
            [
                -20.0, -10.0, -11.0, -8.0, -12.0, -12.0, -12.0, -16.0, -16.0, -18.0, -24.0, -30.0,
                -37.0, -46.0, -70.0,
            ],
        ),
        (
            640.0,
            1.5,
            [
                -24.0, -17.0, -17.0, -13.0, -15.0, -19.0, -11.0, -12.0, -16.0, -23.0, -25.0, -33.0,
                -41.0, -51.0, -70.0,
            ],
        ),
        (
            1270.0,
            1.5,
            [
                -25.0, -12.0, -11.0, -17.0, -24.0, -18.0, -21.0, -25.0, -25.0, -29.0, -33.0, -36.0,
                -39.0, -48.0, -70.0,
            ],
        ),
        (
            2500.0,
            1.5,
            [
                -28.0, -7.0, -19.0, -12.0, -13.0, -13.0, -13.0, -16.0, -16.0, -17.0, -22.0, -25.0,
                -33.0, -43.0, -70.0,
            ],
        ),
        (
            4600.0,
            1.8,
            [
                -18.0, -8.0, -7.0, -9.0, -6.0, -6.0, -6.0, -7.0, -8.0, -8.0, -17.0, -24.0, -29.0,
                -39.0, -70.0,
            ],
        ),
        (
            7350.0,
            2.2,
            [
                -32.0, -11.0, -5.0, -9.0, -7.0, -6.0, -7.0, -8.0, -7.0, -9.0, -18.0, -22.0, -32.0,
                -43.0, -70.0,
            ],
        ),
        (
            10800.0,
            2.4,
            [
                -34.0, -14.0, -7.0, -8.0, -12.0, -10.0, -12.0, -11.0, -11.0, -10.0, -19.0, -25.0,
                -36.0, -48.0, -75.0,
            ],
        ),
        (
            16200.0,
            2.2,
            [
                -40.0, -21.0, -17.0, -18.0, -20.0, -18.0, -18.0, -19.0, -21.0, -26.0, -28.0, -31.0,
                -42.0, -58.0, -80.0,
            ],
        ),
    ];
    // The gusts.
    const THUMPS: [Tone; 20] = [
        (0.000, 0.20, 86.0, 0.40),
        (0.000, 0.20, 205.0, 0.14),
        (0.010, 0.08, 32.0, 0.30),
        (0.020, 0.08, 180.0, 0.23),
        (0.025, 0.20, 58.0, 0.25),
        (0.032, 0.13, 96.0, 0.19),
        (0.050, 0.08, 130.0, 0.34),
        (0.097, 0.13, 28.0, 0.21),
        (0.130, 0.05, 175.0, 0.39),
        (0.140, 0.08, 110.0, 0.45),
        (0.160, 0.32, 92.0, 0.21),
        (0.160, 0.32, 120.0, 0.16),
        (0.186, 0.05, 62.0, 0.91),
        (0.220, 0.08, 40.0, 0.77),
        (0.220, 0.08, 76.0, 0.34),
        (0.316, 0.05, 48.0, 0.47),
        (0.320, 0.32, 48.0, 0.15),
        (0.322, 0.20, 28.0, 0.40),
        (0.415, 0.05, 74.0, 0.33),
        (0.495, 0.20, 56.0, 0.15),
    ];
    const RINGS: [Tone; 34] = [
        (0.01, 0.12, 9298.0, 0.447),
        (0.06, 0.10, 6869.0, 0.316),
        (0.05, 0.18, 7555.0, 0.200),
        (0.19, 0.10, 2640.0, 0.141),
        (0.21, 0.10, 1165.0, 0.063),
        (0.25, 0.44, 3668.0, 0.224),
        (0.34, 0.14, 5467.0, 0.355),
        (0.35, 0.12, 2494.0, 0.112),
        (0.42, 0.15, 526.0, 0.282),
        (0.43, 0.12, 2640.0, 0.178),
        (0.44, 0.25, 2894.0, 0.089),
        (0.45, 0.20, 1565.0, 0.045),
        (0.52, 0.12, 3229.0, 0.112),
        (0.52, 0.12, 2309.0, 0.112),
        (0.52, 0.16, 1043.0, 0.063),
        (0.53, 0.12, 977.0, 0.056),
        (0.64, 0.20, 328.0, 0.251),
        (0.65, 0.16, 2641.0, 0.224),
        (0.76, 0.14, 2309.0, 0.141),
        (0.78, 0.16, 1045.0, 0.063),
        (0.79, 0.14, 396.0, 0.126),
        (0.80, 0.14, 4187.0, 0.126),
        (0.84, 0.26, 330.0, 0.112),
        (0.86, 0.14, 658.0, 0.089),
        (0.90, 0.10, 3665.0, 0.071),
        (0.91, 0.14, 2641.0, 0.100),
        (0.92, 0.40, 525.0, 0.056),
        (1.00, 0.18, 1045.0, 0.071),
        (1.02, 0.14, 2309.0, 0.063),
        (1.02, 0.15, 4186.0, 0.063),
        (1.10, 0.70, 329.0, 0.025),
        (1.16, 0.15, 2641.0, 0.100),
        (1.27, 0.14, 2309.0, 0.071),
        (1.30, 0.13, 4187.0, 0.063),
    ];
    wide(0.3, |t| hiss(t, TIMES, &FIRE))
        .map(|mut t| {
            for (at, life, pitch, level) in THUMPS.into_iter().chain(RINGS) {
                // Not quite the same on either side.
                let level = level * (0.7 + 0.6 * t.random());
                t.glide(at, life, (pitch, pitch), level, swell);
            }
            t.finish(loudness)
        })
        .into()
}

/// A flame gem going off: a boom that takes a moment to open up, tumbles on in the deep, and loses
/// its brightness long before its rumble.
fn blast(t: &mut Track) {
    const TIMES: [f32; 15] = [
        0.0, 0.01, 0.03, 0.06, 0.1, 0.15, 0.2, 0.3, 0.4, 0.5, 0.7, 0.9, 1.2, 1.5, 1.9,
    ];
    const ROAR: [Band<15>; 10] = [
        (
            65.0,
            1.2,
            [
                -22.0, -19.0, -18.0, -19.0, -16.0, -15.0, -19.0, -20.0, -18.0, -19.0, -14.0, -17.0,
                -21.0, -30.0, -60.0,
            ],
        ),
        (
            150.0,
            1.4,
            [
                -34.0, -28.0, -22.0, -15.0, -17.0, -15.0, -17.0, -15.0, -15.0, -23.0, -22.0, -28.0,
                -36.0, -46.0, -75.0,
            ],
        ),
        (
            320.0,
            1.5,
            [
                -24.0, -22.0, -11.0, -14.0, -9.0, -9.0, -11.0, -14.0, -18.0, -22.0, -32.0, -41.0,
                -51.0, -62.0, -75.0,
            ],
        ),
        (
            640.0,
            1.5,
            [
                -34.0, -19.0, -17.0, -11.0, -9.0, -13.0, -14.0, -18.0, -22.0, -27.0, -29.0, -37.0,
                -44.0, -53.0, -75.0,
            ],
        ),
        (
            1270.0,
            1.5,
            [
                -36.0, -24.0, -19.0, -16.0, -14.0, -14.0, -14.0, -17.0, -21.0, -26.0, -32.0, -37.0,
                -44.0, -54.0, -75.0,
            ],
        ),
        (
            2500.0,
            1.5,
            [
                -28.0, -18.0, -15.0, -13.0, -10.0, -10.0, -11.0, -12.0, -15.0, -17.0, -27.0, -37.0,
                -45.0, -52.0, -75.0,
            ],
        ),
        (
            4600.0,
            1.8,
            [
                -29.0, -17.0, -15.0, -13.0, -13.0, -12.0, -12.0, -15.0, -18.0, -20.0, -27.0, -33.0,
                -43.0, -50.0, -75.0,
            ],
        ),
        (
            7350.0,
            2.2,
            [
                -29.0, -20.0, -15.0, -15.0, -15.0, -12.0, -14.0, -17.0, -19.0, -23.0, -29.0, -33.0,
                -40.0, -47.0, -72.0,
            ],
        ),
        (
            10800.0,
            2.4,
            [
                -36.0, -20.0, -17.0, -18.0, -19.0, -17.0, -18.0, -19.0, -22.0, -25.0, -30.0, -33.0,
                -38.0, -43.0, -70.0,
            ],
        ),
        (
            16200.0,
            2.2,
            [
                -36.0, -21.0, -17.0, -18.0, -19.0, -18.0, -19.0, -22.0, -22.0, -25.0, -31.0, -35.0,
                -39.0, -44.0, -70.0,
            ],
        ),
    ];
    // The boom, and how it tumbles.
    const THUMPS: [Tone; 20] = [
        (0.000, 0.08, 125.0, 0.35),
        (0.000, 0.13, 56.0, 0.26),
        (0.000, 0.32, 32.0, 0.71),
        (0.006, 0.05, 84.0, 0.71),
        (0.040, 0.32, 62.0, 0.28),
        (0.060, 0.08, 82.0, 0.81),
        (0.065, 0.13, 165.0, 0.28),
        (0.068, 0.05, 125.0, 0.51),
        (0.124, 0.20, 48.0, 0.30),
        (0.124, 0.20, 78.0, 0.38),
        (0.125, 0.50, 32.0, 0.36),
        (0.173, 0.05, 105.0, 0.57),
        (0.210, 0.05, 150.0, 0.46),
        (0.291, 0.05, 96.0, 0.42),
        (0.320, 0.08, 76.0, 0.88),
        (0.359, 0.05, 105.0, 0.49),
        (0.371, 0.20, 66.0, 0.33),
        (0.430, 0.08, 82.0, 0.48),
        (0.470, 0.08, 42.0, 0.58),
        (0.518, 0.13, 58.0, 0.32),
    ];
    // Debris that rings as it flies off.
    const RINGS: [Tone; 7] = [
        (0.13, 0.13, 2885.0, 0.200),
        (0.13, 0.14, 1984.0, 0.112),
        (0.12, 0.36, 1785.0, 0.126),
        (0.29, 0.14, 3168.0, 0.158),
        (0.38, 0.30, 2647.0, 0.126),
        (0.47, 0.14, 1786.0, 0.056),
        (0.60, 0.10, 8137.0, 0.020),
    ];
    hiss(t, TIMES, &ROAR);
    for (at, life, pitch, level) in THUMPS.into_iter().chain(RINGS) {
        t.glide(at, life, (pitch, pitch), level, swell);
    }
}

fn samples(sound: Sound, loudness: f32) -> Vec<f32> {
    let mut t = Track::default();
    match sound {
        Sound::Select => {
            for (pitch, level) in [(2330.0, 0.25), (3270.0, 0.35), (3730.0, 0.2), (4205.0, 0.7)] {
                t.pure(0.0, pitch, 0.007, level);
            }
            t.rush(0.0, 0.03, (2900.0, 2600.0), 1.2, 0.5, snap);
            t.glide(0.0, 0.035, (60.0, 38.0), 0.7, fall);
            t.glide(0.0, 0.035, (205.0, 205.0), 0.3, fall);
            t.glide(0.0, 0.035, (392.0, 392.0), 0.15, fall);
        }
        Sound::Swap => {
            // A breath of air over a soft thud.
            t.glide(0.0, 0.18, (124.0, 144.0), 0.65, hold);
            t.glide(0.0, 0.18, (296.0, 296.0), 0.32, hold);
            for (pitch, level) in [
                (1954.0, 0.12),
                (3165.0, 0.4),
                (5630.0, 0.25),
                (6800.0, 0.22),
                (9635.0, 0.2),
            ] {
                t.pure(0.0, pitch, 0.04, level);
            }
            for (pitch, level) in [(1400.0, 0.1), (3000.0, 0.4), (5800.0, 0.6), (11000.0, 1.0)] {
                t.rush(0.0, 0.2, (pitch, pitch * 0.9), 0.8, level, fall);
            }
        }
        Sound::Reject => {
            // A dull chord that drops to a lower note.
            for (pitch, level) in [(150.0, 0.35), (224.0, 0.65)] {
                t.glide(0.04, 0.2, (pitch, pitch * 0.98), level, swell);
            }
            for (pitch, level) in [(362.0, 0.3), (447.0, 0.3)] {
                t.glide(0.03, 0.13, (pitch, pitch), level, swell);
            }
            t.glide(0.14, 0.2, (142.0, 138.0), 1.1, swell);
            t.echo(0.2, 0.06);
        }
        Sound::Match(0) => {
            // Pings in quick succession, as of a wind chime, that lead up to the brightest one.
            for (at, pitch, level) in [
                (0.0, 5841.0, 0.65),
                (0.0, 7790.0, 0.45),
                (0.0, 9481.0, 0.5),
                (0.012, 8439.0, 0.55),
                (0.02, 8547.0, 0.75),
                (0.035, 9918.0, 0.35),
                (0.04, 6868.0, 0.5),
                (0.042, 8944.0, 0.5),
                (0.045, 8453.0, 0.4),
                (0.05, 9162.0, 0.3),
                (0.062, 8113.0, 0.75),
                (0.065, 7872.0, 0.35),
                (0.082, 7556.0, 0.4),
                (0.085, 8470.0, 0.35),
                (0.092, 9313.0, 1.5),
                (0.095, 9912.0, 0.7),
                (0.1, 10405.0, 0.35),
                (0.12, 7556.0, 0.45),
                (0.138, 7880.0, 0.7),
            ] {
                t.pure(at, pitch, 0.032, level);
            }
            // What rings on.
            for (at, pitch, decay, level) in [
                (0.095, 1554.0, 0.13, 0.38),
                (0.13, 7735.0, 0.09, 0.14),
                (0.13, 10025.0, 0.1, 0.12),
                (0.15, 6409.0, 0.09, 0.1),
                (0.2, 1161.0, 0.12, 0.08),
            ] {
                t.pure(at, pitch, decay, level);
            }
            t.rush(0.0, 0.5, (5000.0, 4000.0), 0.6, 0.1, fade);
            t.rush(0.08, 0.7, (2600.0, 1400.0), 0.5, 0.17, fall);
            t.rush(0.05, 0.75, (420.0, 260.0), 0.6, 0.15, fade);
        }
        Sound::Match(depth) => {
            // A chime that swells up among sparkles, over a very deep rumble. It is a semitone
            // higher for each match in a chain.
            let step = depth.min(MATCHES - 1) - 1;
            let pitch = 5322.0 * 2.0_f32.powf(step as f32 / 12.0);
            for (ratio, life, level) in [
                (0.9975, 0.52, 0.3),
                (1.0015, 0.52, 0.6),
                (1.991, 0.66, 0.4),
                (2.006, 0.66, 0.22),
                (1.67, 0.5, 0.16),
            ] {
                let tone = pitch * ratio;
                t.glide(0.0, life, (tone, tone), level, linger);
            }
            // The other notes that it is made of, each struck a few times.
            for ratio in [
                0.994, 1.066, 1.34, 1.495, 1.655, 1.67, 1.688, 1.78, 1.985, 2.01, 2.22, 2.39,
            ] {
                for _ in 0..4 {
                    let at = 0.22 * t.random();
                    let decay = 0.02 + 0.05 * t.random();
                    let level = 0.12 + 0.3 * t.random();
                    t.pure(at, pitch * ratio, decay, level);
                }
            }
            t.pair(0.06, pitch * 0.398, 0.006, 0.16, 0.1);
            t.rush(0.07, 0.7, (1900.0, 2400.0), 1.5, 0.17, fall);
            t.rush(0.0, 0.6, (4100.0, 3900.0), 1.5, 0.08, fade);
            t.rush(0.0, 0.8, (8000.0, 11000.0), 1.2, 0.08, fade);
            t.rush(0.0, 0.8, (36.0, 32.0), 5.0, 0.55, sustain);
            t.glide(0.03, 0.2, (45.0, 32.0), 0.3, swell);
            t.glide(0.4, 0.3, (44.0, 32.0), 0.3, swell);
            t.rush(0.0, 0.7, (95.0, 85.0), 3.0, 0.09, fade);
            t.rush(0.0, 0.6, (170.0, 150.0), 3.0, 0.05, fade);
            t.swell_in(0.028);
        }
        Sound::Five => {
            // A burst of chords and air, which leaves a deep boom behind.
            for (at, pitch, level) in [
                (0.0, 240.0, 0.12),
                (0.0, 279.0, 0.2),
                (0.0, 659.0, 0.2),
                (0.08, 329.5, 0.32),
                (0.08, 417.0, 0.26),
                (0.08, 441.0, 0.34),
                (0.18, 555.0, 0.2),
                (0.18, 663.0, 0.2),
                (0.18, 993.0, 0.14),
                (0.08, 1244.0, 0.16),
                (0.28, 1323.0, 0.15),
            ] {
                t.glide(at, 1.5, (pitch, pitch), level, linger);
            }
            t.rush(0.02, 0.6, (7000.0, 9500.0), 0.6, 0.5, sustain);
            t.rush(0.0, 0.42, (11500.0, 11500.0), 2.0, 0.35, sustain);
            t.rush(0.0, 0.6, (1200.0, 1600.0), 0.6, 0.2, sustain);
            t.rush(0.0, 2.3, (900.0, 500.0), 0.6, 0.1, linger);
            t.glide(0.0, 2.3, (73.0, 68.0), 0.75, linger);
            t.glide(0.0, 2.3, (38.0, 33.0), 0.4, linger);
            t.rush(0.0, 2.2, (110.0, 95.0), 1.0, 0.25, linger);
        }
        Sound::MakeLightning => {
            // A rumble that swells, and breaks off into sizzling.
            t.rush(0.0, 0.82, (80.0, 52.0), 0.9, 0.85, swell);
            t.glide(0.0, 0.8, (112.0, 70.0), 0.55, swell);
            t.rush(0.0, 0.8, (300.0, 220.0), 0.6, 0.35, swell);
            t.rush(0.0, 0.8, (900.0, 500.0), 0.6, 0.15, swell);
            t.rush(0.05, 1.15, (6500.0, 9000.0), 0.6, 0.26, sustain);
            t.crackle(0.4, 0.75, 46, (4500.0, 9500.0), 0.35);
            t.glide(0.5, 0.75, (98.0, 98.0), 0.12, fade);
        }
        Sound::Blast => blast(&mut t),
        Sound::Zap => {
            // Sizzling high above a hum. The hum is the last to go.
            t.rush(0.0, 2.55, (7800.0, 7000.0), 0.8, 0.8, sustain);
            t.crackle(0.0, 2.0, 170, (5500.0, 10500.0), 1.1);
            t.rush(0.0, 3.0, (4400.0, 4700.0), 2.0, 0.14, sustain);
            t.buzz(0.0, 2.9, (107.0, 107.0), 0.16, sustain);
            t.glide(0.0, 2.9, (429.0, 430.0), 0.2, sustain);
            t.glide(0.0, 2.9, (107.0, 107.0), 0.14, sustain);
            t.glide(0.0, 2.9, (132.0, 132.0), 0.1, sustain);
            t.glide(0.0, 2.9, (4530.0, 4555.0), 0.06, sustain);
            t.rush(0.0, 2.6, (850.0, 800.0), 1.0, 0.1, sustain);
            t.rush(0.0, 2.6, (50.0, 45.0), 1.0, 0.06, sustain);
        }
        Sound::Shatter => {
            // A heavy thump and a long spray of splinters.
            t.rush(0.0, 1.9, (78.0, 48.0), 0.7, 0.95, linger);
            t.glide(0.0, 0.4, (95.0, 60.0), 0.5, fade);
            for (pitch, level) in [
                (260.0, 0.2),
                (700.0, 0.1),
                (3000.0, 0.17),
                (6000.0, 0.26),
                (11000.0, 0.22),
            ] {
                t.rush(0.0, 1.85, (pitch, pitch * 0.9), 0.8, level, linger);
            }
            t.crackle(0.0, 1.0, 70, (3000.0, 9500.0), 0.6);
            for _ in 0..22 {
                let at = 0.8 * t.random() * t.random();
                let pitch = 2600.0 + 5400.0 * t.random();
                let life = 0.02 + 0.06 * t.random();
                t.ring(at, pitch, life, 0.16);
            }
        }
        Sound::Land => {
            // Glass on glass is not one click but a tiny clatter: a sharp tick, a rattle as the
            // gem bounces, and the knock of its body.
            t.tick(0.0, 4100.0, 0.00022, 8.8);
            t.rush(0.001, 0.01, (3500.0, 3500.0), 0.5, 0.3, fade);
            for (at, pitch, decay, level) in [
                (0.009, 3000.0, 0.0005, 4.0),
                (0.0125, 4300.0, 0.0007, 5.0),
                (0.0165, 9800.0, 0.001, 2.6),
                (0.017, 2500.0, 0.0012, 2.6),
                (0.0225, 3600.0, 0.0006, 2.2),
                (0.0265, 2400.0, 0.0007, 2.4),
                (0.027, 9600.0, 0.0006, 1.4),
            ] {
                t.tick(at, pitch, decay, level);
            }
            t.rush(0.009, 0.02, (3600.0, 3000.0), 0.7, 0.6, fade);
            t.rush(0.009, 0.02, (9500.0, 9000.0), 0.8, 0.6, fade);
            for (pitch, level) in [(790.0, 0.6), (1260.0, 0.85), (1735.0, 0.75), (1895.0, 0.3)] {
                t.pure(0.025, pitch, 0.011, level);
            }
            t.rush(0.028, 0.08, (1700.0, 2500.0), 0.9, 0.36, fade);
            t.rush(0.028, 0.08, (5500.0, 4000.0), 0.5, 0.13, fall);
        }
        Sound::Button => {
            for pitch in [1510.0, 1598.0, 1741.0] {
                t.pure(0.0, pitch, 0.014, 0.3);
            }
            for (pitch, level) in [(1600.0, 1.4), (3000.0, 0.6), (5800.0, 1.0), (11000.0, 0.9)] {
                t.rush(0.0, 0.07, (pitch, pitch * 0.95), 1.2, level, snap);
            }
            // The case it is in.
            for (pitch, level) in [
                (700.0, 0.06),
                (1500.0, 0.16),
                (4000.0, 0.16),
                (10000.0, 0.1),
            ] {
                t.rush(0.0, 0.34, (pitch, pitch * 0.95), 0.7, level, fall);
            }
            t.ring(0.025, 318.0, 0.07, 0.09);
        }
        Sound::Praise(place) => {
            // Voices that rise to a chord. The better the move, the longer and the higher.
            let rank = COMPLIMENTS.len() - 1 - place.min(COMPLIMENTS.len() - 1);
            let life = if rank < 2 { 1.0 } else { 1.65 };
            for step in [0, 2, 3] {
                t.choir(0.0, note(2 + rank + step), 0.35, 0.9, AH);
            }
            for step in [0, 2, 3, 5] {
                t.choir(0.22, note(4 + rank + step), life, 0.6, AH);
            }
            t.glide(0.22, 0.4, (80.0, 45.0), 0.4, fade);
            for i in 0..=2 * rank {
                t.ring(0.26 + 0.06 * i as f32, note(15 + i), 0.3, 0.2);
            }
        }
        Sound::LevelUp => {
            // One long note in several octaves, trembling and glittering.
            t.pure(0.0, 1183.0, 0.1, 0.25);
            t.rush(0.1, 2.0, (2800.0, 2800.0), 0.8, 0.07, sustain);
            t.glide(0.03, 2.4, (292.5, 292.5), 0.4, sustain);
            t.glide(0.03, 2.4, (582.0, 582.0), 0.65, sustain);
            t.glide(0.03, 2.4, (588.5, 588.5), 0.45, sustain);
            t.glide(0.06, 2.35, (877.0, 877.0), 0.1, sustain);
            t.glide(0.06, 2.35, (1168.0, 1168.0), 0.35, sustain);
            t.glide(0.06, 2.35, (1184.0, 1184.0), 0.4, sustain);
            for (pitch, level) in [
                (4094.0, 0.2),
                (4702.0, 0.4),
                (5225.0, 0.25),
                (5281.0, 0.4),
                (5838.0, 0.2),
                (7666.0, 0.35),
                (9320.0, 0.4),
                (10500.0, 0.42),
            ] {
                t.glide(
                    0.1,
                    2.2,
                    (pitch * 0.9985, pitch * 0.9985),
                    level * 0.6,
                    sustain,
                );
                t.glide(
                    0.1,
                    2.2,
                    (pitch * 1.0015, pitch * 1.0015),
                    level * 0.6,
                    sustain,
                );
            }
        }
        Sound::Shuffle => {
            // Voices that sink, as the moves have run out, and a glimmer of the new gems.
            for (at, root, life) in [(0.0, 7, 0.45), (0.45, 6, 0.45), (0.9, 4, 1.1)] {
                for step in [0, 2, 4] {
                    t.choir(at, note(root + step - 2), life, 0.6, OH);
                }
            }
            for i in 0..8 {
                t.ring(1.2 + 0.06 * i as f32, note(12 + i), 0.2, 0.2);
            }
        }
        Sound::Jolt | Sound::Arc | Sound::MakeFlame => unreachable!("these are in stereo"),
        Sound::Hint => {
            // A low, soft hum.
            t.glide(0.0, 0.46, (170.0, 169.0), 1.0, hold);
            t.glide(0.0, 0.1, (111.0, 111.0), 0.15, fade);
        }
    }
    t.finish(loudness)
}
