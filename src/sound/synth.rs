//! Makes sounds from nothing but arithmetic. No recordings are used. `recipes` puts them together
//! from the instruments of a [`Track`], chiefly three: `ring`, a struck piece of glass or metal;
//! `glide`, a tone that slides; and `rush`, filtered noise.

use std::f32::consts::{PI, TAU};

/// Samples per second.
pub(super) const RATE: u32 = 44_100;

/// Samples below this at the end of a sound are left out.
const SILENCE: f32 = 0.0005;

/// Working out a loudness for each sample is slow, and it hardly changes in between. So it is only done
/// once for so many, with straight lines between them.
const STEP: usize = 32;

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

/// Stays the same, and lets go quickly but softly.
pub fn hold(x: f32) -> f32 {
    ((1.0 - x) / 0.25).min(1.0) * (x / 0.05).min(1.0)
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
#[derive(Clone)]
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
    /// One whose noise differs from that of others. For the two sides of a stereo sound.
    pub fn seeded(seed: u32) -> Self {
        Self {
            seed: seed.wrapping_mul(0x9e37_79b9) | 1,
            ..Self::default()
        }
    }

    /// From 0 to 1. The same each time the game is run.
    pub fn random(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        (self.seed >> 8) as f32 / (1 << 24) as f32
    }

    /// So many samples of noise, from -1 to 1.
    fn noise(&mut self, count: usize) -> Vec<f32> {
        (0..count).map(|_| self.random() * 2.0 - 1.0).collect()
    }

    /// The samples of a part of the sound, which gets longer if need be.
    fn part(&mut self, at: f32, life: f32) -> &mut [f32] {
        let start = (at * RATE as f32) as usize;
        let end = start + (life * RATE as f32) as usize;
        if self.samples.len() < end {
            self.samples.resize(end, 0.0);
        }
        &mut self.samples[start..end]
    }

    /// Add to what is there. `wave` gives each sample by its number.
    fn add(&mut self, at: f32, life: f32, mut wave: impl FnMut(usize) -> f32) {
        let part = self.part(at, life);
        let count = part.len();
        for (i, sample) in part.iter_mut().enumerate() {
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
        for (i, sample) in self.part(at, decay * 8.0).iter_mut().enumerate() {
            let time = i as f32 / RATE as f32;
            *sample -= (time * pitch * TAU).cos() * (-time / decay).exp() * gain;
        }
    }

    /// A tone without overtones that dies away. After `decay` it is down to about a third.
    pub fn pure(&mut self, at: f32, pitch: f32, decay: f32, gain: f32) {
        let fade = (-1.0 / (f64::from(decay) * f64::from(RATE))).exp();
        let mut tone = Tone::new(pitch, fade);
        self.add(at, decay * 6.0, |_| tone.next() * gain);
    }

    /// A plain tone that slides from one pitch to another.
    pub fn glide(&mut self, at: f32, life: f32, pitch: (f32, f32), gain: f32, shape: Shape) {
        let count = life * RATE as f32;
        let slide = Slide::new(pitch);
        if slide.is_steady() {
            let mut tone = Tone::new(slide.from, 1.0);
            let mut level = Steps::new(|i| shape((i as f32 / count).min(1.0)) * gain);
            self.add(at, life, |i| tone.next() * level.at(i));
            return;
        }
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
        let noise = self.noise(count);
        let slide = Slide::new(pitch);
        let mut filter = Filter::new(sharpness);
        let k = filter.k;
        // How the filter is set, and what makes up for the part of the noise that it stops.
        let tune = |pitch: f32| {
            let share = 1.6 * pitch * k / (RATE as f32 / 2.0);
            (Tuning::new(pitch, k), (share.min(1.0) / 3.0).sqrt())
        };
        // Working this out for each sample is slow, and only needed if the pitch slides.
        let steady = slide.is_steady().then(|| tune(slide.from));
        self.add(at, life, |i| {
            let x = i as f32 / count as f32;
            let (tuning, passed) = steady.unwrap_or_else(|| tune(slide.at(x)));
            filter.pass(noise[i], tuning) * shape(x) * gain / passed
        });
    }

    /// Noise around a pitch, whose loudness follows a curve of points in seconds and decibels. It is
    /// filtered twice, so it keeps to its pitch more strictly than a [`rush`](Self::rush).
    pub fn sizzle(&mut self, pitch: f32, sharpness: f32, curve: &[(f32, f32)]) {
        let life = curve.last().map_or(0.0, |point| point.0);
        let count = (life * RATE as f32) as usize;
        let mut noise = self.noise(count);
        let mut filters = [Filter::new(sharpness), Filter::new(sharpness)];
        let tuning = Tuning::new(pitch, filters[0].k);
        for sample in &mut noise {
            for filter in &mut filters {
                *sample = filter.pass(*sample, tuning);
            }
        }
        let power = noise.iter().map(|x| x * x).sum::<f32>() / count.max(1) as f32;
        let gain = 1.0 / power.sqrt().max(1e-6);
        let mut loudness = Steps::new(|i| {
            let level = follow(curve, i as f32 / RATE as f32);
            gain * 10.0_f32.powf(level / 20.0)
        });
        self.add(0.0, life, |i| noise[i] * loudness.at(i));
    }

    /// Let everything so far throb `rate` times a second, never quite as strongly as before. `depth` is how much
    /// of it is lost between two beats, from 0 to 1, at the start and at the end.
    pub fn throb(&mut self, rate: f32, depth: (f32, f32)) {
        let count = self.samples.len();
        let period = RATE as f32 / rate;
        let mut beat = 0.0;
        let (mut from, mut to) = (1.0, 1.0);
        for i in 0..count {
            if i as f32 >= beat {
                beat += period * (0.85 + 0.3 * self.random());
                from = to;
                to = 0.55 + 0.9 * self.random();
            }
            let x = 1.0 - ((beat - i as f32) / period).clamp(0.0, 1.0);
            let lull = (x * PI).sin().powi(2);
            let depth = depth.0 + (depth.1 - depth.0) * i as f32 / count as f32;
            self.samples[i] *=
                (1.0 - depth * lull) * (1.0 + depth * (from + (to - from) * x - 1.0));
        }
    }

    /// A tone whose pitch follows a curve of points in seconds and hertz.
    pub fn dive(&mut self, curve: &[(f32, f32)], gain: f32, shape: Shape) {
        let (Some(first), Some(last)) = (curve.first(), curve.last()) else {
            return;
        };
        let life = last.0 - first.0;
        let mut phase = 0.0;
        self.add(first.0, life, |i| {
            let time = i as f32 / RATE as f32;
            phase = (phase + follow(curve, first.0 + time) / RATE as f32).fract();
            (phase * TAU).sin() * shape(time / life) * gain
        });
    }

    /// Play everything so far as a tape that starts `faster` times as fast and speeds up by so many octaves
    /// a second. That makes it higher and shorter at once.
    pub fn bend(&mut self, faster: f32, octaves: f32) {
        let rise = f64::from(octaves) * std::f64::consts::LN_2;
        let faster = f64::from(faster);
        let tape = std::mem::take(&mut self.samples);
        let at = |i: usize| tape.get(i).copied().unwrap_or(0.0);
        self.samples = (0..)
            .map(|i| {
                let time = f64::from(i) / f64::from(RATE);
                (time * rise).exp_m1() / rise * faster * f64::from(RATE)
            })
            .take_while(|place| *place < tape.len() as f64)
            .map(|place| {
                let i = place as usize;
                let x = place.fract() as f32;
                // A curve through the four samples around it, as straight lines would dull it.
                let (a, b, c, d) = (at(i.saturating_sub(1)), at(i), at(i + 1), at(i + 2));
                let bow = 2.0 * a - 5.0 * b + 4.0 * c - d + (3.0 * (b - c) + d - a) * x;
                b + 0.5 * x * (c - a + x * bow)
            })
            .collect();
    }

    /// Let some of another sound be heard in this one, as each side of a stereo sound is in the other.
    pub fn bleed(&mut self, other: &Track, gain: f32) {
        for (sample, other) in self.samples.iter_mut().zip(&other.samples) {
            *sample += other * gain;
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

/// A steady tone, which dies away if it is to. Each sample is the one before it, turned a little, which is
/// far quicker than a sine. In double precision, so that no error builds up that could be heard.
struct Tone {
    sin: f64,
    cos: f64,
    /// By how much to turn, and at once to fade.
    turn: (f64, f64),
}

impl Tone {
    /// `fade` is how much of it is left after each sample.
    fn new(pitch: f32, fade: f64) -> Self {
        let (sin, cos) = (f64::from(pitch) / f64::from(RATE) * std::f64::consts::TAU).sin_cos();
        Self {
            sin: 0.0,
            cos: 1.0,
            turn: (sin * fade, cos * fade),
        }
    }

    fn next(&mut self) -> f32 {
        let (sin, cos) = self.turn;
        (self.sin, self.cos) = (
            self.sin * cos + self.cos * sin,
            self.cos * cos - self.sin * sin,
        );
        self.sin as f32
    }
}

/// A value that is only worked out every [`STEP`] samples. They must be asked for in order.
struct Steps<F> {
    value: F,
    from: f32,
    to: f32,
}

impl<F: Fn(usize) -> f32> Steps<F> {
    /// `value` gives it by the number of the sample.
    fn new(value: F) -> Self {
        Self {
            from: 0.0,
            to: value(0),
            value,
        }
    }

    fn at(&mut self, i: usize) -> f32 {
        let part = i % STEP;
        if part == 0 {
            (self.from, self.to) = (self.to, (self.value)(i + STEP));
        }
        self.from + (self.to - self.from) * part as f32 / STEP as f32
    }
}

/// What a [`Filter`] needs to know of a pitch.
#[derive(Clone, Copy)]
struct Tuning {
    g: f32,
    /// How much it holds back. Kept, as a division for each sample is slow.
    damping: f32,
}

impl Tuning {
    /// `k` is that of the filter.
    fn new(pitch: f32, k: f32) -> Self {
        let g = (PI * pitch / RATE as f32).tan();
        Self {
            g,
            damping: 1.0 / (1.0 + g * (g + k)),
        }
    }
}

/// Lets through what is near a pitch: a state variable filter.
struct Filter {
    low: f32,
    band: f32,
    /// How wide it is.
    k: f32,
}

impl Filter {
    /// The higher `sharpness`, the less it lets through.
    fn new(sharpness: f32) -> Self {
        Self {
            low: 0.0,
            band: 0.0,
            k: 1.0 / sharpness,
        }
    }

    /// The next sample, filtered.
    fn pass(&mut self, sample: f32, Tuning { g, damping }: Tuning) -> f32 {
        let k = self.k;
        let v = (sample - self.low - (g + k) * self.band) * damping;
        let middle = self.band + g * v;
        self.band = middle + g * v;
        let bottom = self.low + g * middle;
        self.low = bottom + g * middle;
        middle * k
    }
}

/// The value of a curve at a time, between the points on either side.
fn follow(curve: &[(f32, f32)], time: f32) -> f32 {
    let after = curve.partition_point(|point| point.0 <= time);
    match (
        after.checked_sub(1).and_then(|i| curve.get(i)),
        curve.get(after),
    ) {
        (Some(a), Some(b)) => a.1 + (b.1 - a.1) * (time - a.0) / (b.0 - a.0),
        (Some(end), None) | (None, Some(end)) => end.1,
        (None, None) => 0.0,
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

/// The channels as a WAV file, which is what Bevy plays: 16 bits, one channel or two.
pub fn wav(channels: &[Vec<f32>]) -> Vec<u8> {
    let count = channels.iter().map(Vec::len).max().unwrap_or(0);
    let width = 2 * channels.len() as u16;
    let size = u32::from(width) * count as u32;
    let mut bytes = Vec::with_capacity(44 + size as usize);
    bytes.extend(b"RIFF");
    bytes.extend((36 + size).to_le_bytes());
    bytes.extend(b"WAVEfmt ");
    bytes.extend(16_u32.to_le_bytes());
    // Uncompressed.
    bytes.extend(1_u16.to_le_bytes());
    bytes.extend((width / 2).to_le_bytes());
    bytes.extend(RATE.to_le_bytes());
    bytes.extend((u32::from(width) * RATE).to_le_bytes());
    bytes.extend(width.to_le_bytes());
    bytes.extend(16_u16.to_le_bytes());
    bytes.extend(b"data");
    bytes.extend(size.to_le_bytes());
    for i in 0..count {
        for channel in channels {
            let sample = channel.get(i).copied().unwrap_or(0.0);
            let value = (sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16;
            bytes.extend(value.to_le_bytes());
        }
    }
    bytes
}
