//! Plays sounds in answer to [`SimEvent`]s and to what the player does. Like drawing, it only
//! reads the simulation. The files are by Kenney; see `sounds/LICENSE.txt`.

use crate::{
    Frame,
    game::{Action, Game, SimEvent},
    replay::AWESOME_POINTS,
    sim::{Event, MoveId, Pos, SpecialKind, level_for},
};
use bevy::{
    audio::{AudioSource, Volume},
    prelude::*,
};

/// Sounds that may play at once. More would only be noise, and could distort.
const MAX_VOICES: usize = 16;
/// The least time between two starts of the same sound, in seconds.
const MIN_GAP: f32 = 0.05;
/// Points a move needs for the grander jingle.
const GRAND_POINTS: u32 = 2 * AWESOME_POINTS;
/// How far sounds that repeat a lot vary in speed, and so in pitch.
const VARIATION: f32 = 0.05;

/// Speed of the match sound at the start of a chain. The recording is rather shrill.
const MATCH_SPEED: f32 = 0.6;
/// The match sound climbs this scale, in semitones, as a chain goes on, and stays at the top.
const SCALE: [f32; 9] = [0.0, 2.0, 4.0, 7.0, 9.0, 12.0, 14.0, 16.0, 19.0];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Sound {
    Select,
    Swap,
    Reject,
    Match,
    /// Five in a line.
    Five,
    MakeFlame,
    MakeLightning,
    /// The sharp and the deep part of an explosion.
    Blast,
    Boom,
    /// The same for a lightning strike.
    Zap,
    Thud,
    Praise,
    GrandPraise,
    LevelUp,
    Shuffle,
    Button,
    Hint,
}

macro_rules! file {
    ($name:literal) => {
        include_bytes!(concat!("../sounds/", $name, ".ogg"))
    };
}

/// Each sound, its file and its volume. The volumes even out how loud the recordings are.
const FILES: [(Sound, &[u8], f32); 17] = [
    (Sound::Select, file!("pluck_001"), 0.33),
    (Sound::Swap, file!("open_001"), 0.15),
    (Sound::Reject, file!("bong_001"), 0.33),
    (Sound::Match, file!("glass_001"), 0.45),
    (Sound::Five, file!("confirmation_002"), 0.26),
    (Sound::MakeFlame, file!("maximize_005"), 0.18),
    (Sound::MakeLightning, file!("forceField_002"), 0.16),
    (Sound::Blast, file!("explosionCrunch_000"), 0.5),
    (Sound::Boom, file!("lowFrequency_explosion_001"), 0.45),
    (Sound::Zap, file!("laserLarge_002"), 0.36),
    (Sound::Thud, file!("impactMetal_001"), 0.35),
    (Sound::Praise, file!("jingles_STEEL09"), 0.42),
    (Sound::GrandPraise, file!("jingles_STEEL03"), 0.42),
    (Sound::LevelUp, file!("jingles_STEEL12"), 0.42),
    (Sound::Shuffle, file!("minimize_005"), 0.2),
    (Sound::Button, file!("toggle_001"), 0.18),
    (Sound::Hint, file!("question_002"), 0.14),
];

/// Whether the player has turned the sound off.
#[derive(Resource, Default)]
pub struct Muted(pub bool);

/// A sound that is ready to play.
struct Clip {
    sound: Sound,
    source: Handle<AudioSource>,
    volume: f32,
    /// When it last started, in seconds.
    started: f32,
}

#[derive(Resource)]
struct Clips(Vec<Clip>);

/// What was true a frame ago, to notice what has changed.
#[derive(Default, Clone, Copy)]
struct Seen {
    replaying: bool,
    next_move: MoveId,
    selected: Option<Pos>,
    hint: bool,
    level: u32,
}

