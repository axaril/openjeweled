//! Plays sounds in answer to [`SimEvent`]s and to what the player does. Like drawing, it only
//! reads the simulation. `recipes` says how each sound is made, and `synth`
//! makes it.

mod music;
mod recipes;
mod scores;
mod synth;

use crate::{
    Frame,
    game::{Action, Game, SimEvent},
    sim::{Event, MoveId, Pos, SpecialKind, TOP_STREAK},
};
use bevy::{
    audio::{AudioSource, Volume},
    prelude::*,
    tasks::ComputeTaskPool,
};

/// Sounds that may play at once. More would only be noise, and could distort.
const MAX_VOICES: usize = 16;
/// The least time between two starts of the same sound, in seconds.
const MIN_GAP: f32 = 0.05;
/// How far sounds that repeat a lot vary in speed, and so in pitch.
const VARIATION: f32 = 0.05;
/// The last seconds of a game against the clock can be heard.
const COUNTDOWN: u32 = 5;
/// How long the fire of blazing speed takes to fade in or out, in seconds.
const BLAZE_FADE: f32 = 0.4;

/// How many match sounds there are. Each is higher than the one before.
const MATCHES: u32 = 6;
/// The same for when the multiplier goes up.
const MULTIPLIERS: u32 = 4;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Sound {
    Select,
    Swap,
    Reject,
    /// A match, by how deep it is in its chain.
    Match(u32),
    /// Five in a line.
    Five,
    MakeFlame,
    MakeLightning,
    /// A flame gem and a lightning gem going off.
    Blast,
    Zap,
    /// A hypercube going off, and its lightning as it leaps to another gem.
    Jolt,
    Arc,
    /// The gems hit by any of them.
    Shatter,
    /// Gems landing on each other.
    Land,
    /// The choir for a compliment, by its tier.
    Praise(usize),
    LevelUp,
    Shuffle,
    Button,
    Hint,
    /// A speed bonus, by how many came before it. Each is higher and quicker than the last.
    Speed(u32),
    /// Blazing speed begins, and goes on. The latter is played in a loop.
    Ignite,
    Blaze,
    /// Tiles turn in alchemy blitz: to lead, or some of them to gold.
    Flip(bool),
    /// The multiplier goes up, in alchemy blitz because the whole board is gold, by how often it did before. Each is higher and
    /// quicker than the last.
    MultiplierUp(u32),
    /// The way from one scene to another.
    Warp,
}

/// Each sound and how loud it is at its loudest.
const LOUDNESS: [(Sound, f32); 46] = [
    (Sound::Select, 0.032),
    (Sound::Swap, 0.036),
    (Sound::Reject, 0.067),
    (Sound::Match(0), 0.075),
    (Sound::Match(1), 0.08),
    (Sound::Match(2), 0.08),
    (Sound::Match(3), 0.08),
    (Sound::Match(4), 0.08),
    (Sound::Match(5), 0.08),
    (Sound::Five, 0.114),
    (Sound::MakeFlame, 0.07),
    (Sound::MakeLightning, 0.09),
    (Sound::Blast, 0.09),
    (Sound::Zap, 0.18),
    (Sound::Jolt, 0.14),
    (Sound::Arc, 0.075),
    (Sound::Shatter, 0.125),
    (Sound::Land, 0.032),
    (Sound::Praise(0), 0.11),
    (Sound::Praise(1), 0.13),
    (Sound::Praise(2), 0.13),
    (Sound::Praise(3), 0.14),
    (Sound::Praise(4), 0.14),
    (Sound::Praise(5), 0.14),
    (Sound::LevelUp, 0.16),
    (Sound::Shuffle, 0.12),
    (Sound::Button, 0.05),
    (Sound::Hint, 0.09),
    (Sound::Speed(0), 0.07),
    (Sound::Speed(1), 0.07),
    (Sound::Speed(2), 0.07),
    (Sound::Speed(3), 0.07),
    (Sound::Speed(4), 0.07),
    (Sound::Speed(5), 0.07),
    (Sound::Speed(6), 0.07),
    (Sound::Speed(7), 0.07),
    (Sound::Speed(8), 0.07),
    (Sound::Ignite, 0.16),
    (Sound::Blaze, 0.06),
    (Sound::Flip(false), 0.045),
    (Sound::Flip(true), 0.055),
    // Much of the first is a rumble, so it has to be louder for the rest to be heard as well.
    (Sound::MultiplierUp(0), 0.22),
    (Sound::MultiplierUp(1), 0.16),
    (Sound::MultiplierUp(2), 0.16),
    (Sound::MultiplierUp(3), 0.16),
    (Sound::Warp, 0.1),
];

