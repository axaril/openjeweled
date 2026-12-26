//! The recipe of each sound. They imitate those the game had before: their pitches, overtones,
//! timing and noise were measured. Most are data in `scores`, which `play` makes heard; the others are
//! set here by hand. `synth` has the instruments.
//!
//! `t.name(at, life or decay, pitch, ..., loudness, shape)`: times are in seconds and pitches in
//! hertz, and a pair of pitches is where a slide begins and ends.

use super::{
    MATCHES, Sound,
    scores::{self, Score},
    synth::{AH, OH, Track, fade, fall, hold, swell},
};
use std::f32::consts::FRAC_PI_2;

/// The notes of the scale that all the music uses, in semitones. Any of them sound well
/// together, so it does not matter which sounds overlap.
const SCALE: [i32; 5] = [0, 2, 4, 7, 9];

/// Tones below this do not climb with a chain, in hertz.
const DEEP: f32 = 230.0;

/// The frequency of a note of [`SCALE`], counted from a low D. It goes on into higher octaves.
fn note(step: usize) -> f32 {
    let semitones = 12 * (step / SCALE.len()) as i32 + SCALE[step % SCALE.len()];
    146.83 * 2.0_f32.powf(semitones as f32 / 12.0)
}

/// One channel, or two for a sound in stereo. `loudness` is that of the loudest moment; see
/// [`Track::finish`].
pub fn channels(sound: Sound, loudness: f32) -> Vec<Vec<f32>> {
    let score = match sound {
        Sound::Jolt => return arc(true, loudness),
        Sound::Arc => return arc(false, loudness),
        Sound::Speed(step) => return speed(step, loudness),
        Sound::Ignite => return ignite(loudness),
        Sound::Blaze => return blaze(loudness),
        Sound::Flip(is_gold) => return flip(is_gold, loudness),
        Sound::MultiplierUp(step) => return multiplier_up(step, loudness),
        Sound::Warp => return warp(loudness),
        Sound::Opening => return opening(loudness),
        Sound::Land => return vec![land(loudness)],
        Sound::Praise(tier) => return vec![praise(tier, loudness)],
        Sound::Shuffle => return vec![shuffle(loudness)],
        Sound::Match(depth @ 1..) => {
            // A semitone higher for each match in a chain.
            let step = depth.min(MATCHES - 1) - 1;
            return play(&scores::CHAIN, 2.0_f32.powf(step as f32 / 12.0), loudness);
        }
        Sound::Match(0) => &scores::MATCH,
        Sound::Select => &scores::SELECT,
        Sound::Swap => &scores::SWAP,
        Sound::Reject => &scores::REJECT,
        Sound::Five => &scores::FIVE,
        Sound::MakeFlame => &scores::MAKE_FLAME,
        Sound::MakeLightning => &scores::MAKE_LIGHTNING,
        Sound::Blast => &scores::BLAST,
        Sound::Zap => &scores::ZAP,
        Sound::Shatter => &scores::SHATTER,
        Sound::LevelUp => &scores::LEVEL_UP,
        Sound::Button => &scores::BUTTON,
        Sound::Hint => &scores::HINT,
    };
    play(score, 1.0, loudness)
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
    wide(0.22, |t| {
        hiss(
            t,
            &TIMES,
            bands
                .iter()
                .map(|(pitch, sharpness, levels)| (*pitch, *sharpness, levels.as_slice())),
        );
    })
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

/// Noise that changes its colour over time. All bands share the same `times`.
fn hiss<'a>(t: &mut Track, times: &[f32], bands: impl IntoIterator<Item = (f32, f32, &'a [f32])>) {
    for (pitch, sharpness, levels) in bands {
        let curve: Vec<_> = times.iter().copied().zip(levels.iter().copied()).collect();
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

/// A sound that was measured, and how it is changed.
struct Part {
    score: &'static Score,
    /// How many times as high its tones are, but for the deepest: a rumble stays where it is.
    higher: f32,
    /// The same for its noise.
    noise_higher: f32,
    /// How many times as fast it goes.
    quicker: f32,
}

impl Part {
    fn plain(score: &'static Score) -> Self {
        Self {
            score,
            higher: 1.0,
            noise_higher: 1.0,
            quicker: 1.0,
        }
    }

    fn add_noise(&self, t: &mut Track) {
        let times: Vec<f32> = self
            .score
            .times
            .iter()
            .map(|at| at / self.quicker)
            .collect();
        let bands = self.score.bands.iter();
        hiss(
            t,
            &times,
            bands.map(|&(pitch, sharpness, levels)| (pitch * self.noise_higher, sharpness, levels)),
        );
    }

    fn add_tones(&self, t: &mut Track) {
        let common = self.score.common;
        let tune = |pitch: f32| {
            if pitch < DEEP {
                pitch
            } else {
                pitch * self.higher
            }
        };
        // In stereo, not quite the same on either side.
        let vary = |t: &mut Track| {
            if common.is_some() {
                0.7 + 0.6 * t.random()
            } else {
                1.0
            }
        };
        // Sides with nothing in common are not even in step: one is up to a wave late.
        let lag = |t: &mut Track, pitch: f32| {
            if common == Some(0.0) {
                t.random() / pitch
            } else {
                0.0
            }
        };
        for &(at, life, pitch, level) in self.score.swells {
            let level = level * vary(t);
            let at = at / self.quicker + lag(t, pitch);
            let pitch = tune(pitch);
            t.glide(at, life / self.quicker, (pitch, pitch), level, swell);
        }
        for &(at, decay, pitch, level) in self.score.struck {
            let level = level * vary(t);
            let at = at / self.quicker + lag(t, pitch);
            t.pure(at, tune(pitch), decay / self.quicker, level);
        }
    }
}

/// A sound that was measured, with its tones `higher` times as high.
fn play(score: &'static Score, higher: f32, loudness: f32) -> Vec<Vec<f32>> {
    let part = Part {
        higher,
        ..Part::plain(score)
    };
    play_parts(&[part], loudness)
}

/// Several at once. The first decides whether they are in stereo, and how wide.
fn play_parts(parts: &[Part], loudness: f32) -> Vec<Vec<f32>> {
    let add_noise = |t: &mut Track| parts.iter().for_each(|part| part.add_noise(t));
    let finish = |mut t: Track| {
        parts.iter().for_each(|part| part.add_tones(&mut t));
        t.finish(loudness)
    };
    if let Some(common) = parts.first().and_then(|part| part.score.common) {
        wide(common, add_noise).map(finish).into()
    } else {
        let mut t = Track::default();
        add_noise(&mut t);
        vec![finish(t)]
    }
}

/// A speed bonus: the same hit each time, under a run of notes that is a semitone higher and a little
/// quicker for each step.
fn speed(step: u32, loudness: f32) -> Vec<Vec<f32>> {
    let higher = 2.0_f32.powf(step as f32 / 12.0);
    let run = Part {
        score: &scores::SPEED_RUN,
        higher,
        noise_higher: higher,
        quicker: 2.0_f32.powf(step as f32 / 24.0),
    };
    play_parts(&[Part::plain(&scores::SPEED_HIT), run], loudness)
}

/// Blazing speed begins: chimes that play a quick tune over a roar of fire.
fn ignite(loudness: f32) -> Vec<Vec<f32>> {
    const C: f32 = 523.25;
    const CS: f32 = 554.37;
    const DS: f32 = 622.25;
    const F: f32 = 698.46;
    const FS: f32 = 739.99;
    const GS: f32 = 830.61;
    /// How long after one chime the next follows, and how long each is held.
    const BEAT: f32 = 0.1002;
    const HELD: f32 = 0.066;
    /// The beat, the note, and how loud its lowest tone and those above are, in decibels. The latter
    /// get duller towards the end. The last few are echoes.
    const TUNE: [(f32, f32, f32, f32); 18] = [
        (0.0, FS, -29.0, -34.0),
        (2.0, CS, -26.0, -42.0),
        (3.0, C, -28.0, -36.0),
        (4.0, F, -21.0, -34.0),
        (5.0, FS, -29.0, -29.0),
        (7.0, DS, -23.0, -28.0),
        (8.0, FS, -30.0, -25.0),
        (9.0, F, -21.0, -26.0),
        (10.0, CS, -24.0, -39.0),
        (11.0, DS, -19.0, -26.0),
        (12.0, GS, -23.0, -29.0),
        (13.0, FS, -32.0, -31.0),
        (14.0, CS, -24.0, -39.0),
        (15.0, DS, -24.0, -36.0),
        (16.0, F, -29.0, -39.0),
        (17.0, F, -34.0, -46.0),
        (18.0, DS, -43.0, -55.0),
        (19.0, DS, -47.0, -57.0),
    ];
    /// The tones above the lowest: only odd ones, which makes it sound hollow.
    const ABOVE: [(f32, f32); 8] = [
        (3.0, -10.0),
        (5.0, -2.0),
        (7.0, 0.0),
        (9.0, -3.0),
        (11.0, -2.0),
        (13.0, -4.0),
        (15.0, -7.0),
        (17.0, -12.0),
    ];
    let gain = |decibels: f32| 10.0_f32.powf(decibels / 20.0);
    let fire = Part::plain(&scores::IGNITE);
    let [left, right] = wide(0.3, |t| fire.add_noise(t));
    // The chimes are a little to the right.
    [(left, 0.72), (right, 1.28)]
        .map(|(mut t, side)| {
            for (beat, note, low, high) in TUNE {
                let at = 0.012 + beat * BEAT;
                // Each strikes a few sparks.
                for (pitch, level) in [(4500.0, -1.0), (10_000.0, 1.0)] {
                    let level = gain(high + level) * side;
                    t.rush(at, HELD, (pitch, pitch), 0.9, level, hold);
                }
                let lowest = (1.0, low - high);
                for (times, level) in std::iter::once(lowest).chain(ABOVE) {
                    let pitch = note * times;
                    let level = gain(high + level) * side;
                    // Two that are slightly out of tune sound fuller than one.
                    for tune in [0.998, 1.002] {
                        let pitch = pitch * tune;
                        t.glide(at, HELD, (pitch, pitch), level * 0.65, hold);
                    }
                    // What is left of it in the room.
                    t.pure(at + HELD * 0.8, pitch, 0.07, level * 0.16);
                }
            }
            t.finish(loudness)
        })
        .into()
}

/// The fire of blazing speed: a deep rumble under gusts of hissing. It can be played in a loop.
fn blaze(loudness: f32) -> Vec<Vec<f32>> {
    /// How long the end and the start are heard at once, in samples.
    const SEAM: usize = 22_050;
    let sides = play(&scores::BLAZE, 1.0, loudness);
    let length = sides.iter().map(Vec::len).min().unwrap_or(0) - SEAM;
    let blend = |side: Vec<f32>| {
        let mut looped = side[..length].to_vec();
        for (i, sample) in looped.iter_mut().take(SEAM).enumerate() {
            // As loud throughout, as the two have nothing in common.
            let (rise, sink) = (i as f32 / SEAM as f32 * FRAC_PI_2).sin_cos();
            *sample = *sample * rise + side[length + i] * sink;
        }
        looped
    };
    sides.into_iter().map(blend).collect()
}

/// Tiles that turn: the jingle of small pieces of metal. It is lower for lead, which is
/// duller than gold.
fn flip(is_gold: bool, loudness: f32) -> Vec<Vec<f32>> {
    let higher = if is_gold { 1.0 } else { 0.75 };
    let jingle = Part {
        higher,
        noise_higher: higher,
        ..Part::plain(&scores::FLIP)
    };
    play_parts(&[jingle], loudness)
}

/// The multiplier goes up: a chord that winds up as it echoes. It is the same each time, but two semitones higher
/// and one quicker for each step.
fn multiplier_up(step: u32, loudness: f32) -> Vec<Vec<f32>> {
    /// How fast the pitch rises in the first, in octaves a second.
    const RISE: f32 = 1.39;
    /// How much louder the rumble is in the first, in decibels.
    const DEEPER: f32 = 8.5;
    let quicker = 2.0_f32.powf(step as f32 / 12.0);
    let higher = quicker * quicker;
    let chord = Part {
        // The bend makes it quicker by as much as it makes it higher, which is too much.
        quicker: quicker / higher,
        ..Part::plain(&scores::MULTIPLIER_UP)
    };
    wide(0.0, |t| {
        chord.add_noise(t);
        if step == 0 {
            let (pitch, sharpness, levels) = chord.score.bands[0];
            let levels: Vec<f32> = levels.iter().map(|level| level + DEEPER).collect();
            hiss(t, chord.score.times, [(pitch, sharpness, &levels[..])]);
        }
    })
    .map(|mut t| {
        chord.add_tones(&mut t);
        t.bend(higher, RISE * quicker);
        t.finish(loudness)
    })
    .into()
}

/// The picture is sucked in and comes out again: a gust that rises, then sinks as it opens. The times go
/// with `CLOSE` and `OPEN` in `game/transition.rs`.
fn warp(loudness: f32) -> Vec<Vec<f32>> {
    wide(0.3, |t| {
        t.rush(0.0, 0.62, (240.0, 2600.0), 1.4, 0.9, |x| swell(x.powf(1.8)));
        t.rush(0.42, 0.95, (3000.0, 260.0), 1.2, 0.8, |x| {
            swell(x.powf(0.5))
        });
        t.rush(0.3, 0.9, (7000.0, 4200.0), 0.8, 0.16, swell);
    })
    .map(|mut t| {
        t.glide(0.0, 0.55, (70.0, 220.0), 0.35, |x| swell(x.powf(1.6)));
        t.glide(0.45, 0.8, (120.0, 42.0), 0.8, fall);
        for (i, step) in [10, 12, 14, 15].into_iter().enumerate() {
            t.ring(0.55 + 0.07 * i as f32, note(step), 0.3, 0.07);
        }
        t.finish(loudness)
    })
    .into()
}

/// The opening of the main menu: a gust that gathers, a thump as the star bursts, and voices over a
/// run of glass. The times go with `BURST` in `ui/intro.rs`.
fn opening(loudness: f32) -> Vec<Vec<f32>> {
    const BURST: f32 = 1.05;
    wide(0.3, |t| {
        t.rush(0.0, BURST + 0.06, (180.0, 3200.0), 1.3, 0.7, |x| {
            swell(x.powf(3.0))
        });
        t.rush(BURST, 0.9, (2400.0, 300.0), 0.8, 0.7, fall);
    })
    .map(|mut t| {
        t.glide(0.0, BURST, (55.0, 165.0), 0.25, |x| swell(x.powf(2.5)));
        t.glide(BURST, 0.7, (110.0, 38.0), 1.1, fall);
        // One for each gem as they gather, and more as they fly to their places.
        for i in 0..7 {
            let x = i as f32 / 7.0;
            t.ring(
                BURST * (1.0 - (1.0 - x).powi(2)) * 0.9,
                note(5 + i),
                0.18,
                0.12,
            );
        }
        for i in 0..7 {
            t.ring(BURST + 0.12 + 0.07 * i as f32, note(10 + i), 0.2, 0.17);
        }
        for step in [0, 2, 3, 5] {
            t.choir(BURST + 0.02, note(5 + step), 1.5, 0.32, AH);
        }
        t.finish(loudness)
    })
    .into()
}

/// Gems landing on each other.
fn land(loudness: f32) -> Vec<f32> {
    let mut t = Track::default();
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
    t.finish(loudness)
}

/// The choir for a compliment.
fn praise(tier: usize, loudness: f32) -> Vec<f32> {
    let mut t = Track::default();
    // Voices that rise to a chord. The better the move, the longer and the higher.
    let life = if tier < 3 { 1.0 } else { 1.65 };
    for step in [0, 2, 3] {
        t.choir(0.0, note(1 + tier + step), 0.35, 0.9, AH);
    }
    for step in [0, 2, 3, 5] {
        t.choir(0.22, note(3 + tier + step), life, 0.6, AH);
    }
    t.glide(0.22, 0.4, (80.0, 45.0), 0.4, fade);
    for i in 0..(2 * tier).saturating_sub(1) {
        t.ring(0.26 + 0.06 * i as f32, note(15 + i), 0.3, 0.2);
    }
    t.finish(loudness)
}

/// The moves have run out.
fn shuffle(loudness: f32) -> Vec<f32> {
    let mut t = Track::default();
    // Voices that sink, as the moves have run out, and a glimmer of the new gems.
    for (at, root, life) in [(0.0, 7, 0.45), (0.45, 6, 0.45), (0.9, 4, 1.1)] {
        for step in [0, 2, 4] {
            t.choir(at, note(root + step - 2), life, 0.6, OH);
        }
    }
    for i in 0..8 {
        t.ring(1.2 + 0.06 * i as f32, note(12 + i), 0.2, 0.2);
    }
    t.finish(loudness)
}
