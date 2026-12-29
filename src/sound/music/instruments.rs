//! One cycle per pitched instrument, played by two slightly detuned oscillators.
//! Percussion uses short, synthesized hits from the same Track as the game's effects.

use super::{
    classic, menu, poker, speed, stratamax,
    synth::{RATE, Track, fall},
};
use std::{collections::HashMap, f32::consts::TAU, sync::Arc};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Instrument {
    /// Not a sound. Takes the note that is held on the channel to another level, over
    /// the length given. Without a length it does so at once.
    Fade,
    Bass,
    Sub,
    Pulse,
    Bloom,
    Strings,
    Pad,
    Swell,
    Keys,
    Piano,
    Grand,
    Lead,
    Reed,
    Bells,
    Chime,
    Electric,
    Mellow,
    Blip,
    Finger,
    Pluck,
    Harp,
    Flute,
    HandDrum,
    Kick,
    Tom,
    Snare,
    Shaker,
    Hat,
    Crash,
}

pub(super) struct Bank(HashMap<Instrument, Patch>);

impl Default for Bank {
    fn default() -> Self {
        let mut patches = HashMap::new();
        for &(_, notes) in speed::ORDERS
            .iter()
            .chain(&classic::ORDERS)
            .chain(&menu::ORDERS)
            .chain(&poker::ORDERS)
            .chain(&stratamax::ORDERS)
            .copied()
            .flatten()
        {
            for &(_, instrument, ..) in notes {
                if instrument == Instrument::Fade {
                    continue;
                }
                patches
                    .entry(instrument)
                    .or_insert_with(|| instrument.patch());
            }
        }
        Self(patches)
    }
}

struct Patch {
    samples: Arc<[f32]>,
    gain: f32,
    attack: f32,
    decay: f32,
    spread: f32,
}

const CYCLE: usize = 2048;

impl Instrument {
    fn patch(self) -> Patch {
        use Instrument::*;
        // Harmonics, gain, attack and decay in seconds, and detuning in parts per thousand.
        let (partials, gain, attack, decay, spread): (&[f32], f32, f32, f32, f32) = match self {
            Bass => (&[1., 0.44, 0.24, 0.15, 0.08, 0.04], 0.048, 0.017, 3.5, 1.8),
            // Close to a sine, with just enough above it to be heard on small speakers.
            Sub => (&[1., 0.12, 0.05], 0.09, 0.006, 9., 0.4),
            Pulse => (&[1., 0.65, 0.28, 0.19, 0.1], 0.056, 0.004, 0.105, 0.0),
            Bloom => (
                &[1., 0.68, 0.32, 0.24, 0.17, 0.1, 0.05],
                0.054,
                0.06,
                1.6,
                3.0,
            ),
            Strings => (
                &[1., 0.47, 0.3, 0.2, 0.12, 0.09, 0.04],
                0.031,
                0.16,
                3.2,
                5.0,
            ),
            Pad => (&[1., 0.62, 0.2, 0.1], 0.021, 0.13, 3.5, 5.5),
            Swell => (&[1., 0.8, 0.32, 0.18], 0.024, 0.48, 4., 4.0),
            Keys => (&[1., 0.58, 0.17, 0.09, 0.05], 0.036, 0.005, 0.64, 1.5),
            Piano => (&[1., 0.54, 0.19, 0.1, 0.14, 0.04], 0.034, 0.008, 1.85, 1.8),
            // The menu piano has a strong second harmonic even in the lowest octave.
            Grand => (
                &[0.86, 1., 0.52, 0.34, 0.19, 0.14, 0.08, 0.05],
                0.034,
                0.019,
                0.62,
                2.4,
            ),
            Lead => (&[1., 0.41, 0.13, 0.09, 0.04], 0.053, 0.006, 0.42, 2.1),
            Reed => (&[1., 0.14, 0.39, 0.07, 0.13], 0.029, 0.013, 0.58, 3.0),
            Bells => (&[0.66, 1., 0.05, 0.11, 0., 0.16], 0.041, 0.003, 0.34, 2.5),
            Chime => (&[1., 0.14, 0.25, 0.02], 0.016, 0.004, 0.31, 2.8),
            Electric => (&[1., 0.03, 0.26], 0.04, 0.003, 0.8, 1.6),
            Mellow => (&[1., 0.03], 0.09, 0.004, 0.45, 1.2),
            Blip => (&[1., 0.03], 0.06, 0.003, 0.08, 1.2),
            // The octave is what is heard of it, as on a bass guitar.
            Finger => (&[0.15, 1., 0.12, 0.24, 0.05, 0.1], 0.08, 0.003, 0.16, 1.2),
            Pluck => (&[1., 0.53, 0.18, 0.13], 0.028, 0.004, 0.32, 2.5),
            Harp => (
                &[1., 0.69, 0.23, 0.28, 0.1, 0.07, 0.05],
                0.038,
                0.003,
                0.38,
                1.1,
            ),
            Flute => (&[1., 0.19, 0.065, 0.04], 0.044, 0.032, 1.45, 1.4),
            _ => return self.drum(),
        };
        let samples = (0..CYCLE)
            .map(|i| {
                let phase = i as f32 * TAU / CYCLE as f32;
                partials
                    .iter()
                    .enumerate()
                    .map(|(n, gain)| gain * (phase * (n + 1) as f32 + n as f32 * 1.7).sin())
                    .sum::<f32>()
            })
            .collect();
        Patch {
            samples,
            gain,
            attack: 1.0 / (attack * RATE as f32),
            decay: (-1.0 / (decay * RATE as f32)).exp(),
            spread: spread * 0.001,
        }
    }