/// Whether the player has turned the sound off.
#[derive(Resource, Default)]
pub struct Muted(pub bool);

/// A sound that is ready to play.
struct Clip {
    sound: Sound,
    source: Handle<AudioSource>,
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
    level: Option<u32>,
    seconds_left: Option<u32>,
}

impl Seen {
    fn new(game: &Game) -> Self {
        Self {
            replaying: game.is_replaying(),
            next_move: game.visible_sim().next_move_id(),
            selected: game.selected,
            hint: game.hint.is_some(),
            // The title's placeholder board must not count as level one when loading a save.
            level: if game.is_at_title() {
                None
            } else {
                game.level()
            },
            seconds_left: game.seconds_left(),
        }
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Muted>()
        .add_plugins(music::plugin)
        .add_systems(Startup, load)
        .add_systems(
            Update,
            (toggle_mute, play, blaze).chain().in_set(Frame::Draw),
        );
}

fn load(mut commands: Commands, mut sources: ResMut<Assets<AudioSource>>) {
    // The game cannot start before they are all made, so share the work between the cores.
    let made = ComputeTaskPool::get().scope(|scope| {
        for (sound, loudness) in LOUDNESS {
            scope.spawn(async move { source(sound, loudness) });
        }
    });
    let clips = LOUDNESS
        .iter()
        .zip(made)
        .map(|(&(sound, _), source)| Clip {
            sound,
            source: sources.add(source),
            started: f32::NEG_INFINITY,
        })
        .collect();
    commands.insert_resource(Clips(clips));
}

fn source(sound: Sound, loudness: f32) -> AudioSource {
    AudioSource {
        bytes: synth::wav(&recipes::channels(sound, loudness)).into(),
    }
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

    let mut wanted = changes(before, now);
    wanted.extend(event_sounds(events.read().map(|e| &e.0)));
    for &action in actions.read() {
        wanted.extend(is_click(action, &game).then_some(Sound::Button));
        wanted.extend(action.changes_scene().then_some(Sound::Warp));
    }

    let mut free = MAX_VOICES.saturating_sub(voices.iter().len());
    for sound in wanted {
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
            1.0 + VARIATION * ((*count as f32 * 0.618_034).fract() * 2.0 - 1.0)
        } else {
            1.0
        };
        // The buttons are not a part of the replay.
        let speed = if sound == Sound::Button {
            speed
        } else {
            speed * game.speed()
        };
        debug!("{sound:?} at speed {speed:.2}");
        commands.spawn((
            AudioPlayer::new(clip.source.clone()),
            PlaybackSettings {
                muted: muted.0,
                ..PlaybackSettings::DESPAWN.with_speed(speed)
            },
        ));
    }
}

/// The fire that is heard during blazing speed, and how loud it is at the moment, from 0 to 1.
#[derive(Component)]
struct Blaze(f32);