impl Seen {
    fn new(game: &Game) -> Self {
        Self {
            replaying: game.is_replaying(),
            next_move: game.visible_sim().next_move_id(),
            selected: game.selected,
            hint: game.hint.is_some(),
            level: level_for(game.score()),
        }
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Muted>()
        .add_systems(Startup, load)
        .add_systems(Update, (toggle_mute, play).chain().in_set(Frame::Draw));
}

fn load(mut commands: Commands, mut sources: ResMut<Assets<AudioSource>>) {
    let clips = FILES.map(|(sound, bytes, volume)| Clip {
        sound,
        source: sources.add(AudioSource {
            bytes: bytes.into(),
        }),
        volume,
        started: f32::NEG_INFINITY,
    });
    commands.insert_resource(Clips(clips.into()));
}

/// `M` turns the sound off and on, including what is playing.
fn toggle_mute(
    keys: Res<ButtonInput<KeyCode>>,
    mut muted: ResMut<Muted>,
    mut playing: Query<&mut AudioSink>,
) {
    if !keys.just_pressed(KeyCode::KeyM) {
        return;
    }
    muted.0 = !muted.0;
    for mut sink in &mut playing {
        if muted.0 {
            sink.mute();
        } else {
            sink.unmute();
        }
    }
}

fn play(
    mut commands: Commands,
    game: Res<Game>,
    muted: Res<Muted>,
    time: Res<Time>,
    mut clips: ResMut<Clips>,
    mut events: MessageReader<SimEvent>,
    mut actions: MessageReader<Action>,
    mut seen: Local<Option<Seen>>,
    mut count: Local<u32>,
    voices: Query<(), With<AudioPlayer>>,
) {
    let now = Seen::new(&game);
    let before = seen.replace(now).unwrap_or(now);

    // Each with its speed.
    let mut wanted = changes(before, now);
    wanted.extend(event_sounds(events.read().map(|e| &e.0)));
    wanted.extend(
        actions
            .read()
            .filter(|&&action| is_click(action, &game))
            .map(|_| (Sound::Button, 1.0)),
    );

    let mut free = MAX_VOICES.saturating_sub(voices.iter().len());
    for (sound, speed) in wanted {
        let Some(clip) = clips.0.iter_mut().find(|clip| clip.sound == sound) else {
            continue;
        };
        if free == 0 || time.elapsed_secs() - clip.started < MIN_GAP {
            continue;
        }
        free -= 1;
        clip.started = time.elapsed_secs();
        *count = count.wrapping_add(1) % 10_000;
        let speed = if varies(sound) {
            // Well spread, and needs no RNG.
            speed * (1.0 + VARIATION * ((*count as f32 * 0.618_034).fract() * 2.0 - 1.0))
        } else {
            speed
        };
        debug!("{sound:?} at speed {speed:.2}");
        commands.spawn((
            AudioPlayer::new(clip.source.clone()),
            PlaybackSettings {
                muted: muted.0,
                ..PlaybackSettings::DESPAWN
                    .with_volume(Volume::Linear(clip.volume))
                    .with_speed(speed)
            },
        ));
    }
}

/// The sounds for what the simulation does not report as events.
fn changes(before: Seen, now: Seen) -> Vec<(Sound, f32)> {
    let mut sounds = Vec::new();
    // A replay has its own count of moves, so do not compare across its start or end.
    if now.replaying == before.replaying && now.next_move > before.next_move {
        sounds.push((Sound::Swap, 1.0));
    }
    if now.selected.is_some() && now.selected != before.selected {
        sounds.push((Sound::Select, 1.0));
    }
    if now.hint && !before.hint {
        sounds.push((Sound::Hint, 1.0));
    }
    if now.level > before.level {
        sounds.push((Sound::LevelUp, 1.0));
    }
    sounds
}

fn event_sounds<'a>(events: impl Iterator<Item = &'a Event>) -> Vec<(Sound, f32)> {
    let mut sounds = Vec::new();
    // Of matches made at the same moment, only the one deepest in its chain is heard.
    let mut deepest: Option<u32> = None;
    for event in events {
        match event {
            Event::Matched(m) => {
                deepest = deepest.max(Some(m.cause.depth));
                sounds.extend(m.special.map(|kind| {
                    let sound = match kind {
                        SpecialKind::Flame => Sound::MakeFlame,
                        SpecialKind::Lightning => Sound::MakeLightning,
                        SpecialKind::Hypercube => Sound::Five,
                    };
                    (sound, 1.0)
                }));
            }
            Event::Exploded(e) => sounds.extend(match e.kind {
                SpecialKind::Lightning => [(Sound::Zap, 1.0), (Sound::Thud, 1.0)],
                _ => [(Sound::Blast, 1.0), (Sound::Boom, 1.0)],
            }),
            Event::SwapRejected => sounds.push((Sound::Reject, 1.0)),
            Event::MoveFinished { points, .. } if *points >= GRAND_POINTS => {
                sounds.push((Sound::GrandPraise, 1.0));
            }
            Event::MoveFinished { points, .. } if *points >= AWESOME_POINTS => {
                sounds.push((Sound::Praise, 1.0));
            }
            Event::MoveFinished { .. } => {}
            Event::Shuffled => sounds.push((Sound::Shuffle, 1.0)),
            _ => {}
        }
    }
    sounds.extend(deepest.map(|depth| (Sound::Match, match_speed(depth))));
    sounds
}

/// Higher for each match in a chain.
fn match_speed(depth: u32) -> f32 {
    let step = SCALE[(depth as usize).min(SCALE.len() - 1)];
    MATCH_SPEED * (step / 12.0).exp2()
}

/// Whether to vary the pitch. Not for anything with a tune.
fn varies(sound: Sound) -> bool {
    matches!(
        sound,
        Sound::Swap | Sound::Blast | Sound::Boom | Sound::Zap | Sound::Thud
    )
}

/// Whether an action sounds like a button. A hint has a sound of its own.
fn is_click(action: Action, game: &Game) -> bool {
    match action {
        Action::Replay => game.is_replaying(),
        Action::SkipReplay | Action::OpenMenu | Action::Resume | Action::NewGame => true,
        Action::Hint | Action::ToggleDebug | Action::Prepare(_) | Action::Quit => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::audio::Decodable;

    /// Bevy panics on a file it cannot decode, but only once it is played.
    #[test]
    fn every_file_decodes() {
        for (sound, bytes, _) in FILES {
            let source = AudioSource {
                bytes: bytes.into(),
            };
            let loudest = source.decoder().fold(0.0_f32, |max, s| max.max(s.abs()));
            assert!(loudest > 0.1, "{sound:?} is silent");
        }
    }

    #[test]
    fn chains_climb_and_then_stay() {
        for depth in 1..SCALE.len() as u32 {
            assert!(match_speed(depth) > match_speed(depth - 1));
        }
        assert_eq!(match_speed(100), match_speed(SCALE.len() as u32 - 1));
    }

    #[test]
    fn replays_do_not_sound_like_swaps() {
        let live = Seen {
            next_move: 9,
            ..default()
        };
        let replay = Seen {
            replaying: true,
            next_move: 8,
            ..default()
        };
        assert!(changes(replay, live).is_empty());
        let swapped = Seen {
            next_move: 10,
            ..live
        };
        assert_eq!(changes(live, swapped), [(Sound::Swap, 1.0)]);
    }
}