    fn drum(self) -> Patch {
        use Instrument::*;
        let mut t = Track::default();
        let gain = match self {
            Kick => {
                t.dive(
                    &[(0., 185.), (0.035, 76.), (0.11, 53.), (0.4, 45.)],
                    1.,
                    fall,
                );
                t.rush(0., 0.025, (3200., 900.), 0.7, 0.12, fall);
                0.075
            }
            Tom => {
                t.glide(0., 0.34, (117., 62.), 1., fall);
                t.pure(0., 205., 0.038, 0.28);
                0.054
            }
            HandDrum => {
                t.glide(0., 0.28, (184., 133.), 0.85, fall);
                t.pure(0., 239., 0.055, 0.52);
                t.pure(0., 386., 0.033, 0.26);
                t.rush(0., 0.105, (2400., 750.), 0.8, 0.44, fall);
                0.048
            }
            Snare => {
                t.glide(0., 0.15, (218., 147.), 0.75, fall);
                t.rush(0., 0.26, (3100., 1450.), 0.55, 0.74, fall);
                0.036
            }
            Shaker | Hat => {
                t.rush(
                    0.,
                    if self == Hat { 0.14 } else { 0.09 },
                    (9200., 6900.),
                    1.6,
                    1.,
                    fall,
                );
                if self == Hat { 0.012 } else { 0.009 }
            }
            Crash => {
                t.rush(0., 2.9, (9400., 5200.), 1.1, 0.7, fall);
                t.rush(0., 1.2, (4200., 2400.), 0.6, 0.38, fall);
                0.022
            }
            _ => unreachable!(),
        };
        Patch {
            samples: t.finish(gain).into(),
            gain: 1.,
            attack: 0.,
            decay: 1.,
            spread: 0.,
        }
    }
}

/// One sounding note. The release can overlap the next note on the channel.
pub(super) struct Voice {
    channel: u8,
    samples: Arc<[f32]>,
    phase: [f32; 2],
    step: [f32; 2],
    attack: f32,
    envelope: f32,
    decay: f32,
    gain: [f32; 2],
    /// From 0 to 1, what a fade adds to it for each sample, and for how many more.
    level: f32,
    slide: f32,
    sliding: u32,
    left: u32,
    panic: bool,
}

impl Bank {
    pub(super) fn play(
        &self,
        channel: u8,
        instrument: Instrument,
        pitch: u8,
        frames: u32,
        level: u8,
        panic: bool,
    ) -> Voice {
        let p = &self.0[&instrument];
        let drum = p.attack == 0.;
        let step = if drum {
            2.0_f32.powf((pitch as f32 - 60.) / 12.)
        } else {
            let hz = 440. * 2.0_f32.powf((pitch as f32 - 69.) / 12.);
            hz * CYCLE as f32 / RATE as f32
        };
        let pan = match instrument {
            Instrument::Bass
            | Instrument::Sub
            | Instrument::Kick
            | Instrument::Pulse
            | Instrument::Bloom => 0.,
            _ => ((channel * 7 % 11) as f32 - 5.) * 0.07,
        };
        Voice {
            channel,
            samples: p.samples.clone(),
            phase: [0.; 2],
            step: [step * (1. - p.spread), step * (1. + p.spread)],
            attack: p.attack,
            envelope: if drum { 1. } else { 0. },
            decay: p.decay,
            gain: [p.gain * (1. - pan), p.gain * (1. + pan)],
            level: level as f32 / 64.,
            slide: 0.,
            sliding: 0,
            left: if drum {
                (p.samples.len() as f32 / step) as u32
            } else {
                frames
            },
            panic,
        }
    }
}

impl Voice {
    pub(super) fn release(&mut self) {
        self.left = 0;
    }

    pub(super) fn is_held_on(&self, channel: u8) -> bool {
        self.channel == channel && self.left > 0
    }

    pub(super) fn fade(&mut self, level: u8, frames: u32) {
        // Even a sudden change takes five milliseconds, so that it does not click.
        self.sliding = frames.max(RATE / 200);
        self.slide = (level as f32 / 64. - self.level) / self.sliding as f32;
    }

    pub(super) fn mix(&mut self, out: &mut [f32; 2], panic: f32) -> bool {
        if self.left == 0 {
            if self.envelope < 0.0005 {
                return false;
            }
            self.envelope *= 0.9993;
        } else {
            self.left -= 1;
            self.envelope = (self.envelope + self.attack).min(1.);
        }
        if self.sliding > 0 {
            self.sliding -= 1;
            self.level += self.slide;
        }
        let gain = self.envelope * self.level * if self.panic { panic } else { 1. };
        for (i, sample) in out.iter_mut().enumerate() {
            let phase = &mut self.phase[i];
            let at = *phase as usize;
            let Some(&a) = self.samples.get(at) else {
                return false;
            };
            let b = self.samples.get(at + 1).copied().unwrap_or_else(|| {
                if self.attack == 0. {
                    0.
                } else {
                    self.samples[0]
                }
            });
            *sample += (a + (b - a) * (*phase - at as f32)) * gain * self.gain[i];
            self.gain[i] *= self.decay;
            *phase += self.step[i];
            if self.attack > 0. && *phase >= CYCLE as f32 {
                *phase -= CYCLE as f32;
            }
        }
        true
    }
}