/// Fade the fire in when blazing speed begins, and out when it ends or the game is stopped.
fn blaze(
    mut commands: Commands,
    game: Res<Game>,
    muted: Res<Muted>,
    time: Res<Time>,
    clips: Res<Clips>,
    mut fires: Query<(Entity, &mut Blaze, Option<&mut AudioSink>)>,
) {
    let burns = game.visible_sim().is_blazing() && !game.is_stopped() && !game.is_at_title();
    if burns && fires.is_empty() {
        let Some(clip) = clips.0.iter().find(|clip| clip.sound == Sound::Blaze) else {
            return;
        };
        commands.spawn((
            Blaze(0.0),
            AudioPlayer::new(clip.source.clone()),
            PlaybackSettings {
                muted: muted.0,
                ..PlaybackSettings::LOOP.with_volume(Volume::SILENT)
            },
        ));
    }
    let step = time.delta_secs() / BLAZE_FADE;
    for (entity, mut fire, sink) in &mut fires {
        fire.0 = (fire.0 + if burns { step } else { -step }).clamp(0.0, 1.0);
        if fire.0 == 0.0 && !burns {
            commands.entity(entity).despawn();
        } else if let Some(mut sink) = sink {
            sink.set_volume(Volume::Linear(fire.0));
        }
    }
}

/// The sounds for what the simulation does not report as events.
fn changes(before: Seen, now: Seen) -> Vec<Sound> {
    let mut sounds = Vec::new();
    // A replay has its own count of moves, so do not compare across its start or end.
    if now.replaying == before.replaying && now.next_move > before.next_move {
        sounds.push(Sound::Swap);
    }
    if now.selected.is_some() && now.selected != before.selected {
        sounds.push(Sound::Select);
    }
    if now.hint && !before.hint {
        sounds.push(Sound::Hint);
    }
    if let (Some(level), Some(old)) = (now.level, before.level)
        && level > old
    {
        sounds.push(Sound::LevelUp);
    }
    if let (Some(left), Some(old)) = (now.seconds_left, before.seconds_left)
        // Nor the clock.
        && now.replaying == before.replaying
        && left < old
        && (1..=COUNTDOWN).contains(&left)
    {
        sounds.push(Sound::Button);
    }
    sounds
}

fn event_sounds<'a>(events: impl Iterator<Item = &'a Event>) -> Vec<Sound> {
    let mut sounds = Vec::new();
    // Of matches made at the same moment, only the one deepest in its chain is heard.
    let mut deepest: Option<u32> = None;
    let mut has_landed = false;
    // The same for tiles that turn: gold rather than lead.
    let mut flipped: Option<bool> = None;
    for event in events {
        match event {
            Event::Matched(m) => {
                deepest = deepest.max(Some(m.cause.depth));
                for earned in &m.specials {
                    sounds.extend_from_slice(match earned.kind {
                        SpecialKind::Flame => &[Sound::MakeFlame],
                        SpecialKind::Lightning => &[Sound::MakeLightning],
                        SpecialKind::Hypercube => &[Sound::Five],
                        SpecialKind::Supernova => &[Sound::MakeFlame, Sound::MakeLightning],
                    });
                }
            }
            Event::Exploded(e) => {
                sounds.extend_from_slice(match e.kind {
                    SpecialKind::Flame => &[Sound::Blast],
                    SpecialKind::Lightning => &[Sound::Zap],
                    SpecialKind::Hypercube => &[Sound::Jolt],
                    SpecialKind::Supernova => &[Sound::Blast, Sound::Zap],
                });
                // The others take a while to break anything.
                if e.kind == SpecialKind::Flame {
                    sounds.push(Sound::Shatter);
                }
            }
            Event::Leapt(_) => sounds.push(Sound::Arc),
            Event::Struck(_) => sounds.push(Sound::Shatter),
            Event::Landed => has_landed = true,
            Event::SwapRejected { .. } => sounds.push(Sound::Reject),
            Event::Praised { tier, .. } => sounds.push(Sound::Praise(*tier)),
            Event::Shuffled | Event::NoMoves | Event::BankEmpty => sounds.push(Sound::Shuffle),
            // The music marks GO and time up in both timed modes.
            Event::Started | Event::TimeUp => {}
            Event::SpeedBonus { streak, .. } => sounds.push(speed_sound(*streak)),
            Event::BlazingSpeed => sounds.push(Sound::Ignite),
            Event::Flipped { makes_gold, .. } => flipped = flipped.max(Some(*makes_gold)),
            Event::MultiplierRaised { multiplier } => sounds.push(multiplier_sound(*multiplier)),
            // The multiplier goes up with it.
            Event::BoardGilded { .. } => {}
            Event::HandSettled {
                rank,
                has_skull,
                skulls,
                ..
            } => {
                // The higher the hand, the higher the sound.
                sounds.push(if *has_skull {
                    Sound::Reject
                } else {
                    speed_sound(*rank as u32 + 1)
                });
                if *skulls < 0 {
                    sounds.push(Sound::MakeLightning);
                } else if *skulls > 0 {
                    sounds.push(Sound::Zap);
                }
            }
            Event::CoinFlipped => sounds.push(Sound::Shuffle),
            Event::CoinLanded { is_clover: true } => sounds.push(Sound::LevelUp),
            Event::CoinLanded { is_clover: false } => sounds.push(Sound::Blast),
            Event::LevelDone | Event::MoveFinished { .. } | Event::GameOver => {}
        }
    }
    sounds.extend(deepest.map(match_sound));
    sounds.extend(flipped.map(Sound::Flip));
    // Last, as it matters least when too many play at once.
    sounds.extend(has_landed.then_some(Sound::Land));
    sounds
}

