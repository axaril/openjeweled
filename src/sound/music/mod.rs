//! One streaming source keeps all twenty channels on the same sample clock.
//! The menu loops on its own. Classic and Speed share an ending and results loop.
//! Poker and Stratamax have short endings of their own, and then silence.

mod classic;
mod instruments;
mod menu;
mod poker;
mod speed;
mod stratamax;
#[cfg(test)]
mod tests;

use super::{Muted, synth, toggle_mute};
use crate::{
    Frame,
    game::{Action, Game, Perform, Transition},
    sim::{Sim, Stage, Variant, seconds},
    ui::Intro,
};
use bevy::{
    audio::{AddAudioSource, ChannelCount, Decodable, SampleRate, Source, Volume},
    prelude::*,
};
use instruments::{Bank, Instrument, Voice};
use std::{
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
    time::Duration,
};
use synth::RATE;

/// Starting row, instrument, MIDI pitch, length in rows and volume out of 64.
/// A `Fade` has no pitch, and may have no length.
type Note = (u8, Instrument, u8, u16, u8);
/// One tracker channel and its notes in row order.
type Part = (u8, &'static [Note]);

/// Where a theme goes when it is over, as in the original.
const SILENCE: u8 = 0;
const MENU: u8 = 4;
const MENU_LOOP: u8 = 5;
const INTRO: u8 = 12;
const LOOP: u8 = 14;
const ENDING: u8 = 22;
const RESULTS: u8 = 23;
const CLASSIC: u8 = 45;
const CLASSIC_LOOP: u8 = 46;
const CLASSIC_JUMP: u8 = 82;
const POKER: u8 = 176;
const POKER_LAST: u8 = 182;
const POKER_ENDING: u8 = 184;
const STRATAMAX: u8 = 188;
const STRATAMAX_LAST: u8 = 195;
const STRATAMAX_ENDING: u8 = 199;
/// Leave room for matches and announcements even with all four panic channels.
const GAIN: f32 = 0.6;
const PANIC_FROM: f32 = 17.;
const PANIC_FULL: f32 = 5.;
/// The two non-clock states shared with the audio thread. Zero ticks still
/// means playing while Blazing Speed runs out.
const UNTIMED: u32 = u32::MAX - 1;
const FINISHED: u32 = u32::MAX;

pub(super) fn plugin(app: &mut App) {
    app.add_audio_source::<Music>()
        .add_systems(Update, play.after(toggle_mute).in_set(Frame::Draw));
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Theme {
    Menu,
    Classic,
    Stratamax,
    Poker,
    Speed,
}

impl Theme {
    fn of(variant: Variant) -> Self {
        match variant {
            Variant::Classic => Self::Classic,
            Variant::Stratamax => Self::Stratamax,
            Variant::Poker => Self::Poker,
            Variant::Blitz | Variant::Alchemy => Self::Speed,
        }
    }

    /// The scores of Poker and Stratamax are quieter than the others.
    fn gain(self) -> f32 {
        GAIN * match self {
            Self::Menu | Self::Classic | Self::Speed => 1.,
            Self::Stratamax => 1.65,
            Self::Poker => 2.05,
        }
    }

    fn ending(self) -> u8 {
        match self {
            Self::Menu | Self::Classic | Self::Speed => ENDING,
            Self::Stratamax => STRATAMAX_ENDING,
            Self::Poker => POKER_ENDING,
        }
    }
}

#[derive(Asset, TypePath)]
struct Music {
    bank: Arc<Bank>,
    theme: Theme,
    remaining: Arc<AtomicU32>,
}

fn clock(sim: &Sim) -> Option<u32> {
    match sim.stage() {
        Stage::Starting => None,
        Stage::Playing | Stage::Interlude => Some(sim.time_left().unwrap_or(UNTIMED)),
        Stage::Ending => Some(FINISHED),
    }
}

fn play(
    mut commands: Commands,
    game: Res<Game>,
    intro: Res<Intro>,
    transition: Res<Transition>,
    muted: Res<Muted>,
    mut performed: MessageReader<Perform>,
    bank: Local<Arc<Bank>>,
    mut sources: ResMut<Assets<Music>>,
    mut players: Query<(Entity, &AudioPlayer<Music>, Option<&mut AudioSink>)>,
) {
    // A replay borrows the board. Keep playing the live game's music and mix.
    if game.is_replaying() {
        return;
    }
    // A new game without a clock can replace another without ever visiting the title.
    let restart = performed.read().any(|p| p.0 == Action::NewGame);
    let menu = game.is_at_title();
    let theme = if menu {
        Theme::Menu
    } else {
        Theme::of(game.variant())
    };
    let clock = if menu {
        // The opening has its own sounds. The theme waits until it ends or is skipped.
        intro.is_over().then_some(UNTIMED)
    } else if restart {
        None
    } else {
        clock(game.visible_sim())
    };
    let mut playing = false;
    for (entity, player, sink) in &mut players {
        let current = sources.get(&player.0).filter(|music| music.theme == theme);
        let (Some(ticks), Some(music)) = (clock, current) else {
            commands.entity(entity).despawn();
            continue;
        };
        playing = true;
        music.remaining.store(ticks, Ordering::Relaxed);
        if let Some(mut sink) = sink {
            if transition.is_leaving_game() || (menu && transition.is_closing()) {
                sink.set_volume(Volume::Linear(1. - transition.amount()));
            }
            if game.is_stopped() != sink.is_paused() {
                sink.toggle_playback();
            }
        }
    }
    if let Some(ticks) = clock
        && !playing
        && !transition.is_closing()
        && !transition.is_covering()
    {
        let handle = sources.add(Music {
            bank: bank.clone(),
            theme,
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
    fn start(theme: Theme, ticks: u32) -> Self {
        let order = match theme {
            Theme::Menu => MENU,
            _ if ticks == FINISHED => theme.ending(),
            Theme::Classic => CLASSIC,
            Theme::Stratamax => STRATAMAX,
            Theme::Poker => POKER,
            // Skip the 30.72-second intro on a short save so the panic tracks are
            // available for the whole crescendo.
            Theme::Speed if seconds(ticks) < 30.72 + PANIC_FROM => LOOP,
            Theme::Speed => INTRO,
        };
        Self { order, row: 0 }
    }

    /// Most themes break every fourth row. Speed substitutes rows 1 and 5 for
    /// 0 and 4. The endings and results never break back to the ending.
    fn can_break(self) -> bool {
        match self.order {
            CLASSIC..=CLASSIC_JUMP | POKER..=POKER_LAST | STRATAMAX..=STRATAMAX_LAST => {
                self.row.is_multiple_of(4)
            }
            INTRO..ENDING => {
                matches!(self.row, 1 | 5) || (self.row >= 8 && self.row.is_multiple_of(4))
            }
            _ => false,
        }
    }

    fn parts(self) -> &'static [Part] {
        match self.order {
            SILENCE => &[],
            STRATAMAX.. => stratamax::ORDERS[(self.order - STRATAMAX) as usize],
            POKER.. => poker::ORDERS[(self.order - POKER) as usize],
            CLASSIC.. => classic::ORDERS[(self.order - CLASSIC) as usize],
            INTRO.. => speed::ORDERS[(self.order - INTRO) as usize],
            _ => menu::ORDERS[(self.order - MENU) as usize],
        }
    }

    fn rows(self) -> u16 {
        match self.order {
            STRATAMAX.. => stratamax::rows(self.order),
            POKER.. => poker::rows(self.order),
            CLASSIC.. => classic::timing(self.order).0,
            ENDING => 86,
            INTRO.. => 128,
            _ => menu::rows(self.order),
        }
    }

    /// The menu uses four ticks per row at 120 BPM. Speed uses six at 125 BPM,
    /// slowing down at row 4 of the ending. The results loop doubles the tick count.
    fn quarter_samples(self) -> u32 {
        // The module player rounds each tick outside Speed down to a whole sample.
        let tracker_row = |tempo, ticks| (RATE * 5 / (2 * tempo)) * ticks * 4;
        match self.order {
            STRATAMAX.. => tracker_row(168, 6),
            POKER.. => tracker_row(105, 8),
            CLASSIC.. => {
                let (_, tempo, ticks) = classic::timing(self.order);
                tracker_row(tempo, ticks)
            }
            RESULTS.. => RATE * 10 * 12 / 112,
            ENDING if self.row >= 4 => RATE * 10 * 6 / 112,
            INTRO.. => RATE * 10 * 6 / 125,
            _ => tracker_row(120, 4),
        }
    }

    fn advance(&mut self) {
        if u16::from(self.row) + 1 == self.rows() {
            self.row = 0;
            self.order = match self.order {
                10 => MENU_LOOP,
                20 => LOOP,
                25 => RESULTS,
                CLASSIC_JUMP => CLASSIC_LOOP,
                POKER_LAST => POKER,
                STRATAMAX_LAST => STRATAMAX,
                SILENCE | POKER_ENDING | STRATAMAX_ENDING => SILENCE,
                _ => self.order + 1,
            };
        } else {
            self.row += 1;
        }
    }
}

struct Player {
    bank: Arc<Bank>,
    theme: Theme,
    gain: f32,
    remaining: Arc<AtomicU32>,
    next: Position,
    quarter_samples_left: u32,
    voices: Vec<Voice>,
    panic: f32,
    target: f32,
    // Cross-channel echo, about a dotted eighth late.
    echo: Vec<[f32; 2]>,
    cursor: usize,
    right: Option<f32>,
}

impl Decodable for Music {
    type Decoder = Player;

    fn decoder(&self) -> Player {
        let ticks = self.remaining.load(Ordering::Relaxed);
        let next = Position::start(self.theme, ticks);
        let echo_frames = match self.theme {
            Theme::Menu => RATE * 3 / 8,
            Theme::Classic | Theme::Speed => RATE * 36 / 100,
            // Two rows of Poker and four of Stratamax.
            Theme::Poker => next.quarter_samples() / 2,
            Theme::Stratamax => next.quarter_samples(),
        };
        Player {
            bank: self.bank.clone(),
            remaining: self.remaining.clone(),
            theme: self.theme,
            gain: self.theme.gain(),
            next,
            quarter_samples_left: 0,
            voices: Vec::with_capacity(48),
            panic: panic_gain(ticks),
            target: panic_gain(ticks),
            echo: vec![[0.; 2]; echo_frames as usize],
            cursor: 0,
            right: None,
        }
    }
}

impl Player {
    fn begin_row(&mut self) {
        let ticks = self.remaining.load(Ordering::Relaxed);
        if ticks == FINISHED && self.next.can_break() {
            self.voices.iter_mut().for_each(Voice::release);
            self.next = Position::start(self.theme, FINISHED);
        }
        if ticks != FINISHED {
            self.target = panic_gain(ticks);
        }
        let Position { order, row } = self.next;
        let length = self.next.quarter_samples();
        for &(channel, notes) in self.next.parts() {
            let index = notes.partition_point(|note| note.0 < row);
            if let Some(&(at, instrument, pitch, rows, level)) = notes.get(index)
                && at == row
            {
                let frames = length * u32::from(rows) / 4;
                if instrument == Instrument::Fade {
                    let held = |voice: &&mut Voice| voice.is_held_on(channel);
                    if let Some(voice) = self.voices.iter_mut().rev().find(held) {
                        voice.fade(level, frames);
                    }
                    continue;
                }
                // The menu and Classic use these same four channels at normal volume.
                let panic = (INTRO..ENDING).contains(&order) && channel >= 17;
                self.voices.push(
                    self.bank
                        .play(channel, instrument, pitch, frames, level, panic),
                );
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
        out.map(|sample| sample * self.gain)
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
