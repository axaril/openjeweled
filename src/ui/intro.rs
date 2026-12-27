//! What plays in the main menu when the program starts: the gems spiral in out of the dark and
//! collapse into a star, which bursts. They fly from it to their places, the name comes after them,
//! and the menu rises from below. A click or a key ends it.

use super::{Places, Shown, When};
use crate::{
    Frame,
    game::Game,
    graphics::Rehearsing,
    sim::COLORS,
    window::{
        input::{Pointer, read_pointer},
        layout::{CELL, DESIGN, Orientation, at, visible_if, z},
    },
};
use bevy::{
    prelude::*,
    render::{
        Render, RenderApp, RenderSystems,
        render_resource::{CachedPipelineState, PipelineCache},
    },
    shader::ShaderCacheError,
};
use std::{
    f32::consts::{FRAC_PI_2, TAU},
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

/// When the star bursts, in seconds.
const BURST: f32 = 1.05;
/// When everything is in its place.
const END: f32 = 2.5;
/// How long the gems take to fly from the star to their places.
const FLIGHT: f32 = 0.7;
/// When the name and the menu follow, after the burst, and how long they take.
const NAME_AFTER: f32 = 0.1;
const NAME_TAKES: f32 = 0.6;
const MENU_AFTER: f32 = 0.35;
const MENU_TAKES: f32 = 0.7;
/// How much later the bottom of the menu comes than its top.
const MENU_SPREAD: f32 = 0.35;
/// How far the menu rises, which is from below any window.
const RISE: f32 = 1300.0;

/// How far from the middle the gems come from, and where they circle it.
const START: f32 = 780.0;
const CIRCLE: f32 = 250.0;
/// How far they go around it, in turns, and how often each turns about itself meanwhile.
const ROUNDS: f32 = 1.35;
const SPINS: f32 = 3.0;

/// How much of the backdrop is hidden while the gems gather.
const DARKNESS: f32 = 0.7;

/// The shaders are compiled at the start, and nothing is drawn with one that is not ready. It
/// begins after so many frames in which all were, but does not wait forever.
const READY_FRAMES: u32 = 3;
const PATIENCE: f32 = 6.0;
/// The most time that a frame counts for, so that a slow one skips nothing.
pub(super) const LONGEST_FRAME: f32 = 0.04;

/// How far it is.
#[derive(Resource, Default)]
pub struct Intro {
    /// Seconds since the program started, until all is ready.
    waited: f32,
    ready_frames: u32,
    /// Seconds since it began.
    age: Option<f32>,
}

/// An instant of it, for the effects and the sound. The place is in design space.
#[derive(Message, Clone, Copy, PartialEq, Debug)]
pub enum Cue {
    /// The gems come in.
    Gather(Vec2),
    /// The star bursts.
    Burst(Vec2),
}

impl Intro {
    /// One that is over.
    pub fn over() -> Self {
        Self {
            age: Some(END),
            ..default()
        }
    }

    pub fn is_over(&self) -> bool {
        self.age.is_some_and(|age| age >= END)
    }

    /// Go a little further. Returns the cue that this comes to, if any.
    fn advance(&mut self, is_ready: bool, dt: f32) -> Option<fn(Vec2) -> Cue> {
        let Some(age) = &mut self.age else {
            self.waited += dt;
            self.ready_frames = if is_ready { self.ready_frames + 1 } else { 0 };
            if self.ready_frames < READY_FRAMES && self.waited < PATIENCE {
                return None;
            }
            self.age = Some(0.0);
            return Some(Cue::Gather);
        };
        let before = *age;
        *age = (before + dt.min(LONGEST_FRAME)).min(END);
        (before < BURST && *age >= BURST).then_some(Cue::Burst as fn(Vec2) -> Cue)
    }

    /// How far it is with something that starts at `from` and takes `length`, from 0 to 1.
    fn part(&self, from: f32, length: f32) -> f32 {
        ((self.age.unwrap_or(0.0) - from) / length).clamp(0.0, 1.0)
    }

    /// The angle that the gems are ahead of where they would be without it.
    pub(super) fn spin(&self) -> f32 {
        -SPINS * TAU * (1.0 - ease_out(self.part(0.0, END)))
    }

    /// Where a gem is, compared with the middle of its row, and how large. `home` is where it belongs.
    fn gem(&self, index: usize, home: Vec2) -> (Vec2, f32) {
        if self.age.is_none() {
            return (home, 1.0);
        }
        let flown = self.part(BURST, FLIGHT);
        if flown > 0.0 {
            return (home * overshoot(flown), 0.35 + 0.65 * ease_out(flown));
        }
        let x = self.part(0.0, BURST);
        // Circles for a while, then falls into the middle.
        let near = START + (CIRCLE - START) * ease_out((x / 0.75).min(1.0));
        let fallen = ((x - 0.68) / 0.32).max(0.0).powi(3);
        let angle = index as f32 / COLORS as f32 * TAU + ROUNDS * TAU * x.powf(1.4);
        let size = (0.3 + 1.4 * x).min(1.0) * (1.0 - 0.65 * fallen);
        (Vec2::from_angle(angle) * near * (1.0 - fallen), size)
    }
}

/// Slows down towards the end.
pub(super) fn ease_out(x: f32) -> f32 {
    1.0 - (1.0 - x).powi(3)
}

/// The same, but goes a little too far first.
fn overshoot(x: f32) -> f32 {
    const MORE: f32 = 1.4;
    let left = x - 1.0;
    1.0 + (MORE + 1.0) * left.powi(3) + MORE * left.powi(2)
}

/// A gem of the main menu. The numbers are its place in the row, counted from the left, the middle
/// of the row, and where it belongs from there, in design space.
#[derive(Component)]
pub(super) struct Flying {
    pub index: usize,
    pub middle: Vec2,
    pub home: Vec2,
}

/// The name of the game.
#[derive(Component)]
pub(super) struct Name;

/// A part of the menu, which rises to this height in the world, after so many seconds.
#[derive(Component)]
struct Rising {
    to: f32,
    after: f32,
}

/// Hides everything until it begins, and then some of the backdrop.
#[derive(Component)]
struct Curtain;

/// How many shaders are still being compiled. Shared with the render world, which counts them.
#[derive(Resource, Clone)]
pub struct Unready(Arc<AtomicUsize>);

impl Unready {
    pub fn is_none(&self) -> bool {
        self.0.load(Ordering::Relaxed) == 0
    }
}

/// For systems that must wait until it is over.
pub(super) fn is_over(intro: Res<Intro>) -> bool {
    intro.is_over()
}

pub(super) fn plugin(app: &mut App) {
    let unready = Unready(Arc::new(AtomicUsize::new(usize::MAX)));
    if let Some(render_app) = app.get_sub_app_mut(RenderApp) {
        render_app
            .insert_resource(unready.clone())
            .add_systems(Render, count_unready.in_set(RenderSystems::Cleanup));
    }
    app.insert_resource(unready)
        .init_resource::<Intro>()
        .add_message::<Cue>()
        .add_systems(Startup, setup)
        .add_systems(PostStartup, find_menu)
        .add_systems(
            Update,
            (
                advance
                    .run_if(not(is_over))
                    .in_set(Frame::Read)
                    .after(read_pointer),
                (arrange, end_rehearsal)
                    .run_if(resource_changed::<Intro>)
                    .in_set(Frame::Draw),
            ),
        );
}

fn count_unready(cache: Res<PipelineCache>, unready: Res<Unready>) {
    let is_unready = |state: &CachedPipelineState| {
        matches!(
            state,
            CachedPipelineState::Queued
                | CachedPipelineState::Creating(_)
                | CachedPipelineState::Err(
                    ShaderCacheError::ShaderNotLoaded(_)
                        | ShaderCacheError::ShaderImportNotYetAvailable
                )
        )
    };
    let (mut all, mut count) = (0, 0);
    for pipeline in cache.pipelines() {
        all += 1;
        count += usize::from(is_unready(&pipeline.state));
    }
    // At first none have been asked for.
    let count = if all == 0 { usize::MAX } else { count };
    unready.0.store(count, Ordering::Relaxed);
}

fn setup(mut commands: Commands) {
    commands.spawn((
        Curtain,
        // Large enough for windows of any shape.
        Sprite::from_color(Color::BLACK, DESIGN * 5.0),
        at(DESIGN / 2.0, z::CURTAIN),
        Visibility::Hidden,
    ));
}

/// Note where the parts of the menu belong: all of the main menu but the gems and the name.
fn find_menu(
    mut commands: Commands,
    parts: Query<(Entity, &Shown, &Transform), (Without<Flying>, Without<Name>)>,
) {
    for (entity, shown, transform) in &parts {
        if shown.when != When::Title {
            continue;
        }
        let to = transform.translation.y;
        let menu = Places::of(shown.on).title_menu();
        let (top, bottom) = (menu.middle(0), menu.middle(menu.per_column - 1));
        let below = (at(top, 0.0).translation.y - to) / (bottom.y - top.y);
        // The buttons come one by one.
        let after = MENU_SPREAD * below;
        commands.entity(entity).insert(Rising { to, after });
    }
}

fn advance(
    game: Res<Game>,
    time: Res<Time<Real>>,
    unready: Res<Unready>,
    orientation: Res<Orientation>,
    keys: Res<ButtonInput<KeyCode>>,
    mut pointer: ResMut<Pointer>,
    mut intro: ResMut<Intro>,
    mut cues: MessageWriter<Cue>,
) {
    let is_skipped = pointer.just_pressed || keys.get_just_pressed().next().is_some();
    if is_skipped || !game.is_at_title() {
        // The click has done its work, but a key may also choose from the menu.
        pointer.just_pressed = false;
        *intro = Intro::over();
        return;
    }
    if let Some(cue) = intro.advance(unready.is_none(), time.delta_secs()) {
        cues.write(cue(Places::of(*orientation).title_gems()));
    }
}

/// Hide what was only drawn to have its shaders compiled, before the curtain opens.
fn end_rehearsal(intro: Res<Intro>, mut rehearsing: Query<&mut Visibility, With<Rehearsing>>) {
    if intro.age.is_some() {
        for mut visibility in &mut rehearsing {
            visibility.set_if_neq(Visibility::Hidden);
        }
    }
}

/// Put everything where it is at this moment.
fn arrange(
    intro: Res<Intro>,
    curtain: Single<(&mut Sprite, &mut Transform, &mut Visibility), With<Curtain>>,
    mut gems: Query<(&Flying, &mut Transform), Without<Curtain>>,
    mut names: Query<
        (&mut TextColor, &mut Transform),
        (With<Name>, Without<Curtain>, Without<Flying>),
    >,
    mut menu: Query<(&Rising, &mut Transform), (Without<Curtain>, Without<Flying>, Without<Name>)>,
) {
    let (mut sprite, mut place, mut visibility) = curtain.into_inner();
    let has_begun = intro.age.is_some();
    // Until then everything is in its place behind the curtain, as only what is in view has its shaders
    // compiled.
    let (darkness, depth) = if has_begun {
        let gathered = intro.part(0.0, BURST);
        let gone = ease_out(intro.part(BURST, 0.5));
        let darkness = (1.0 - (1.0 - DARKNESS) * gathered) * (1.0 - gone);
        (darkness, z::PANEL + 0.1)
    } else {
        (1.0, z::CURTAIN)
    };
    sprite.color.set_alpha(darkness);
    place.translation.z = depth;
    visibility.set_if_neq(visible_if(darkness > 0.0));

    for (gem, mut transform) in &mut gems {
        let (from_middle, size) = intro.gem(gem.index, gem.home);
        let place = at(gem.middle + from_middle, transform.translation.z);
        let size = size * CELL / 2.0;
        *transform = place.with_scale(Vec3::new(size, size, 1.0));
    }
    for (mut color, mut transform) in &mut names {
        let x = if has_begun {
            intro.part(BURST + NAME_AFTER, NAME_TAKES)
        } else {
            1.0
        };
        color.0.set_alpha((x * FRAC_PI_2).sin());
        let size = 0.4 + 0.6 * overshoot(x);
        transform.scale = Vec3::new(size, size, 1.0);
    }
    for (part, mut transform) in &mut menu {
        let x = if has_begun {
            intro.part(BURST + MENU_AFTER + part.after, MENU_TAKES)
        } else {
            1.0
        };
        transform.translation.y = part.to - RISE * (1.0 - ease_out(x));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_begins_when_ready_and_ends_with_everything_in_place() {
        let mut intro = Intro::default();
        let home = Vec2::new(300.0, 0.0);
        let dt = 1.0 / 60.0;
        for _ in 0..30 {
            assert!(intro.advance(false, dt).is_none());
        }
        let mut cues = Vec::new();
        let mut last = home;
        for _ in 0..(END / dt) as u32 + 10 {
            let had_begun = intro.age.is_some();
            cues.extend(intro.advance(true, dt).map(|cue| cue(Vec2::ZERO)));
            let (place, size) = intro.gem(0, home);
            assert!(size > 0.0);
            // Fast, but never from one place to another at once.
            assert!(!had_begun || place.distance(last) < 90.0);
            last = place;
        }
        assert_eq!(cues, [Cue::Gather(Vec2::ZERO), Cue::Burst(Vec2::ZERO)]);
        assert!(intro.is_over());
        assert_eq!((intro.gem(0, home), intro.spin()), ((home, 1.0), 0.0));
        const { assert!(BURST + MENU_AFTER + MENU_SPREAD + MENU_TAKES <= END + 1e-4) };
    }

    #[test]
    fn it_does_not_wait_forever() {
        let mut intro = Intro::default();
        for _ in 0..PATIENCE as u32 + 1 {
            intro.advance(false, 1.0);
        }
        assert!(intro.age.is_some());
    }
}
