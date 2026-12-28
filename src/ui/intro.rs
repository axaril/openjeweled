//! What plays in the main menu when the program starts: the gems spiral in out of the dark and
//! collapse into a star, which bursts. The name comes out of it, and the menu
//! rises from below. A click or a key ends it.

use super::{
    Places,
    kit::{LONGEST_FRAME, ease_out, overshoot},
    name::{Name, NameMaterial},
    shown::{Shown, When},
};
use crate::{
    Frame,
    game::Game,
    graphics::{
        Rehearsing,
        gem::{self, GemMaterial},
        rehearsal,
    },
    sim::COLORS,
    window::{
        input::{Pointer, read_pointer},
        layout::{CELL, DESIGN, MainCamera, Orientation, at, visible_if, z},
    },
};
use bevy::{
    camera::CameraOutputMode,
    mesh::MeshTag,
    prelude::*,
    render::{
        Render, RenderApp, RenderSystems,
        render_resource::{
            BlendComponent, BlendFactor, BlendOperation, BlendState, CachedPipelineState,
            PipelineCache,
        },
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
const SPINS: f32 = 2.4;
/// How much nearer each gem is than the one before, so that they pass in the same order.
const GEM_DEPTH: f32 = 0.01;

/// How much of the backdrop is hidden while the gems gather.
const DARKNESS: f32 = 0.7;

/// The shaders are compiled at the start, and nothing is drawn with one that is not ready. It
/// begins after so many frames in which all were, but does not wait forever.
const READY_FRAMES: u32 = 3;
const PATIENCE: f32 = 6.0;

/// How far it is.
#[derive(Resource, Default)]
pub struct Intro {
    /// Seconds since the program started, until all is ready.
    waited: f32,
    ready_frames: u32,
    /// Seconds since it began.
    age: Option<f32>,
}

/// An instant of it, for the effects. The place is in design space.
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

    /// Whether the gems are there: until the star bursts.
    fn has_gems(&self) -> bool {
        self.age.is_none_or(|age| age < BURST)
    }

    /// Where a gem is, compared with the star, and how large.
    fn gem(&self, index: usize) -> (Vec2, f32) {
        let x = self.part(0.0, BURST);
        // Circles for a while, then falls into the middle.
        let near = START + (CIRCLE - START) * ease_out((x / 0.75).min(1.0));
        let fallen = ((x - 0.68) / 0.32).max(0.0).powi(3);
        let angle = index as f32 / COLORS as f32 * TAU + ROUNDS * TAU * x.powf(1.4);
        let size = (0.3 + 1.4 * x).min(1.0) * (1.0 - 0.65 * fallen);
        (Vec2::from_angle(angle) * near * (1.0 - fallen), size)
    }

    /// How far a gem has turned about itself.
    fn turned(&self, index: usize) -> f32 {
        (index as f32 / COLORS as f32 + SPINS * ease_out(self.part(0.0, BURST))) * TAU
    }
}

/// A gem that comes in, by its number.
#[derive(Component)]
struct Flying(usize);

/// A part of the menu, which rises to this height in the world, after so many seconds.
#[derive(Component)]
struct Rising {
    to: f32,
    after: f32,
}

/// Hides some of the backdrop while the gems gather.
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
                (black_out, arrange, end_rehearsal)
                    .run_if(resource_changed::<Intro>)
                    .in_set(Frame::Draw),
            ),
        );
    #[cfg(target_arch = "wasm32")]
    app.add_systems(
        Update,
        end_loading
            .run_if(resource_changed::<Intro>)
            .in_set(Frame::Draw),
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

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<GemMaterial>>,
) {
    // Not those of the board, which are cut off at its top and lit by its special gems.
    let looks = gem::build(&mut meshes, &mut materials, 1e6);
    // The gems below are gone when the smoothing of edges changes.
    let (mesh, material) = &looks[0];
    commands.spawn(rehearsal(mesh, material, 1.0));
    for (index, (mesh, material)) in looks.into_iter().enumerate() {
        commands.spawn((
            Flying(index),
            Mesh2d(mesh),
            MeshMaterial2d(material),
            gem::pack(0.0, 1.0, 0.0),
            at(DESIGN / 2.0, z::GEMS + GEM_DEPTH * index as f32),
        ));
    }
    commands.spawn((
        Curtain,
        // Large enough for windows of any shape.
        Sprite::from_color(Color::BLACK, DESIGN * 5.0),
        at(DESIGN / 2.0, z::PANEL + 0.1),
        Visibility::Hidden,
    ));
}

