//! A self-playing run that saves screenshots, for checking the game without a person. Only in debug
//! builds for desktop.
//!
//! Set `BEGILDED_DEMO` to an existing folder. It drives the real pointer, so clicks,
//! drags and buttons go through the same code as a player's.
//!
//! Set `BEGILDED_DEMO_PART` to `basics`, `flames`, `lightning`, `nova`, `counts`, `debug`, `multi`, `cube`, `turn`, `title`, `intro`, `warps`, `blitz`, `best`, `speed`, `alchemy`, `stratamax`, `poker`, `saved`, `over`, `level`, `backdrops` or `settings` to run only that part. The parts do not
//! depend on each other, so they can run at the same time.
//!
//! Set `BEGILDED_DEMO_SIZE` to the size of the window, such as `450x900` for portrait.
//!
//! Where nothing is checked or saved for a while, time passes [`HURRY`] times as fast.
//!
//! `script` has the steps, and this carries them out.

mod script;

use crate::{
    Frame,
    game::{Action, Game, Leaderboard, SavedGame},
    graphics::background::Backdrop,
    settings,
    sim::{Event, Sim, Swap, Variant},
    sound::Muted,
    ui::{Intro, Places},
    window::{
        input::{Pointer, read_pointer},
        layout::{Orientation, pos_center},
    },
};
use bevy::{
    prelude::*,
    render::{
        Render, RenderApp, RenderSystems,
        render_resource::{CachedPipelineState, PipelineCache},
        view::screenshot::{Screenshot, save_to_disk},
    },
};
use std::{
    collections::VecDeque,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

/// How fast time passes during long waits, and while playing on until something happens.
const HURRY: f32 = 4.0;
/// The end of a wait is at normal speed, in seconds. Longer than a dialog takes to open, as those do not
/// hurry, and enough for the effects to look in the screenshots as they do in the game.
const UNHURRIED: f32 = 0.75;

/// Where a part of the interface is.
type Spot = fn(&Places) -> Vec2;

enum Step {
    /// In seconds.
    Wait(f32),
    /// Save a screenshot under this name.
    Shot(&'static str),
    Click(Vec2),
    /// Click a part of the interface, wherever it is in this orientation.
    Press(Spot),
    /// Leave the pointer here between gestures.
    PointAt(Spot),
    /// Take the pointer away again.
    PointNowhere,
    /// Change the size of the window.
    Resize(f32, f32),
    /// Fail unless the interface is arranged like this.
    CheckOrientation(Orientation),
    /// Have time pass so many times as fast, for the game and for the waits here.
    Speed(f32),
    /// Show this behind the board.
    Show(Backdrop),
    /// Show the main menu as when the program starts.
    Boot,
    /// Start a classic game, from this seed.
    NewGame(u64),
    /// Pick up a special gem, or put it down.
    ClickSpecial,
    /// Click one gem, then its neighbour.
    ClickSwap,
    /// Make the swap that the hint shows.
    DragHint,
    /// What a key would do.
    Do(Action),
    DragSwap,
    /// Forget the saved games, so that the main menu starts new ones.
    Forget,
    /// Start a game of blitz, from this seed.
    NewBlitz(u64),
    /// The same for alchemy blitz.
    NewAlchemy(u64),
    /// The same for stratamax.
    NewStratamax(u64),
    /// The same for poker.
    NewPoker(u64),
    /// Keep swapping until this holds.
    PlayUntil(fn(&Game) -> bool),
    /// Keep swapping until there is a swap that causes such an event, and make it.
    PlayFor(fn(&Event) -> bool),
    /// The same, but the event may take a while to follow: up to so many ticks.
    PlayForWithin(u32, fn(&Event) -> bool),
    /// Leave the game alone until this holds.
    WaitUntil(fn(&Game) -> bool),
    /// Fail unless this holds.
    Check(&'static str, fn(&Game) -> bool),
    /// Fail if a shader is missing or broken.
    CheckShaders,
    Exit,
}

#[derive(Resource)]
struct Demo {
    folder: PathBuf,
    steps: VecDeque<Step>,
    /// Pointer states still to be played, one per frame.
    pointer: VecDeque<(Vec2, bool)>,
    was_pressed: bool,
    /// Where the pointer is between gestures.
    rest: Option<Vec2>,
    /// Seconds until the next step.
    wait: f32,
    /// As the last [`Step::Speed`] said.
    speed: f32,
}

/// How many pipelines do not work, as when their shader cannot be found or compiled. Bevy only
/// logs it, and draws nothing. Shared with the render world, which counts them.
#[derive(Resource, Clone, Default)]
struct BrokenPipelines(Arc<AtomicUsize>);

fn count_broken(cache: Res<PipelineCache>, broken: Res<BrokenPipelines>) {
    let count = cache
        .pipelines()
        .filter(|pipeline| matches!(pipeline.state, CachedPipelineState::Err(_)))
        .count();
    broken.0.store(count, Ordering::Relaxed);
}

impl Demo {
    /// The next state of the pointer, if a gesture is still under way.
    fn next_pointer(&mut self) -> Option<Pointer> {
        let (position, pressed) = self.pointer.pop_front()?;
        let just_pressed = pressed && !self.was_pressed;
        let just_released = !pressed && self.was_pressed;
        self.was_pressed = pressed;
        Some(Pointer {
            position: Some(position),
            just_pressed,
            pressed,
            just_released,
        })
    }

    fn click(&mut self, p: Vec2) {
        self.pointer.extend([(p, false), (p, true), (p, false)]);
    }

    fn drag(&mut self, swap: Swap) {
        let (from, to) = (pos_center(swap.from), pos_center(swap.to));
        self.pointer.extend([
            (from, true),
            (from.lerp(to, 0.3), true),
            (to, true),
            (to, false),
        ]);
    }

    /// How fast time should pass now, compared with the game itself.
    fn pace(&self) -> f32 {
        let is_playing_on = matches!(
            self.steps.front(),
            Some(Step::PlayUntil(_) | Step::PlayFor(_) | Step::PlayForWithin(..))
        );
        if self.speed == 1.0 && (is_playing_on || self.wait > UNHURRIED) {
            HURRY
        } else {
            self.speed
        }
    }

    /// Make some swap, if there is one, and come back to `step` after a moment.
    fn play_on(&mut self, sim: &Sim, step: Step) {
        if let Some(swap) = sim.suggest_move() {
            self.drag(swap);
        }
        self.wait = 0.5;
        self.steps.push_front(step);
    }
}

pub fn plugin(app: &mut App) {
    let Some(folder) = std::env::var_os("BEGILDED_DEMO") else {
        return;
    };
    let part = std::env::var("BEGILDED_DEMO_PART").ok();
    let steps = script::steps(part.as_deref());
    assert!(steps.len() > 2, "no such part of the demo: {part:?}");
    if let Ok(size) = std::env::var("BEGILDED_DEMO_SIZE") {
        let (width, height) = size
            .split_once('x')
            .and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)))
            .expect("BEGILDED_DEMO_SIZE should look like 450x900");
        let world = app.world_mut();
        for mut window in world.query::<&mut Window>().iter_mut(world) {
            window.resolution.set(width, height);
        }
    }
    settings::start_afresh(app);
    let broken = BrokenPipelines::default();
    app.sub_app_mut(RenderApp)
        .insert_resource(broken.clone())
        .add_systems(Render, count_broken.in_set(RenderSystems::Cleanup));
    app.insert_resource(broken)
        .insert_resource(Game::new(7, Variant::Classic))
        // Only one part wants to see it.
        .insert_resource(Intro::over())
        // Leaves the games and the scores of the player alone.
        .insert_resource(SavedGame::default())
        .insert_resource(Leaderboard::default())
        // Sounds still play, but nobody has to hear them.
        .insert_resource(Muted(true))
        .insert_resource(Demo {
            folder: folder.into(),
            steps,
            pointer: VecDeque::new(),
            was_pressed: false,
            rest: None,
            wait: 0.0,
            speed: 1.0,
        })
        .add_systems(Update, run.in_set(Frame::Read).after(read_pointer));
}

