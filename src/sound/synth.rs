//! Makes every sound from nothing but arithmetic, once, when the game starts. No recordings
//! are used. The sounds imitate those the game had before: their pitches, overtones, timing and
//! noise were measured, and are set here by hand.
//!
//! [`samples`] has the recipe of each sound. They are built from three things: `ring`, a
//! struck piece of glass or metal; `glide`, a tone that slides; and `rush`, filtered noise.

use super::{MATCHES, Sound};
use crate::effects::COMPLIMENTS;
use std::f32::consts::TAU;

/// Samples per second.
const RATE: u32 = 44_100;

/// Samples below this at the end of a sound are left out.
const SILENCE: f32 = 0.0005;

/// The notes of the scale that all the music uses, in semitones. Any of them sound well
/// together, so it does not matter which sounds overlap.
const SCALE: [i32; 5] = [0, 2, 4, 7, 9];

/// The overtones of a ringing gem: pitch, loudness, and how much faster each dies away.
const GLASS: [(f32, f32, f32); 4] = [
    (1.0, 1.0, 1.0),
    (2.0, 0.35, 1.6),
    (3.01, 0.16, 2.4),
    (5.43, 0.09, 4.0),
];

/// The frequency of a note of [`SCALE`], counted from a low D. It goes on into higher octaves.
fn note(step: usize) -> f32 {
    let semitones = 12 * (step / SCALE.len()) as i32 + SCALE[step % SCALE.len()];
    146.83 * 2.0_f32.powf(semitones as f32 / 12.0)
}

/// `loudness` is that of the loudest moment; see [`loudest_moment`].
pub fn samples(sound: Sound, loudness: f32) -> Vec<f32> {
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
        Sound::MakeFlame => {
            // Fire that flares up with a rumble and hisses out over hot metal.
            t.rush(0.0, 2.2, (6300.0, 5200.0), 0.7, 0.72, linger);
            t.rush(0.0, 2.2, (11000.0, 9500.0), 0.8, 0.35, linger);
            t.rush(0.0, 2.0, (2800.0, 3000.0), 1.0, 0.13, linger);
            t.rush(0.0, 1.0, (95.0, 55.0), 0.7, 0.45, fade);
            t.rush(0.0, 1.0, (330.0, 700.0), 0.6, 0.3, fade);
            t.crackle(0.0, 1.2, 30, (2500.0, 6500.0), 0.4);
            for pitch in [
                329.0, 524.0, 657.0, 1046.0, 2310.0, 2640.0, 3667.0, 4185.0, 5450.0,
            ] {
                t.pure(0.1, pitch, 0.55, 0.07);
            }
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
        Sound::Blast => {
            t.rush(0.0, 1.75, (62.0, 40.0), 0.7, 0.75, linger);
            t.glide(0.0, 0.7, (100.0, 40.0), 0.6, fade);
            for (pitch, level) in [
                (190.0, 0.28),
                (420.0, 0.24),
                (1100.0, 0.26),
                (3000.0, 0.34),
                (6500.0, 0.3),
                (11000.0, 0.22),
            ] {
                t.rush(0.0, 1.45, (pitch, pitch * 0.85), 0.8, level, linger);
            }
            t.crackle(0.0, 0.7, 50, (500.0, 5000.0), 0.6);
        }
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
        Sound::Hint => {
            // A low, soft hum.
            t.glide(0.0, 0.46, (170.0, 169.0), 1.0, hold);
            t.glide(0.0, 0.1, (111.0, 111.0), 0.15, fade);
        }
    }
    t.finish(loudness)
}

/// How loud a part is over its life, both from 0 to 1.
type Shape = fn(f32) -> f32;

fn fall(x: f32) -> f32 {
    (1.0 - x).powi(3)
}

fn swell(x: f32) -> f32 {
    (x * std::f32::consts::PI).sin().max(0.0)
}

fn fade(x: f32) -> f32 {
    1.0 - x
}

/// A sharp click.
fn snap(x: f32) -> f32 {
    (-14.0 * x).exp()
}

/// Rises, stays there and goes.
fn hold(x: f32) -> f32 {
    (x * 8.0).min(1.0) * ((1.0 - x) * 2.2).min(1.0).powi(2)
}

/// Holds for a while, then dies away as a room does.
fn linger(x: f32) -> f32 {
    (-5.0 * (x - 0.25).max(0.0)).exp()
}

/// Holds for longer.
fn sustain(x: f32) -> f32 {
    (-10.0 * (x - 0.6).max(0.0)).exp()
}

/// The resonances of a mouth that sings a vowel: pitch, width and strength.
type Vowel = [(f32, f32, f32); 3];
const AH: Vowel = [
    (700.0, 130.0, 1.0),
    (1150.0, 160.0, 0.6),
    (2700.0, 260.0, 0.25),
];
const OH: Vowel = [
    (430.0, 110.0, 1.0),
    (820.0, 130.0, 0.45),
    (2600.0, 260.0, 0.12),
];

/// A sound in the making. Times and lives are in seconds.
struct Track {
    samples: Vec<f32>,
    seed: u32,
}