/// Note where the parts of the menu belong: all of the main menu but the name.
fn find_menu(mut commands: Commands, parts: Query<(Entity, &Shown, &Transform), Without<Name>>) {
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
        cues.write(cue(Places::of(*orientation).title_name()));
    }
}

/// Everything is drawn from the start, to have its shaders compiled, but the window stays black until it
/// begins. Something black in front would not do: it is not drawn either until its own shader is ready,
/// and others may be sooner. Bevy waits for the one that copies the picture to the window.
fn black_out(intro: Res<Intro>, mut camera: Single<&mut Camera, With<MainCamera>>) {
    camera.output_mode = if intro.age.is_some() {
        CameraOutputMode::default()
    } else {
        // Nothing of the picture, and nothing of what was there.
        let nothing = BlendComponent {
            src_factor: BlendFactor::Zero,
            dst_factor: BlendFactor::Zero,
            operation: BlendOperation::Add,
        };
        let black = BlendState {
            color: nothing,
            alpha: BlendComponent::REPLACE,
        };
        CameraOutputMode::Write {
            blend_state: Some(black),
            clear_color: ClearColorConfig::Default,
        }
    };
}

/// Hide what was only drawn to have its shaders compiled, before anything can be seen.
fn end_rehearsal(intro: Res<Intro>, mut rehearsing: Query<&mut Visibility, With<Rehearsing>>) {
    if intro.age.is_some() {
        for mut visibility in &mut rehearsing {
            visibility.set_if_neq(Visibility::Hidden);
        }
    }
}

/// Remove the loading screen of the page, index.html, which covers the window while it is black.
#[cfg(target_arch = "wasm32")]
fn end_loading(intro: Res<Intro>) {
    if intro.age.is_none() {
        return;
    }
    let screen = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.get_element_by_id("loading"));
    if let Some(screen) = screen {
        screen.remove();
    }
}

/// Put everything where it is at this moment.
fn arrange(
    intro: Res<Intro>,
    curtain: Single<(&mut Sprite, &mut Visibility), With<Curtain>>,
    orientation: Res<Orientation>,
    mut materials: ResMut<Assets<NameMaterial>>,
    mut gems: Query<(&Flying, &mut Transform, &mut MeshTag, &mut Visibility), Without<Curtain>>,
    mut names: Query<
        (&MeshMaterial2d<NameMaterial>, &mut Transform),
        (With<Name>, Without<Curtain>, Without<Flying>),
    >,
    mut menu: Query<(&Rising, &mut Transform), (Without<Curtain>, Without<Flying>, Without<Name>)>,
) {
    let (mut sprite, mut visibility) = curtain.into_inner();
    let has_begun = intro.age.is_some();
    let gathered = intro.part(0.0, BURST);
    let gone = ease_out(intro.part(BURST, 0.5));
    let darkness = (1.0 - (1.0 - DARKNESS) * gathered) * (1.0 - gone);
    sprite.color.set_alpha(darkness);
    visibility.set_if_neq(visible_if(darkness > 0.0));

    let star = Places::of(*orientation).title_name();
    for (&Flying(index), mut transform, mut tag, mut visibility) in &mut gems {
        visibility.set_if_neq(visible_if(intro.has_gems()));
        let (from_star, size) = intro.gem(index);
        let place = at(star + from_star, transform.translation.z);
        let size = size * CELL / 2.0;
        *transform = place.with_scale(Vec3::new(size, size, 1.0));
        tag.set_if_neq(gem::pack(intro.turned(index), 1.0, 0.0));
    }
    // Until it begins the rest is in its place, as only what is in view has its shaders compiled.
    for (material, mut transform) in &mut names {
        let x = if has_begun {
            intro.part(BURST + NAME_AFTER, NAME_TAKES)
        } else {
            1.0
        };
        if let Some(mut material) = materials.get_mut(&material.0) {
            material.set_alpha((x * FRAC_PI_2).sin());
        }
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
        let dt = 1.0 / 60.0;
        for _ in 0..30 {
            assert!(intro.advance(false, dt).is_none());
        }
        let mut cues = Vec::new();
        let (mut last, _) = intro.gem(0);
        for _ in 0..(END / dt) as u32 + 10 {
            let had_begun = intro.age.is_some();
            cues.extend(intro.advance(true, dt).map(|cue| cue(Vec2::ZERO)));
            let (place, size) = intro.gem(0);
            assert!(size > 0.0);
            // Fast, but never from one place to another at once.
            assert!(!had_begun || !intro.has_gems() || place.distance(last) < 90.0);
            last = place;
        }
        assert_eq!(cues, [Cue::Gather(Vec2::ZERO), Cue::Burst(Vec2::ZERO)]);
        assert!(intro.is_over());
        assert!(!intro.has_gems());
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
