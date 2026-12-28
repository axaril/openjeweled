//! How the dialogs over the game come and go: they rise from below and sink back the same way, while the game behind them darkens and clears up again.

use super::{
    Places,
    kit::{
        LONGEST_FRAME,
        accordion::{Shift, Unfolds},
        ease_out,
    },
    shown::{Shown, When, show_and_hide},
};
use crate::{
    Frame,
    game::{Game, Transition},
    sim::Variant,
    window::layout::{DESIGN, at, z},
};
use bevy::{ecs::schedule::common_conditions::any_match_filter, prelude::*};

/// How long a dialog takes to come and to go, in seconds.
const OPEN: f32 = 0.4;
const CLOSE: f32 = 0.25;
/// How far it rises, which is from below any window.
const RISE: f32 = 2000.0;
/// How dark the game is behind it.
const DARKNESS: f32 = 0.55;

/// Those that are not about one way to play. Release builds never open that of debug mode.
const GENERAL: [When; 4] = [When::Menu, When::Over, When::Settings, When::Debug];

/// All of them. Each way to play has the question whether to go on with a saved game.
fn dialogs() -> impl Iterator<Item = When> {
    GENERAL
        .into_iter()
        .chain(Variant::ALL.into_iter().map(When::Choice))
}

/// How far each dialog is on screen, from 0 to 1, in the order of [`dialogs`].
#[derive(Resource, Default)]
pub(super) struct Dialogs([f32; GENERAL.len() + Variant::ALL.len()]);

impl Dialogs {
    /// How far this is on screen. None if it is not a dialog.
    pub(super) fn progress(&self, when: When) -> Option<f32> {
        Some(self.0[index(when)?])
    }
}

/// The place of a dialog in [`Dialogs`]. Whatever the result is like, it is the same dialog.
fn index(when: When) -> Option<usize> {
    let when = match when {
        When::Result { .. } => When::Over,
        other => other,
    };
    dialogs().position(|dialog| dialog == when)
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
                arrange.run_if(
                    resource_changed::<Dialogs>.or_else(any_match_filter::<Changed<Shift>>),
                ),
                show_and_hide,
            )
                .chain()
                .after(Unfolds)
                .in_set(Frame::Draw),
        );
}

fn spawn_dimmers(mut commands: Commands) {
    for (on, places) in Places::all() {
        for when in dialogs() {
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
    for when in self::dialogs() {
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
    mut parts: Query<(&Shown, &Part, Option<&Shift>, &mut Transform)>,
) {
    for (shown, mut sprite) in &mut dimmers {
        let progress = dialogs.progress(shown.when).unwrap_or(0.0);
        sprite.color.set_alpha(DARKNESS * progress);
    }
    for (shown, Part(home), shift, mut transform) in &mut parts {
        let progress = dialogs.progress(shown.when).unwrap_or(0.0);
        transform.translation.y = home - depth(progress) - shift.map_or(0.0, |shift| shift.down);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Section;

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
        for (_, places) in Places::all() {
            let debug = crate::ui::debug::area(&places);
            let areas = [
                places.menu().area,
                places.result_area(true, Some(Section::Leaderboard), Variant::Classic),
                places.settings().area,
                places.choice().area,
                debug,
            ];
            assert_eq!(areas.len(), GENERAL.len() + 1);
            for area in areas {
                assert!(area.min.y + RISE > places.middle.y + 1170.0);
            }
        }
    }
}