impl Default for Track {
    fn default() -> Self {
        Self {
            samples: Vec::new(),
            seed: 0x9e37_79b9,
        }
    }
}

impl Track {
    /// From 0 to 1. The same each time the game is run.
    fn random(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        (self.seed >> 8) as f32 / (1 << 24) as f32
    }

    /// Add to what is there. `wave` gives each sample by its number.
    fn add(&mut self, at: f32, life: f32, mut wave: impl FnMut(usize) -> f32) {
        let start = (at * RATE as f32) as usize;
        let count = (life * RATE as f32) as usize;
        if self.samples.len() < start + count {
            self.samples.resize(start + count, 0.0);
        }
        for (i, sample) in self.samples[start..start + count].iter_mut().enumerate() {
            // Start and end softly, or there would be a click.
            let edge = (i.min(count - i) as f32 / 60.0).min(1.0);
            *sample += wave(i) * edge;
        }
    }

    /// Something struck. After `decay` it has died down to about a third.
    fn ring(&mut self, at: f32, pitch: f32, decay: f32, gain: f32) {
        for (ratio, level, haste) in GLASS {
            let frequency = pitch * ratio;
            if frequency > RATE as f32 * 0.4 {
                continue;
            }
            self.pure(at, frequency, decay / haste, level * gain);
        }
    }

    /// A tap that starts at full strength, without the soft edge of the other sounds. `decay` is
    /// short enough for it to have no clear pitch.
    fn tick(&mut self, at: f32, pitch: f32, decay: f32, gain: f32) {
        let start = (at * RATE as f32) as usize;
        let count = (decay * 8.0 * RATE as f32) as usize;
        if self.samples.len() < start + count {
            self.samples.resize(start + count, 0.0);
        }
        for (i, sample) in self.samples[start..start + count].iter_mut().enumerate() {
            let time = i as f32 / RATE as f32;
            *sample -= (time * pitch * TAU).cos() * (-time / decay).exp() * gain;
        }
    }

    /// A tone without overtones that dies away. After `decay` it is down to about a third.
    fn pure(&mut self, at: f32, pitch: f32, decay: f32, gain: f32) {
        let fade = (-1.0 / (decay * RATE as f32)).exp();
        let (mut phase, mut level) = (0.0, gain);
        self.add(at, decay * 6.0, |_| {
            phase = (phase + pitch / RATE as f32).fract();
            level *= fade;
            (phase * TAU).sin() * level
        });
    }

    /// Two such tones, one on either side of a pitch, which makes it tremble.
    fn pair(&mut self, at: f32, pitch: f32, apart: f32, decay: f32, gain: f32) {
        for side in [-0.5, 0.5] {
            self.pure(at, pitch * (1.0 + side * apart), decay, gain);
        }
    }

    /// A plain tone that slides from one pitch to another.
    fn glide(&mut self, at: f32, life: f32, pitch: (f32, f32), gain: f32, shape: Shape) {
        let count = life * RATE as f32;
        let mut phase = 0.0;
        self.add(at, life, |i| {
            let x = i as f32 / count;
            phase = (phase + slide(pitch, x) / RATE as f32).fract();
            (phase * TAU).sin() * shape(x) * gain
        });
    }

    /// A few voices that sing the same note, each slightly off.
    fn choir(&mut self, at: f32, pitch: f32, life: f32, gain: f32, vowel: Vowel) {
        const SIZE: usize = 2048;
        // One wave of the voice, as adding up the overtones for each sample would be slow.
        let mut wave = [0.0; SIZE];
        for harmonic in 1..=(4000.0 / pitch) as usize {
            let frequency = pitch * harmonic as f32;
            let mouth: f32 = vowel
                .iter()
                .map(|(middle, width, level)| {
                    level / (1.0 + ((frequency - middle) / width).powi(2))
                })
                .sum();
            let level = (0.05 + mouth) / (harmonic as f32).sqrt();
            for (i, value) in wave.iter_mut().enumerate() {
                // Out of step, as in step they would add up to a sharp peak.
                let turn = i as f32 / SIZE as f32 + 0.37 * harmonic as f32;
                *value += (harmonic as f32 * turn * TAU).sin() * level;
            }
        }
        let count = life * RATE as f32;
        for (detune, rate) in [(0.994, 4.7), (1.0, 5.3), (1.007, 5.9)] {
            let mut phase = self.random();
            self.add(at, life, |i| {
                let x = i as f32 / count;
                let time = i as f32 / RATE as f32;
                let vibrato = 1.0 + 0.006 * (time * rate * TAU).sin();
                phase = (phase + pitch * detune * vibrato / RATE as f32).fract();
                let open = (time / 0.07).min(1.0);
                wave[(phase * SIZE as f32) as usize % SIZE] * open * sustain(x) * gain / 3.0
            });
        }
    }