/// Higher for each match in a chain, up to the last.
fn match_sound(depth: u32) -> Sound {
    Sound::Match(depth.min(MATCHES - 1))
}

/// Higher and quicker for each match in a streak, as long as the bonus grows.
fn speed_sound(streak: u32) -> Sound {
    Sound::Speed(streak.clamp(1, TOP_STREAK) - 1)
}

/// Higher and quicker each time the multiplier goes up, up to the last. The first makes it two.
fn multiplier_sound(multiplier: u32) -> Sound {
    Sound::MultiplierUp(multiplier.clamp(2, MULTIPLIERS + 1) - 2)
}

/// Whether to vary the pitch. Not for anything with a tune.
fn varies(sound: Sound) -> bool {
    matches!(
        sound,
        Sound::Swap
            | Sound::Blast
            | Sound::Zap
            | Sound::Jolt
            | Sound::Arc
            | Sound::Shatter
            | Sound::Land
            | Sound::Flip(_)
    )
}

/// Whether an action sounds like a button. A hint has a sound of its own.
fn is_click(action: Action, game: &Game) -> bool {
    match action {
        Action::Replay => game.is_replaying(),
        Action::SkipReplay | Action::OpenMenu | Action::Resume => true,
        Action::Choose(_) | Action::CancelChoice | Action::StartOver(_) => true,
        Action::Play(_) | Action::NewGame | Action::MainMenu | Action::Queue(_) => true,
        Action::ToggleSettings | Action::Change(_) | Action::Erase | Action::Unfold(_) => true,
        // Not if they were ignored.
        Action::ToggleDebug => game.is_debugging() || game.is_playing(),
        Action::Prepare(_) => game.is_playing(),
        Action::Hint | Action::NextLevel | Action::Quit => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::COMPLIMENT_TIERS;
    use bevy::audio::Decodable;

    /// Bevy panics on a sound it cannot decode, but only once it is played.
    #[test]
    fn every_sound_can_be_played() {
        for (sound, loudness) in LOUDNESS {
            let samples: Vec<f32> = source(sound, loudness).decoder().collect();
            let loudest = samples.iter().fold(0.0_f32, |max, s| max.max(s.abs()));
            // At 1 it would be cut off.
            assert!((0.05..0.99).contains(&loudest), "{sound:?}: {loudest}");
            if sound == Sound::Blaze {
                // It has no end.
                continue;
            }
            let length = samples.len() / recipes::channels(sound, loudness).len();
            assert!((1_000..150_000).contains(&length), "{sound:?}");
            // An abrupt end clicks.
            assert!(samples.last().unwrap().abs() < 0.01, "{sound:?}");
        }
    }

    /// Not a check: saves the sounds as files, to listen to them outside the game.
    /// `cargo test save_sounds -- --ignored`
    #[test]
    #[ignore]
    fn save_sounds() {
        std::fs::create_dir_all("target/sounds").unwrap();
        for (sound, loudness) in LOUDNESS {
            let name = format!("{sound:?}").replace(['(', ')'], "");
            let bytes = source(sound, loudness).bytes;
            std::fs::write(format!("target/sounds/{name}.wav"), bytes).unwrap();
        }
    }

    fn is_made(sound: Sound) -> bool {
        LOUDNESS.iter().any(|(other, ..)| *other == sound)
    }

    #[test]
    fn chains_climb_and_then_stay() {
        for depth in 1..MATCHES {
            assert_ne!(match_sound(depth), match_sound(depth - 1));
        }
        assert_eq!(match_sound(100), match_sound(MATCHES - 1));
        assert!((0..MATCHES).all(|depth| is_made(match_sound(depth))));
    }

    #[test]
    fn speed_bonuses_climb_and_then_stay() {
        let sounds: Vec<Sound> = (1..=TOP_STREAK).map(speed_sound).collect();
        assert!(sounds.windows(2).all(|pair| pair[0] != pair[1]));
        assert!(sounds.into_iter().all(is_made));
        assert_eq!(speed_sound(100), speed_sound(TOP_STREAK));
    }

    #[test]
    fn multipliers_climb_and_then_stay() {
        let sounds: Vec<Sound> = (2..2 + MULTIPLIERS).map(multiplier_sound).collect();
        assert!(sounds.windows(2).all(|pair| pair[0] != pair[1]));
        assert!(sounds.into_iter().all(is_made));
        assert_eq!(multiplier_sound(100), multiplier_sound(MULTIPLIERS + 1));
    }

    /// A step where the loop starts over would click.
    #[test]
    fn the_fire_loops_without_a_seam() {
        for side in recipes::channels(Sound::Blaze, 0.06) {
            let step = |pair: &[f32]| (pair[1] - pair[0]).abs();
            let largest = side.windows(2).map(step).fold(0.0, f32::max);
            assert!(step(&[*side.last().unwrap(), side[0]]) <= largest);
        }
    }

    #[test]
    fn every_compliment_has_a_choir() {
        assert!((0..COMPLIMENT_TIERS).map(Sound::Praise).all(is_made));
    }

    #[test]
    fn timed_games_do_not_play_the_level_up_sound_at_go() {
        assert!(!event_sounds([Event::Started].iter()).contains(&Sound::LevelUp));
    }

    #[test]
    fn loading_classic_does_not_sound_like_a_level_up() {
        let title = Seen::new(&Game::at_title(1));
        let loaded = Seen {
            level: Some(4),
            ..title
        };
        assert!(changes(title, loaded).is_empty());

        let next = Seen {
            level: Some(5),
            ..loaded
        };
        assert_eq!(changes(loaded, next), [Sound::LevelUp]);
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
        assert_eq!(changes(live, swapped), [Sound::Swap]);
    }

    #[test]
    fn the_last_seconds_tick_in_a_replay_but_not_as_it_starts_or_ends() {
        let at = |replaying, left| Seen {
            replaying,
            seconds_left: Some(left),
            ..default()
        };
        assert_eq!(changes(at(true, 6), at(true, 5)), [Sound::Button]);
        assert!(changes(at(false, 6), at(true, 5)).is_empty());
        assert!(changes(at(true, 6), at(false, 5)).is_empty());
    }
}
