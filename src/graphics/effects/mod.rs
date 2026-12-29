//! Short-lived decoration: shards, score popups, compliments and explosions. `stage` spawns
//! them in answer to [`SimEvent`]s, from what `art` has made at the start; `motion` moves them and
//! takes them away.
//!
//! `specials` draws special gems being made and going off, and `screen` changes the whole picture.

mod art;
mod motion;
mod screen;
mod specials;
mod stage;

use crate::{
    Frame,
    game::{Game, Perform, SimEvent},
    graphics::board,
    sim::{COMPLIMENT_TIERS, Event, Match},
    ui::Cue,
};
use bevy::prelude::*;
use motion::Fading;
use screen::{dim, portal, tape, warp};
use stage::Stage;

/// The compliments by tier, the best last. `sim/compliments.rs` says what earns them, and
/// `sound/mod.rs` has a choir for each.
const COMPLIMENTS: [&str; COMPLIMENT_TIERS] = [
    "Good!",
    "Excellent!",
    "Awesome!",
    "Spectacular!",
    "Extraordinary!",
    "Unbelievable!",
];

/// The colour of what has to do with gold.
pub const GOLDEN: Color = Color::srgb(1.0, 0.84, 0.36);

pub fn plugin(app: &mut App) {
    app.add_plugins((specials::plugin, screen::plugin))
        .add_systems(Startup, (art::load, dim::setup))
        .add_systems(
            Update,
            (
                (
                    spawn,
                    clear,
                    follow,
                    motion::systems().run_if(|game: Res<Game>| !game.is_stopped()),
                    warp::bend,
                )
                    .chain(),
                tape::play,
                portal::show,
                dim::dim,
            )
                .in_set(Frame::Draw),
        );
}

fn spawn(
    mut stage: Stage,
    mut events: MessageReader<SimEvent>,
    mut cues: MessageReader<Cue>,
    compliments: Query<Entity, With<Compliment>>,
) {
    for cue in cues.read() {
        match *cue {
            Cue::Gather(at) => stage.gather(at),
            Cue::Burst(at) => stage.burst(at),
        }
    }
    let events: Vec<&Event> = events.read().map(|SimEvent(event)| event).collect();
    let is_struck = |event: &&&Event| matches!(event, Event::Struck(_));
    let struck = events.iter().filter(is_struck).count();
    for (i, event) in events.iter().enumerate() {
        match event {
            Event::Matched(m) => stage.show_match(m, bonus_for(m, &events[i..])),
            Event::Exploded(e) => stage.show_explosion(e),
            Event::Leapt(leap) => stage.leap(leap, false),
            Event::Struck(gem) => stage.zap(gem, struck),
            Event::Praised { tier, .. } => stage.show_compliment(*tier, &compliments),
            Event::LevelDone => stage.show_level_end(&compliments),
            Event::NoMoves => stage.announce("No more moves", 1.8),
            Event::BankEmpty => stage.announce("Bank empty", 1.8),
            Event::Shuffled => stage.announce("No more moves\nNew gems!", 2.5),
            Event::BlazingSpeed => stage.announce("Blazing Speed!", 1.8),
            Event::Started => stage.announce("Go!", 1.2),
            Event::TimeUp => stage.announce("Time's up!", 1.8),
            Event::MultiplierRaised { multiplier } => {
                stage.show_multiplier(*multiplier, reward_in(&events));
            }
            Event::BoardGilded { from, .. } => stage.show_gilding(*from),
            Event::HandSettled {
                rank,
                points,
                has_skull,
                ..
            } => stage.show_hand(*rank, *points, *has_skull),
            Event::CoinLanded { is_clover } => {
                stage.announce_above(if *is_clover { "Safe!" } else { "Game over" }, 1.6);
            }
            // `ui/modes/poker.rs` spins it.
            Event::CoinFlipped => {}
            // Shown with the points of its match.
            Event::SpeedBonus { .. } => {}
            // `graphics/board/tiles.rs` turns them.
            Event::Flipped { .. } => {}
            Event::Landed
            | Event::SwapRejected { .. }
            | Event::MoveFinished { .. }
            | Event::GameOver => {}
        }
    }
}

/// The speed bonus that a match has earned, or 0. It is reported after the match, on the same tick.
fn bonus_for(m: &Match, later: &[&Event]) -> u32 {
    let bonus = later.iter().find_map(|event| match event {
        Event::SpeedBonus { at, points, .. } if *at == m.origin => Some(*points),
        _ => None,
    });
    bonus.unwrap_or(0)
}

/// The time that a board of gold has earned along with a multiplier, in ticks, or 0.
fn reward_in(events: &[&Event]) -> u32 {
    let reward = events.iter().find_map(|event| match event {
        Event::BoardGilded { reward, .. } => Some(*reward),
        _ => None,
    });
    reward.unwrap_or(0)
}

/// The text of a compliment. A better one takes its place.
#[derive(Component)]
struct Compliment;

/// Goes where the gem with this id goes. Stays where it is once the gem is gone.
#[derive(Component)]
struct Following(u32);

fn follow(game: Res<Game>, mut effects: Query<(&Following, &mut Transform)>) {
    for (Following(id), mut transform) in &mut effects {
        if let Some(middle) = board::middle_of(&game, *id) {
            transform.translation = middle.extend(transform.translation.z);
        }
    }
}

/// Take the effects away when another board is shown, where they would be out of place.
fn clear(
    mut commands: Commands,
    game: Res<Game>,
    mut actions: MessageReader<Perform>,
    mut was_replaying: Local<bool>,
    effects: Query<Entity, With<Fading>>,
) {
    let is_new = actions.read().any(|Perform(action)| action.changes_scene());
    let is_replaying = game.is_replaying();
    if is_new || is_replaying != *was_replaying {
        for effect in &effects {
            commands.entity(effect).despawn();
        }
    }
    *was_replaying = is_replaying;
}
