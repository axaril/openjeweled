//! How the dialogs over the game come and go: they rise from below and sink back the same way, while the game behind them darkens and clears up again.

use super::{
    Places, Shown, When, debug,
    intro::{LONGEST_FRAME, ease_out},
    show_and_hide,
};
use crate::{
    Frame,
    game::{Game, Transition},
    window::layout::{DESIGN, Orientation, at, z},
};
use bevy::prelude::*;

/// How long a dialog takes to come and to go, in seconds.
const OPEN: f32 = 0.4;
const CLOSE: f32 = 0.25;
/// How far it rises, which is from below any window.
const RISE: f32 = 1700.0;
/// How dark the game is behind it.
const DARKNESS: f32 = 0.55;

/// The dialogs, and the panel of each. That of debug mode is left out of release builds.
pub(super) fn dialogs(places: &Places) -> impl Iterator<Item = (When, Rect)> {
    [
        (When::Menu, places.menu().area),
        (When::Over, places.result().area),
        (
            When::Debug,
            Rect::from_center_size(places.middle, debug::size()),
        ),
    ]
    .into_iter()
    .filter(|(when, _)| cfg!(debug_assertions) || *when != When::Debug)
}

/// How far each dialog is on screen, from 0 to 1. See [`index`] for the order.
#[derive(Resource, Default)]
pub(super) struct Dialogs([f32; 3]);

impl Dialogs {
    /// How far this is on screen. None if it is not a dialog.
    pub(super) fn progress(&self, when: When) -> Option<f32> {
        Some(self.0[index(when)?])
    }
}

/// The place of a dialog in [`Dialogs`].
fn index(when: When) -> Option<usize> {
    match when {
        When::Menu => Some(0),
        When::Over => Some(1),
        When::Debug => Some(2),
        _ => None,
    }
}

/// How far a dialog is after `dt` more seconds.
fn advance(progress: f32, is_open: bool, dt: f32) -> f32 {
    let change = if is_open { dt / OPEN } else { -dt / CLOSE };
    (progress + change).clamp(0.0, 1.0)
}

/// How far below its place a dialog is.
fn depth(progress: f32) -> f32 {
    RISE * (1.0 - ease_out(progress))
}

/// Darkens the game behind a dialog.
#[derive(Component)]
struct Dimmer;

/// A part of a dialog, which belongs at this height in the world.
#[derive(Component)]
struct Part(f32);

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Dialogs>()
        .add_systems(Startup, spawn_dimmers)
        .add_systems(PostStartup, find_parts)
        .add_systems(
            Update,
            (
                come_and_go,
                arrange.run_if(resource_changed::<Dialogs>),
                show_and_hide,
            )
                .chain()
                .in_set(Frame::Draw),
        );
}

fn spawn_dimmers(mut commands: Commands) {
    for on in Orientation::ALL {
        let places = Places::of(on);
        for (when, _) in dialogs(&places) {
            commands.spawn((
                when.on(on),
                Dimmer,
                // Large enough to dim windows of any shape.
                Sprite::from_color(Color::BLACK.with_alpha(0.0), DESIGN * 5.0),
                at(places.middle, z::DIALOG),
            ));
        }
    }
}

/// Note where everything on the dialogs belongs.
fn find_parts(mut commands: Commands, parts: Query<(Entity, &Shown, &Transform), Without<Dimmer>>) {
    for (entity, shown, transform) in &parts {
        if index(shown.when).is_some() {
            let home = transform.translation.y;
            commands.entity(entity).insert(Part(home));
        }
    }
}

fn come_and_go(
    game: Res<Game>,
    transition: Res<Transition>,
    time: Res<Time<Real>>,
    mut dialogs: ResMut<Dialogs>,
) {
    let dt = time.delta_secs().min(LONGEST_FRAME);
    for when in [When::Menu, When::Over, When::Debug] {
        let Some(now) = dialogs.progress(when) else {
            continue;
        };
        let is_open = when.holds(&game);
        // It does not follow into the next scene.
        let next = if !is_open && transition.is_covering() {
            0.0
        } else {
            advance(now, is_open, dt)
        };
        if next != now
            && let Some(index) = index(when)
        {
            dialogs.0[index] = next;
        }
    }
}

fn arrange(
    dialogs: Res<Dialogs>,
    mut dimmers: Query<(&Shown, &mut Sprite), With<Dimmer>>,
    mut parts: Query<(&Shown, &Part, &mut Transform)>,
) {
    for (shown, mut sprite) in &mut dimmers {
        let progress = dialogs.progress(shown.when).unwrap_or(0.0);
        sprite.color.set_alpha(DARKNESS * progress);
    }
    for (shown, Part(home), mut transform) in &mut parts {
        let progress = dialogs.progress(shown.when).unwrap_or(0.0);
        transform.translation.y = home - depth(progress);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dialog_ends_in_its_place_and_goes_back_out_of_sight() {
        let dt = 1.0 / 60.0;
        let mut progress = 0.0;
        assert_eq!(depth(progress), RISE);
        for is_open in [true, false] {
            let mut before = depth(progress);
            for _ in 0..(OPEN / dt) as u32 + 2 {
                progress = advance(progress, is_open, dt);
                let now = depth(progress);
                assert!(if is_open {
                    now <= before
                } else {
                    now >= before
                });
                before = now;
            }
            assert_eq!(before, if is_open { 0.0 } else { RISE });
        }
    }

    /// From below the window in both orientations, also on a tall phone.
    #[test]
    fn a_dialog_starts_below_the_window() {
        for on in Orientation::ALL {
            let places = Places::of(on);
            for (when, area) in dialogs(&places) {
                assert!(index(when).is_some());
                assert!(area.min.y + RISE > places.middle.y + 1170.0);
            }
        }
    }
}