    /// Noise around a pitch that slides. The higher `sharpness`, the closer around it. `gain` is
    /// how loud it is, whatever the pitch.
    fn rush(
        &mut self,
        at: f32,
        life: f32,
        pitch: (f32, f32),
        sharpness: f32,
        gain: f32,
        shape: Shape,
    ) {
        let count = (life * RATE as f32) as usize;
        let noise: Vec<f32> = (0..count).map(|_| self.random() * 2.0 - 1.0).collect();
        let (mut low, mut band) = (0.0, 0.0);
        self.add(at, life, |i| {
            let x = i as f32 / count as f32;
            // A state variable filter.
            let g = (std::f32::consts::PI * slide(pitch, x) / RATE as f32).tan();
            let k = 1.0 / sharpness;
            let v = (noise[i] - low - (g + k) * band) / (1.0 + g * (g + k));
            let middle = band + g * v;
            band = middle + g * v;
            let bottom = low + g * middle;
            low = bottom + g * middle;
            // The part of the noise that gets through.
            let share = 1.6 * slide(pitch, x) * k / (RATE as f32 / 2.0);
            middle * k * shape(x) * gain / (share.min(1.0) / 3.0).sqrt()
        });
    }

    /// The hum of electricity: harsh, and never quite steady.
    fn buzz(&mut self, at: f32, life: f32, pitch: (f32, f32), gain: f32, shape: Shape) {
        let count = (life * RATE as f32) as usize;
        // Its loudness jumps about 40 times a second.
        let jumps: Vec<f32> = (0..=count / 1100).map(|_| self.random()).collect();
        let mut phase = 0.0;
        let mut level = 0.5;
        self.add(at, life, |i| {
            let x = i as f32 / count as f32;
            level += (0.3 + 0.7 * jumps[i / 1100] - level) * 0.01;
            phase = (phase + slide(pitch, x) / RATE as f32).fract();
            let wave: f32 = (1..=12)
                .map(|n| (phase * n as f32 * TAU).sin() / (n as f32).sqrt())
                .sum();
            wave * 0.4 * level * shape(x) * gain
        });
    }

    /// Tiny snaps of noise at random moments.
    fn crackle(&mut self, at: f32, life: f32, count: usize, pitch: (f32, f32), gain: f32) {
        for _ in 0..count {
            let from = at + life * self.random();
            let middle = pitch.0 + (pitch.1 - pitch.0) * self.random();
            let long = 0.006 + 0.022 * self.random();
            let level = gain * (0.3 + 0.7 * self.random());
            self.rush(from, long, (middle, middle * 0.7), 2.0, level, fall);
        }
    }

    /// Let everything so far come up from silence.
    fn swell_in(&mut self, life: f32) {
        let count = life * RATE as f32;
        for (i, sample) in self.samples.iter_mut().take(count as usize).enumerate() {
            *sample *= (i as f32 / count).powi(2);
        }
    }

    /// Repeat everything so far a few times, ever softer.
    fn echo(&mut self, delay: f32, gain: f32) {
        let dry = self.samples.clone();
        for i in 1..=3 {
            let level = gain.powi(i);
            self.add(delay * i as f32, dry.len() as f32 / RATE as f32, |n| {
                dry[n] * level
            });
        }
    }

    fn finish(mut self, loudness: f32) -> Vec<f32> {
        let gain = loudness / loudest_moment(&self.samples).max(1e-6);
        for sample in &mut self.samples {
            *sample *= gain;
        }
        // What can no longer be heard would only keep other sounds from playing.
        let end = self.samples.iter().rposition(|s| s.abs() > SILENCE);
        self.samples.truncate(end.map_or(0, |end| end + 1));
        self.samples
    }
}

/// Between two pitches, as the ear hears it. `x` is from 0 to 1.
fn slide((from, to): (f32, f32), x: f32) -> f32 {
    from * (to / from).powf(x)
}

/// The root mean square of the loudest twentieth of a second.
fn loudest_moment(samples: &[f32]) -> f32 {
    let window = RATE as usize / 20;
    samples
        .chunks(window)
        .map(|chunk| (chunk.iter().map(|x| x * x).sum::<f32>() / window as f32).sqrt())
        .fold(0.0, f32::max)
}

/// The samples as a WAV file, which is what Bevy plays: mono, 16 bits.
pub fn wav(samples: &[f32]) -> Vec<u8> {
    let size = 2 * samples.len() as u32;
    let mut bytes = Vec::with_capacity(44 + size as usize);
    bytes.extend(b"RIFF");
    bytes.extend((36 + size).to_le_bytes());
    bytes.extend(b"WAVEfmt ");
    bytes.extend(16_u32.to_le_bytes());
    // Uncompressed, and one channel.
    bytes.extend(1_u16.to_le_bytes());
    bytes.extend(1_u16.to_le_bytes());
    bytes.extend(RATE.to_le_bytes());
    bytes.extend((2 * RATE).to_le_bytes());
    bytes.extend(2_u16.to_le_bytes());
    bytes.extend(16_u16.to_le_bytes());
    bytes.extend(b"data");
    bytes.extend(size.to_le_bytes());
    for sample in samples {
        let value = (sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16;
        bytes.extend(value.to_le_bytes());
    }
    bytes
}
