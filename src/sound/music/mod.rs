//! The Speed score shared by both timed games. One streaming source keeps all twenty
//! channels on the same sample clock. The game supplies only the remaining time and
//! the request to play the ending. Cascades can stop the clock without stopping a bar.

mod instruments;
mod score;
#[cfg(test)]
mod tests;

use super::{Muted, synth, toggle_mute};
use crate::{
    Frame,
    game::{Game, Transition},
    sim::{Sim, seconds},
};
use bevy::{
    audio::{AddAudioSource, ChannelCount, Decodable, SampleRate, Source, Volume},
    prelude::*,
};
use instruments::{Bank, Voice};
use std::{
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
    time::Duration,
};
use synth::RATE;

const INTRO: u8 = 12;
const LOOP: u8 = 14;
const ENDING: u8 = 22;
const RESULTS: u8 = 23;
/// Leave room for matches and announcements even with all four panic channels.
const GAIN: f32 = 0.6;
const PANIC_FROM: f32 = 17.;
const PANIC_FULL: f32 = 5.;
/// Separate from zero ticks, when Blazing Speed can still be running.
const TIME_UP: u32 = u32::MAX;

pub(super) fn plugin(app: &mut App) {
    app.add_audio_source::<Music>()
        .add_systems(Update, play.after(toggle_mute).in_set(Frame::Draw));
}

#[derive(Asset, TypePath)]
struct Music {
    bank: Arc<Bank>,
    remaining: Arc<AtomicU32>,
}

fn clock(sim: &Sim) -> Option<u32> {
    let ticks = sim.time_left()?;
    if sim.is_starting() {
        return None;
    }
    Some(if sim.accepts_moves() { ticks } else { TIME_UP })
}

fn play(
    mut commands: Commands,
    game: Res<Game>,
    transition: Res<Transition>,
    muted: Res<Muted>,
    bank: Local<Arc<Bank>>,
    mut sources: ResMut<Assets<Music>>,
    mut players: Query<(Entity, &AudioPlayer<Music>, Option<&mut AudioSink>)>,
) {
    // A replay borrows the board. Keep playing the live game's music and mix.
    if game.is_replaying() {
        return;
    }
    let clock = clock(game.visible_sim());
    for (entity, player, sink) in &mut players {
        let Some(ticks) = clock else {
            commands.entity(entity).despawn();
            continue;
        };
        if let Some(music) = sources.get(&player.0) {
            music.remaining.store(ticks, Ordering::Relaxed);
        }
        if let Some(mut sink) = sink {
            if transition.is_closing() {
                sink.set_volume(Volume::Linear(1. - transition.amount()));
            }
            if game.is_stopped() != sink.is_paused() {
                sink.toggle_playback();
            }
        }
    }
    if let Some(ticks) = clock
        && players.is_empty()
        && !transition.is_closing()
    {
        let handle = sources.add(Music {
            bank: bank.clone(),
            remaining: Arc::new(AtomicU32::new(ticks)),
        });
        commands.spawn((
            AudioPlayer(handle),
            PlaybackSettings {
                muted: muted.0,
                paused: game.is_stopped(),
                ..PlaybackSettings::ONCE
            },
        ));
    }
}

