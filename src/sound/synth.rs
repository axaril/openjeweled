//! Makes sounds from nothing but arithmetic. No recordings are used. `recipes` puts them together
//! from the instruments of a [`Track`], chiefly three: `ring`, a struck piece of glass or metal;
//! `glide`, a tone that slides; and `rush`, filtered noise.

use std::f32::consts::{PI, TAU};

/// Samples per second.
const RATE: u32 = 44_100;

/// Samples below this at the end of a sound are left out.
const SILENCE: f32 = 0.0005;

/// The overtones of a ringing gem: pitch, loudness, and how much faster each dies away.
const GLASS: [(f32, f32, f32); 4] = [
    (1.0, 1.0, 1.0),
    (2.0, 0.35, 1.6),
    (3.01, 0.16, 2.4),
    (5.43, 0.09, 4.0),
];

/// How loud a part is over its life, both from 0 to 1.
pub type Shape = fn(f32) -> f32;

pub fn fall(x: f32) -> f32 {
    (1.0 - x).powi(3)
}

pub fn swell(x: f32) -> f32 {
    (x * PI).sin().max(0.0)
}

pub fn fade(x: f32) -> f32 {
    1.0 - x
}

/// A sharp click.
pub fn snap(x: f32) -> f32 {
    (-14.0 * x).exp()
}

/// Rises, stays there and goes.
pub fn hold(x: f32) -> f32 {
    (x * 8.0).min(1.0) * ((1.0 - x) * 2.2).min(1.0).powi(2)
}

/// Holds for a while, then dies away as a room does.
pub fn linger(x: f32) -> f32 {
    (-5.0 * (x - 0.25).max(0.0)).exp()
}

/// Holds for longer.
pub fn sustain(x: f32) -> f32 {
    (-10.0 * (x - 0.6).max(0.0)).exp()
}

/// The resonances of a mouth that sings a vowel: pitch, width and strength.
pub type Vowel = [(f32, f32, f32); 3];
pub const AH: Vowel = [
    (700.0, 130.0, 1.0),
    (1150.0, 160.0, 0.6),
    (2700.0, 260.0, 0.25),
];
pub const OH: Vowel = [
    (430.0, 110.0, 1.0),
    (820.0, 130.0, 0.45),
    (2600.0, 260.0, 0.12),
];