/// How soon an event has to follow a swap to be caused by it at once, in ticks.
const AT_ONCE: u32 = 30;

/// A swap that causes such an event within so many ticks, found by trying them all on a copy.
fn swap_for(sim: &Sim, within: u32, wanted: fn(&Event) -> bool) -> Option<Swap> {
    sim.available_moves().into_iter().find(|&swap| {
        let mut sim = sim.clone();
        sim.swap(swap) && (0..within).any(|_| sim.step().iter().any(wanted))
    })
}

/// Play the gesture under way, or else take the next step.
fn run(
    mut commands: Commands,
    mut demo: ResMut<Demo>,
    mut pointer: ResMut<Pointer>,
    game: Res<Game>,
    time: Res<Time>,
    mut clock: ResMut<Time<Virtual>>,
    broken: Res<BrokenPipelines>,
    intro: Res<Intro>,
    orientation: Res<Orientation>,
    mut window: Single<&mut Window>,
    mut exit: MessageWriter<AppExit>,
) {
    let demo = &mut *demo;
    let next = demo.next_pointer();
    *pointer = next.unwrap_or(Pointer {
        position: demo.rest,
        ..default()
    });
    if next.is_none() {
        demo.wait -= time.delta_secs();
    }
    // The intro runs in real time.
    let pace = if intro.is_over() { demo.pace() } else { 1.0 };
    let speed = game.speed() * pace;
    if clock.relative_speed() != speed {
        clock.set_relative_speed(speed);
    }
    if next.is_some() {
        return;
    }
    if demo.wait > 0.0 {
        return;
    }
    let sim = game.visible_sim();
    let places = Places::of(*orientation);
    let Some(step) = demo.steps.pop_front() else {
        return;
    };
    match step {
        Step::Wait(seconds) => demo.wait = seconds,
        Step::Speed(speed) => demo.speed = speed,
        Step::Show(backdrop) => commands.insert_resource(backdrop),
        Step::Click(p) => demo.click(p),
        Step::Press(spot) => demo.click(spot(&places)),
        Step::PointAt(spot) => demo.rest = Some(spot(&places)),
        Step::PointNowhere => demo.rest = None,
        Step::Resize(width, height) => window.resolution.set(width, height),
        Step::CheckOrientation(expected) => {
            let what = format!("the interface is in {expected:?}");
            report(&what, *orientation == expected, demo, &mut exit);
        }
        Step::Boot => {
            commands.insert_resource(Game::at_title(7));
            commands.insert_resource(Intro::default());
        }
        Step::NewGame(seed) => commands.insert_resource(Game::new(seed, Variant::Classic)),
        Step::Forget => commands.insert_resource(SavedGame::default()),
        Step::NewBlitz(seed) => commands.insert_resource(Game::new(seed, Variant::Blitz)),
        Step::NewAlchemy(seed) => {
            commands.insert_resource(Game::new(seed, Variant::Alchemy));
        }
        Step::NewStratamax(seed) => {
            commands.insert_resource(Game::new(seed, Variant::Stratamax));
        }
        Step::NewPoker(seed) => commands.insert_resource(Game::new(seed, Variant::Poker)),
        Step::ClickSpecial => {
            if let Some((p, _)) = sim.gems().find(|(_, gem)| gem.special.is_some()) {
                demo.click(pos_center(p));
            }
        }
        Step::ClickSwap => match sim.suggest_move() {
            Some(swap) => {
                demo.click(pos_center(swap.from));
                demo.click(pos_center(swap.to));
            }
            None => demo.steps.push_front(step),
        },
        Step::DragHint => match &game.hint {
            Some(hint) => demo.drag(hint.swap),
            None => demo.steps.push_front(step),
        },
        Step::Do(action) => {
            commands.write_message(action);
        }
        Step::DragSwap => match sim.suggest_move() {
            Some(swap) => demo.drag(swap),
            None => demo.steps.push_front(step),
        },
        Step::PlayUntil(holds) => {
            if !holds(&game) {
                demo.play_on(sim, step);
            }
        }
        Step::WaitUntil(holds) => {
            if !holds(&game) {
                demo.steps.push_front(step);
            }
        }
        Step::PlayFor(wanted) => demo.steps.push_front(Step::PlayForWithin(AT_ONCE, wanted)),
        Step::PlayForWithin(within, wanted) => {
            // Settled, so that what the swap leads to does not change before it is made.
            if !sim.is_settled() {
                demo.steps.push_front(step);
            } else if let Some(swap) = swap_for(sim, within, wanted) {
                demo.drag(swap);
            } else {
                demo.play_on(sim, step);
            }
        }
        Step::Shot(name) => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(demo.folder.join(format!("{name}.png"))));
        }
        Step::Check(what, holds) => report(what, holds(&game), demo, &mut exit),
        Step::CheckShaders => {
            let is_fine = broken.0.load(Ordering::Relaxed) == 0;
            report("all shaders work", is_fine, demo, &mut exit);
        }
        Step::Exit => {
            exit.write(AppExit::Success);
        }
    }
}

/// Log the outcome of a check, and end the demo if it failed.
fn report(what: &str, is_ok: bool, demo: &mut Demo, exit: &mut MessageWriter<AppExit>) {
    if is_ok {
        info!("demo: ok: {what}");
    } else {
        error!("demo: FAILED: {what}");
        // Or the last step would still report success.
        demo.steps.clear();
        exit.write(AppExit::error());
    }
}
