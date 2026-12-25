//! Short-lived decoration: shards, score popups, compliments and explosions. `stage` spawns
//! them in answer to [`SimEvent`]s, from what `art` has made at the start; `motion` moves them and
//! takes them away.
//!
//! `blast` draws an explosion, and `warp` bends the picture around it. `ignite` draws the making of
//! a flame gem, `charge` that of a lightning gem, `unfold` that of a hypercube, and `strike` a lightning gem going off. `chain`
//! and `flare` draw a hypercube going off. `dim` darkens the rest meanwhile. `tape` makes a replay
//! look like an old video tape, and `portal` leads from one scene to another.

mod art;
mod blast;
mod burst;
mod chain;
mod charge;
mod dim;
mod flare;
mod ignite;
mod motion;
mod portal;
mod stage;
mod strike;
mod tape;
mod unfold;
mod warp;

use crate::{
    Frame, board,
    game::{Game, Perform, SimEvent},
    sim::{COMPLIMENT_TIERS, Event, Match},
    ui::Cue,
};
use bevy::prelude::*;
use motion::Fading;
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

/// The colour of what has to do with speed.
pub const FIERY: Color = Color::srgb(1.0, 0.62, 0.16);
/// The colour of what has to do with gold.
pub const GOLDEN: Color = Color::srgb(1.0, 0.84, 0.36);

pub fn plugin(app: &mut App) {
    app.add_plugins((
        burst::plugin,
        blast::plugin,
        ignite::plugin,
        charge::plugin,
        unfold::plugin,
        flare::plugin,
        strike::plugin,
        chain::plugin,
        warp::plugin,
        tape::plugin,
        portal::plugin,
    ))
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
    for (i, event) in events.iter().enumerate() {
        match event {
            Event::Matched(m) => stage.show_match(m, bonus_for(m, &events[i..])),
            Event::Exploded(e) => stage.show_explosion(e),
            Event::Leapt(leap) => stage.leap(leap, false),
            Event::Struck(gem) => stage.zap(gem),
            Event::Praised { tier, .. } => stage.show_compliment(*tier, &compliments),
            Event::NoMoves => stage.announce("No more moves", 1.8),
            Event::Shuffled => stage.announce("No more moves\nNew gems!", 2.5),
            Event::BlazingSpeed => stage.announce("Blazing Speed!", 1.8),
            Event::TimeUp => stage.announce("Time's up!", 1.8),
            Event::BoardGilded {
                from,
                multiplier,
                reward,
            } => stage.show_gilding(*from, *multiplier, *reward),
            // Shown with the points of its match.
            Event::SpeedBonus { .. } => {}
            // `board/tiles.rs` turns them.
            Event::Flipped { .. } => {}
            Event::Landed | Event::SwapRejected | Event::MoveFinished { .. } | Event::GameOver => {}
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