/// Approximate the Speed volume curve in music.xml over the final minute.
/// Earning more time in Alchemy retraces it.
fn panic_gain(ticks: u32) -> f32 {
    let x = ((PANIC_FROM - seconds(ticks)) / (PANIC_FROM - PANIC_FULL)).clamp(0., 1.);
    x * x * (3. - 2. * x)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Position {
    order: u8,
    row: u8,
}

impl Position {
    fn start(ticks: u32) -> Self {
        // Skip the 30.72-second intro on a short save so the panic tracks are
        // available for the whole crescendo.
        let order = if ticks == TIME_UP {
            ENDING
        } else if seconds(ticks) < 30.72 + PANIC_FROM {
            LOOP
        } else {
            INTRO
        };
        Self { order, row: 0 }
    }

    /// Speed's Break cue uses rows 1 and 5 instead of 0 and 4.
    fn can_break(self) -> bool {
        matches!(self.row, 1 | 5) || (self.row >= 8 && self.row.is_multiple_of(4))
    }

    /// Six tracker ticks per row at 125 BPM. The ending slows down at row 4
    /// and the results loop doubles the ticks per row. Keep the fractional sample.
    fn quarter_samples(self) -> u32 {
        let tempo = if self.order < ENDING || (self.order == ENDING && self.row < 4) {
            125
        } else {
            112
        };
        let ticks = if self.order >= RESULTS { 12 } else { 6 };
        RATE * 10 * ticks / tempo
    }

    fn advance(&mut self) {
        self.row += 1;
        if self.row == 128 || (self.order == ENDING && self.row == 86) {
            self.row = 0;
            self.order = match self.order {
                20 => LOOP,
                25 => RESULTS,
                _ => self.order + 1,
            };
        }
    }
}

struct Player {
    bank: Arc<Bank>,
    remaining: Arc<AtomicU32>,
    next: Position,
    quarter_samples_left: u32,
    voices: Vec<Voice>,
    panic: f32,
    target: f32,
    // A dotted eighth of cross-channel echo.
    echo: Vec<[f32; 2]>,
    cursor: usize,
    right: Option<f32>,
}

impl Decodable for Music {
    type Decoder = Player;

    fn decoder(&self) -> Player {
        let ticks = self.remaining.load(Ordering::Relaxed);
        Player {
            bank: self.bank.clone(),
            remaining: self.remaining.clone(),
            next: Position::start(ticks),
            quarter_samples_left: 0,
            voices: Vec::with_capacity(48),
            panic: panic_gain(ticks),
            target: panic_gain(ticks),
            echo: vec![[0.; 2]; (RATE * 36 / 100) as usize],
            cursor: 0,
            right: None,
        }
    }
}

impl Player {
    fn begin_row(&mut self) {
        let ticks = self.remaining.load(Ordering::Relaxed);
        if ticks == TIME_UP && self.next.order < ENDING && self.next.can_break() {
            self.voices.iter_mut().for_each(Voice::release);
            self.next = Position::start(TIME_UP);
        }
        if ticks != TIME_UP {
            self.target = panic_gain(ticks);
        }
        let Position { order, row } = self.next;
        let length = self.next.quarter_samples();
        for &(channel, notes) in score::ORDERS[(order - INTRO) as usize] {
            let index = notes.partition_point(|note| note.0 < row);
            if let Some(&(at, instrument, pitch, rows, level)) = notes.get(index)
                && at == row
            {
                let frames = length * u32::from(rows) / 4;
                self.voices
                    .push(self.bank.play(channel, instrument, pitch, frames, level));
            }
        }
        self.quarter_samples_left += length;
        self.next.advance();
    }

    fn frame(&mut self) -> [f32; 2] {
        if self.quarter_samples_left < 4 {
            self.begin_row();
        }
        self.quarter_samples_left -= 4;
        // Smooth a sudden jump in the clock when a board turns to gold.
        self.panic += (self.target - self.panic) * 0.0002;
        let mut out = [0.; 2];
        self.voices.retain_mut(|v| v.mix(&mut out, self.panic));
        let [left, right] = self.echo[self.cursor];
        out[0] += right * 0.23;
        out[1] += left * 0.23;
        self.echo[self.cursor] = out;
        self.cursor = (self.cursor + 1) % self.echo.len();
        out.map(|sample| sample * GAIN)
    }
}

impl Iterator for Player {
    type Item = f32;

    fn next(&mut self) -> Option<Self::Item> {
        if let Some(right) = self.right.take() {
            return Some(right);
        }
        let [left, right] = self.frame();
        self.right = Some(right);
        Some(left)
    }
}

impl Source for Player {
    fn current_span_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> ChannelCount {
        ChannelCount::new(2).unwrap()
    }

    fn sample_rate(&self) -> SampleRate {
        SampleRate::new(RATE).unwrap()
    }

    fn total_duration(&self) -> Option<Duration> {
        None
    }
}