/// A sound in the making. Times and lives are in seconds.
pub struct Track {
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
    pub fn random(&mut self) -> f32 {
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
    pub fn ring(&mut self, at: f32, pitch: f32, decay: f32, gain: f32) {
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
    pub fn tick(&mut self, at: f32, pitch: f32, decay: f32, gain: f32) {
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
    pub fn pure(&mut self, at: f32, pitch: f32, decay: f32, gain: f32) {
        let fade = (-1.0 / (decay * RATE as f32)).exp();
        let (mut phase, mut level) = (0.0, gain);
        self.add(at, decay * 6.0, |_| {
            phase = (phase + pitch / RATE as f32).fract();
            level *= fade;
            (phase * TAU).sin() * level
        });
    }

    /// Two such tones, one on either side of a pitch, which makes it tremble.
    pub fn pair(&mut self, at: f32, pitch: f32, apart: f32, decay: f32, gain: f32) {
        for side in [-0.5, 0.5] {
            self.pure(at, pitch * (1.0 + side * apart), decay, gain);
        }
    }

    /// A plain tone that slides from one pitch to another.
    pub fn glide(&mut self, at: f32, life: f32, pitch: (f32, f32), gain: f32, shape: Shape) {
        let count = life * RATE as f32;
        let slide = Slide::new(pitch);
        let mut phase = 0.0;
        self.add(at, life, |i| {
            let x = i as f32 / count;
            phase = (phase + slide.at(x) / RATE as f32).fract();
            (phase * TAU).sin() * shape(x) * gain
        });
    }

    /// A few voices that sing the same note, each slightly off.
    pub fn choir(&mut self, at: f32, pitch: f32, life: f32, gain: f32, vowel: Vowel) {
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
    pub fn rush(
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
        let slide = Slide::new(pitch);
        let k = 1.0 / sharpness;
        // How the filter is set, and what makes up for the part of the noise that it stops.
        let tune = |pitch: f32| {
            let share = 1.6 * pitch * k / (RATE as f32 / 2.0);
            (
                (PI * pitch / RATE as f32).tan(),
                (share.min(1.0) / 3.0).sqrt(),
            )
        };
        // Working this out for each sample is slow, and only needed if the pitch slides.
        let steady = slide.is_steady().then(|| tune(slide.from));
        let (mut low, mut band) = (0.0, 0.0);
        self.add(at, life, |i| {
            let x = i as f32 / count as f32;
            let (g, passed) = steady.unwrap_or_else(|| tune(slide.at(x)));
            // A state variable filter.
            let v = (noise[i] - low - (g + k) * band) / (1.0 + g * (g + k));
            let middle = band + g * v;
            band = middle + g * v;
            let bottom = low + g * middle;
            low = bottom + g * middle;
            middle * k * shape(x) * gain / passed
        });
    }

    /// The hum of electricity: harsh, and never quite steady.
    pub fn buzz(&mut self, at: f32, life: f32, pitch: (f32, f32), gain: f32, shape: Shape) {
        let count = (life * RATE as f32) as usize;
        // Its loudness jumps about 40 times a second.
        let jumps: Vec<f32> = (0..=count / 1100).map(|_| self.random()).collect();
        let slide = Slide::new(pitch);
        let mut phase = 0.0;
        let mut level = 0.5;
        self.add(at, life, |i| {
            let x = i as f32 / count as f32;
            level += (0.3 + 0.7 * jumps[i / 1100] - level) * 0.01;
            phase = (phase + slide.at(x) / RATE as f32).fract();
            let wave: f32 = (1..=12)
                .map(|n| (phase * n as f32 * TAU).sin() / (n as f32).sqrt())
                .sum();
            wave * 0.4 * level * shape(x) * gain
        });
    }

    /// Tiny snaps of noise at random moments.
    pub fn crackle(&mut self, at: f32, life: f32, count: usize, pitch: (f32, f32), gain: f32) {
        for _ in 0..count {
            let from = at + life * self.random();
            let middle = pitch.0 + (pitch.1 - pitch.0) * self.random();
            let long = 0.006 + 0.022 * self.random();
            let level = gain * (0.3 + 0.7 * self.random());
            self.rush(from, long, (middle, middle * 0.7), 2.0, level, fall);
        }
    }

    /// Let everything so far come up from silence.
    pub fn swell_in(&mut self, life: f32) {
        let count = life * RATE as f32;
        for (i, sample) in self.samples.iter_mut().take(count as usize).enumerate() {
            *sample *= (i as f32 / count).powi(2);
        }
    }

    /// Repeat everything so far a few times, ever softer.
    pub fn echo(&mut self, delay: f32, gain: f32) {
        let dry = self.samples.clone();
        for i in 1..=3 {
            let level = gain.powi(i);
            self.add(delay * i as f32, dry.len() as f32 / RATE as f32, |n| {
                dry[n] * level
            });
        }
    }

    /// The samples, made as loud as `loudness` at their [`loudest_moment`].
    pub fn finish(mut self, loudness: f32) -> Vec<f32> {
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

/// The way from one pitch to another, even to the ear.
struct Slide {
    from: f32,
    ratio: f32,
}

impl Slide {
    fn new((from, to): (f32, f32)) -> Self {
        Self {
            from,
            ratio: to / from,
        }
    }

    fn is_steady(&self) -> bool {
        self.ratio == 1.0
    }

    /// `x` is from 0 to 1.
    fn at(&self, x: f32) -> f32 {
        if self.is_steady() {
            self.from
        } else {
            self.from * self.ratio.powf(x)
        }
    }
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
