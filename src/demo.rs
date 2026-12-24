//! A self-playing run that saves screenshots, for checking the game without a person.
//!
//! Set `OPENJEWELED_DEMO` to an existing folder. It drives the real pointer, so clicks,
//! drags and buttons go through the same code as a player's.
//!
//! Set `OPENJEWELED_DEMO_PART` to `basics`, `flames`, `lightning`, `debug`, `multi`, `cube`, `turn`, `title`, `blitz` or `speed` to run only that part. The parts do not
//! depend on each other, so they can run at the same time.
//!
//! Set `OPENJEWELED_DEMO_SIZE` to the size of the window, such as `450x900` for portrait.

use crate::{
    Frame,
    game::{Action, Game},
    input::{Pointer, read_pointer},
    layout::{Orientation, pos_center},
    replay::AWESOME_POINTS,
    sim::{Event, Gem, Pos, Setup, Sim, SpecialKind, Swap, Variant},
    sound::Muted,
    ui::Places,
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

type Spot = fn(&Places) -> Vec2;

const HINT: Spot = |places| places.buttons.middle(0);
const MENU: Spot = |places| places.buttons.middle(1);
const REPLAY: Spot = |places| places.replay;
const DEBUG: Spot = |places| places.debug.middle(0);
const RESUME: Spot = |places| places.menu().buttons.middle(0);
const MAIN_MENU: Spot = |places| places.menu().buttons.middle(2);
const CLASSIC: Spot = |places| places.title_menu().buttons.middle(0);
const BLITZ: Spot = |places| places.title_menu().buttons.middle(1);
const PLAY_AGAIN: Spot = |places| places.result().buttons.middle(0);

/// The middle of the button that prepares `setup`, in the dialog of debug mode.
fn debug_button(places: &Places, setup: Setup) -> Vec2 {
    places.debug_button(setup).expect("every setup has one")
}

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
    /// Keep swapping until a replay is offered.
    PlayUntilReplay,
    /// Start a game of blitz, from this seed.
    NewBlitz(u64),
    /// Keep swapping until this holds.
    PlayUntil(fn(&Game) -> bool),
    /// Keep swapping until there is a swap that causes such an event, and make it.
    PlayFor(fn(&Event) -> bool),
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
        self.was_pressed = pressed;
        Some(Pointer {
            position: Some(position),
            just_pressed,
            pressed,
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
    let Some(folder) = std::env::var_os("OPENJEWELED_DEMO") else {
        return;
    };
    let part = std::env::var("OPENJEWELED_DEMO_PART").ok();
    let steps: VecDeque<Step> = [
        ("basics", basics()),
        ("flames", flames()),
        ("lightning", lightning()),
        ("debug", debug()),
        ("multi", multi()),
        ("cube", cube()),
        ("turn", turn()),
        ("title", title()),
        ("blitz", blitz()),
        ("speed", speed()),
    ]
    .into_iter()
    .filter(|(name, _)| part.as_deref().is_none_or(|part| part == *name))
    .flat_map(|(_, steps)| steps)
    .chain([Step::CheckShaders, Step::Exit])
    .collect();
    assert!(steps.len() > 2, "no such part of the demo: {part:?}");
    if let Ok(size) = std::env::var("OPENJEWELED_DEMO_SIZE") {
        let (width, height) = size
            .split_once('x')
            .and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)))
            .expect("OPENJEWELED_DEMO_SIZE should look like 450x900");
        let world = app.world_mut();
        for mut window in world.query::<&mut Window>().iter_mut(world) {
            window.resolution.set(width, height);
        }
    }
    let broken = BrokenPipelines::default();
    app.sub_app_mut(RenderApp)
        .insert_resource(broken.clone())
        .add_systems(Render, count_broken.in_set(RenderSystems::Cleanup));
    app.insert_resource(broken)
        .insert_resource(Game::new(7, Variant::Classic))
        // Sounds still play, but nobody has to hear them.
        .insert_resource(Muted(true))
        .insert_resource(Demo {
            folder: folder.into(),
            steps,
            pointer: VecDeque::new(),
            was_pressed: false,
            rest: None,
            wait: 0.0,
        })
        .add_systems(Update, run.in_set(Frame::Read).after(read_pointer));
}

fn basics() -> Vec<Step> {
    use Step::*;
    vec![
        Wait(0.75),
        Shot("1-dropping"),
        Wait(2.0),
        Check("board is settled", |g| g.visible_sim().is_settled()),
        Click(pos_center(Pos::new(3, 3))),
        Wait(0.4),
        Check("gem is selected", |g| g.selected == Some(Pos::new(3, 3))),
        Shot("1b-spinning"),
        Click(pos_center(Pos::new(3, 3))),
        Wait(1.0),
        Check("gem is put down", |g| g.selected.is_none()),
        Press(HINT),
        Wait(0.8),
        Shot("2-hint"),
        Check("hint is shown", |g| g.hint.is_some()),
        Check("hint is cooling down", |g| g.hint_charge() < 1.0),
        ClickSwap,
        Wait(0.1),
        Shot("3-swapping"),
        Wait(0.32),
        Shot("4-clearing"),
        Wait(2.0),
        Check("clicking scored", |g| g.score() > 0),
        DragSwap,
        Wait(0.6),
        Shot("5-falling"),
        PlayUntilReplay,
        Wait(0.4),
        Shot("6-replay-offered"),
        Press(REPLAY),
        Wait(0.15),
        Shot("7-replay-starting"),
        Wait(1.45),
        Check("replay is running", |g| g.is_replaying()),
        Shot("7-replaying"),
        Wait(0.7),
        Shot("7b-replaying"),
        Wait(11.3),
        Check("replay ended", |g| g.is_playing()),
        Shot("7c-replay-ended"),
        Press(MENU),
        Wait(0.3),
        Shot("8-menu"),
        Check("menu pauses", |g| g.is_paused()),
        PointAt(RESUME),
        Wait(0.2),
        Shot("8b-menu-pointed-at"),
        PointNowhere,
        Press(RESUME),
        Wait(0.3),
        Check("resumed", |g| g.is_playing()),
        PointAt(HINT),
        Wait(0.2),
        Shot("8c-hint-pointed-at"),
        // Time to save it before the demo ends.
        Wait(0.5),
        PointNowhere,
    ]
}

fn flames() -> Vec<Step> {
    use Step::*;
    vec![
        PlayFor(|e| matches!(e, Event::Matched(m) if m.earns(SpecialKind::Flame))),
        Wait(0.25),
        Shot("9-flame-created"),
        Wait(0.1),
        Shot("9-flame-created-b"),
        Wait(0.1),
        Shot("9-flame-created-c"),
        Wait(0.1),
        Shot("9-flame-created-d"),
        Wait(0.1),
        Shot("9-flame-created-e"),
        Wait(0.1),
        Shot("9-flame-created-f"),
        Wait(1.5),
        Check("there is a flame gem", has_flame),
        Shot("9b-flame-gem"),
        Wait(0.3),
        Shot("9b-flame-gem-later"),
        ClickSpecial,
        Wait(0.25),
        Check("flame gem is selected", |g| g.selected.is_some()),
        Shot("9c-flame-gem-turning"),
        ClickSpecial,
        Wait(1.0),
        PlayFor(|e| matches!(e, Event::Exploded(_))),
        Wait(0.22),
        Shot("10-explosion"),
        Wait(0.05),
        Shot("10a-explosion"),
        Wait(0.05),
        Shot("10b-explosion"),
        Wait(0.15),
        Shot("10c-explosion"),
        Wait(0.15),
        Shot("10d-explosion"),
        Wait(0.15),
        Shot("10e-explosion"),
        Wait(2.0),
    ]
}

/// On this board a lightning gem can be made with the first swap, and matched with the next.
const LIGHTNING_SEED: u64 = 62;

fn lightning() -> Vec<Step> {
    use Step::*;
    vec![
        NewGame(LIGHTNING_SEED),
        Wait(0.5),
        PlayFor(|e| matches!(e, Event::Matched(m) if m.earns(SpecialKind::Lightning))),
        Wait(0.25),
        Shot("11-lightning-created"),
        Wait(0.1),
        Shot("11-lightning-created-b"),
        Wait(0.1),
        Shot("11-lightning-created-c"),
        Wait(0.1),
        Shot("11-lightning-created-d"),
        Wait(0.15),
        Shot("11-lightning-created-e"),
        Wait(1.5),
        Check("there is a lightning gem", has_lightning),
        Shot("11b-lightning-gem"),
        // Close enough together to follow a sweep.
        Wait(0.12),
        Shot("11b-lightning-gem-b"),
        Wait(0.12),
        Shot("11b-lightning-gem-c"),
        Wait(0.12),
        Shot("11b-lightning-gem-d"),
        Wait(0.12),
        Shot("11b-lightning-gem-e"),
        Wait(0.12),
        Shot("11b-lightning-gem-f"),
        ClickSpecial,
        Wait(0.25),
        Check("lightning gem is selected", |g| g.selected.is_some()),
        Shot("11c-lightning-gem-turning"),
        ClickSpecial,
        Wait(1.0),
        PlayFor(|e| matches!(e, Event::Exploded(e) if e.kind == SpecialKind::Lightning)),
        Wait(0.2),
        Click(pos_center(Pos::new(0, 0))),
        Shot("12-strike"),
        Check("the board is locked", |g| {
            g.visible_sim().is_detonating() && g.selected.is_none()
        }),
        Wait(0.3),
        Shot("12b-strike"),
        Wait(0.4),
        Shot("12c-strike"),
        Wait(0.4),
        Shot("12d-strike"),
        Wait(0.4),
        Shot("12e-strike"),
        Wait(2.5),
        Check("lightning gem is gone", |g| !has_lightning(g)),
    ]
}

fn debug() -> Vec<Step> {
    use Step::*;
    vec![
        NewGame(7),
        Wait(0.5),
        // Asked for while the gems still fall.
        Press(DEBUG),
        Press(|places| debug_button(places, Setup::Special(SpecialKind::Flame))),
        Wait(2.5),
        Check("flame gem is prepared", |g| {
            has_flame(g) && g.hint.is_some()
        }),
        Shot("13-debug-flame"),
        DragHint,
        Wait(3.0),
        Check("flame gem is used", |g| !has_flame(g) && g.score() > 0),
        Press(DEBUG),
        Press(|places| debug_button(places, Setup::Special(SpecialKind::Lightning))),
        Wait(0.5),
        Check("lightning gem is prepared", |g| {
            has_lightning(g) && g.hint.is_some()
        }),
        Shot("13b-debug-lightning"),
        DragHint,
        Wait(5.0),
        Check("lightning gem is used", |g| !has_lightning(g)),
        Press(DEBUG),
        Press(|places| debug_button(places, Setup::Line(5))),
        Wait(0.5),
        Check("five in a line is prepared", |g| g.hint.is_some()),
        Shot("13c-debug-five"),
        DragHint,
        Wait(0.35),
        Shot("13d-debug-five-matched"),
        Wait(4.0),
        Check("it leaves a hypercube", has_cube),
        Check("no flame gem yet", |g| !has_flame(g)),
        // Swaps by itself, and the match waits for a fourth gem.
        Press(DEBUG),
        Press(|places| debug_button(places, Setup::Waiting(4))),
        Wait(0.3),
        Shot("13e-debug-waiting"),
        Wait(0.6),
        Shot("13f-debug-waited"),
        Check("the match waited for a fourth gem", has_flame),
        Wait(2.0),
        // Several at once, by keeping the dialog open.
        Press(DEBUG),
        Do(Action::Queue(Setup::Special(SpecialKind::Lightning))),
        Do(Action::Queue(Setup::Line(4))),
        Wait(0.3),
        Check("two are queued", |g| g.is_debugging() && g.queued() == 2),
        PointAt(|places| debug_button(places, Setup::Multi(5))),
        Wait(0.2),
        Shot("13g-debug-dialog"),
        Wait(0.3),
        PointNowhere,
        Do(Action::ToggleDebug),
        Wait(0.5),
        Check("both are prepared", |g| {
            g.is_playing() && g.queued() == 0 && has_lightning(g) && g.hint.is_some()
        }),
    ]
}

/// A match that leaves two special gems, prepared in debug mode.
fn multi() -> Vec<Step> {
    use Step::*;
    vec![
        NewGame(7),
        Wait(0.5),
        Press(DEBUG),
        Press(|places| debug_button(places, Setup::Multi(4))),
        Wait(2.5),
        Check("a multimatch is prepared", |g| g.hint.is_some()),
        Shot("14-multi"),
        DragHint,
        Wait(0.6),
        Shot("14b-multi-matched"),
        Check("it leaves both special gems", |g| {
            has_flame(g) && has_lightning(g)
        }),
        // Longer than a swap can complete, so most of it matches before. It must stay until then.
        NewGame(7),
        Wait(0.5),
        Press(DEBUG),
        Press(|places| debug_button(places, Setup::Multi(8))),
        Wait(2.5),
        Check("a multimatch of eight is prepared", |g| {
            g.hint.is_some() && g.visible_sim().is_settled()
        }),
        Shot("14c-multi-eight"),
        DragHint,
        Wait(0.6),
        Shot("14d-multi-eight-matched"),
        Check("it leaves a lightning gem and a hypercube", |g| {
            has_lightning(g) && has_cube(g)
        }),
    ]
}

/// Hypercubes, prepared in debug mode: one made and used, and then two swapped with each other.
fn cube() -> Vec<Step> {
    use Step::*;
    vec![
        NewGame(7),
        Wait(0.5),
        Do(Action::Prepare(Setup::Line(5))),
        Wait(2.5),
        DragHint,
        Wait(0.3),
        Shot("15-cube-created"),
        Wait(0.12),
        Shot("15-cube-created-b"),
        Wait(0.15),
        Shot("15-cube-created-c"),
        Wait(2.5),
        Check("there is a hypercube", has_cube),
        Shot("15b-cube"),
        // Far enough apart to see it turn.
        Wait(0.8),
        Shot("15b-cube-b"),
        Wait(0.8),
        Shot("15b-cube-c"),
        Wait(0.8),
        Shot("15b-cube-d"),
        Wait(0.8),
        Shot("15b-cube-e"),
        Wait(0.8),
        Shot("15b-cube-f"),
        ClickSpecial,
        Wait(0.4),
        Check("hypercube is selected", |g| g.selected.is_some()),
        Shot("15c-cube-selected"),
        ClickSpecial,
        Wait(0.5),
        PlayFor(|e| matches!(e, Event::Exploded(e) if e.kind == SpecialKind::Hypercube)),
        Wait(0.04),
        Shot("16-flare-0"),
        // Close enough together to follow the leaps of the lightning.
        Wait(0.12),
        Shot("16-flare"),
        Wait(0.12),
        Shot("16-flare-b"),
        Wait(0.12),
        Shot("16-flare-c"),
        Wait(0.12),
        Shot("16-chain-a"),
        Wait(0.12),
        Shot("16-chain-b"),
        Wait(0.12),
        Shot("16-chain-c"),
        Wait(0.12),
        Shot("16-chain-d"),
        Wait(0.12),
        Shot("16-chain-e"),
        Wait(0.12),
        Shot("16-chain-f"),
        Wait(0.12),
        Shot("16b-chain"),
        Wait(0.25),
        Shot("16c-chain"),
        Wait(0.2),
        Shot("16d-chain"),
        Wait(0.2),
        Shot("16e-chain"),
        Wait(4.0),
        Check("hypercube is gone", |g| !has_cube(g)),
        Do(Action::Prepare(Setup::Special(SpecialKind::Hypercube))),
        Wait(0.3),
        Do(Action::Prepare(Setup::Special(SpecialKind::Hypercube))),
        Wait(0.6),
        Check("two hypercubes are prepared", |g| {
            let is_cube = |(_, gem): &(Pos, &Gem)| gem.is_hypercube();
            g.visible_sim().gems().filter(is_cube).count() == 2
        }),
        Shot("17-two-cubes"),
        DragHint,
        Wait(0.22),
        Shot("17a-all"),
        Wait(0.22),
        Shot("17a-all-b"),
        Wait(0.22),
        Shot("17a-all-c"),
        Wait(0.15),
        Shot("17b-all"),
        Wait(0.5),
        Shot("17c-all"),
        Wait(0.5),
        Shot("17d-all"),
        Wait(4.0),
        Check("both are gone", |g| !has_cube(g)),
    ]
}

/// Turning a phone, or resizing the window, in the middle of a game.
fn turn() -> Vec<Step> {
    use Step::*;
    vec![
        NewGame(7),
        Resize(450.0, 900.0),
        Wait(2.5),
        CheckOrientation(Orientation::Portrait),
        Shot("18-portrait"),
        Press(HINT),
        Wait(0.3),
        Check("hint works in portrait", |g| g.hint.is_some()),
        DragHint,
        Wait(2.0),
        Check("a swap scored in portrait", |g| g.score() > 0),
        Press(MENU),
        Wait(0.3),
        Check("menu opens in portrait", |g| g.is_paused()),
        Resize(1000.0, 500.0),
        Wait(0.5),
        CheckOrientation(Orientation::Landscape),
        Shot("18b-turned-with-menu"),
        Press(RESUME),
        Wait(0.3),
        Check("resumed in landscape", |g| g.is_playing()),
        Resize(600.0, 800.0),
        Wait(0.5),
        CheckOrientation(Orientation::Portrait),
        Shot("18c-tablet"),
        Wait(0.5),
    ]
}

/// The main menu, and going from there to a game and back.
fn title() -> Vec<Step> {
    use Step::*;
    vec![
        Do(Action::MainMenu),
        Wait(1.2),
        Check("the main menu is shown", |g| g.is_at_title()),
        Shot("19-title"),
        // Where buttons and gems are during a game.
        Press(MENU),
        Click(pos_center(Pos::new(0, 7))),
        Wait(0.2),
        Check("nothing of the game can be used", |g| {
            g.is_at_title() && g.selected.is_none()
        }),
        PointAt(CLASSIC),
        Wait(0.2),
        Shot("19b-title-pointed-at"),
        PointNowhere,
        Press(CLASSIC),
        Wait(2.5),
        Check("a classic game has started", |g| {
            g.is_playing() && g.visible_sim().is_settled()
        }),
        Shot("19c-classic"),
        Press(MENU),
        Wait(0.3),
        Shot("19d-menu"),
        Press(MAIN_MENU),
        Wait(0.3),
        Check("back in the main menu", |g| g.is_at_title()),
        Resize(450.0, 900.0),
        Wait(0.5),
        CheckOrientation(Orientation::Portrait),
        Shot("19e-title-portrait"),
        Press(CLASSIC),
        Wait(0.5),
        Check("a game started in portrait", |g| g.is_playing()),
    ]
}

/// A whole game of blitz, most of it sped up.
fn blitz() -> Vec<Step> {
    use Step::*;
    vec![
        Do(Action::MainMenu),
        Wait(0.5),
        Press(BLITZ),
        Wait(2.5),
        Check("a game of blitz has started", |g| {
            g.is_playing() && g.variant() == Variant::Blitz && g.level().is_none()
        }),
        DragSwap,
        Wait(2.0),
        Check("the clock runs", |g| {
            g.seconds_left()
                .is_some_and(|left| (50..60).contains(&left))
        }),
        Shot("20-blitz"),
        Press(MENU),
        Wait(3.0),
        Check("the clock stops in the menu", |g| {
            g.is_paused() && g.seconds_left().is_some_and(|left| left >= 50)
        }),
        Press(RESUME),
        Speed(8.0),
        Wait(48.0),
        Speed(1.0),
        Wait(0.3),
        Shot("20b-blitz-hurry"),
        Check("the last seconds have come", |g| {
            g.is_playing()
                && g.seconds_left()
                    .is_some_and(|left| (1..=10).contains(&left))
        }),
        PlayUntil(|g| !g.visible_sim().accepts_moves()),
        Wait(0.4),
        Shot("20c-blitz-time-up"),
        Wait(8.0),
        Check("the result is shown", |g| g.is_over() && g.score() > 0),
        Shot("20d-blitz-result"),
        Resize(450.0, 900.0),
        Wait(0.5),
        Shot("20e-blitz-result-portrait"),
        Press(PLAY_AGAIN),
        Wait(2.0),
        Check("another game of blitz has started", |g| {
            g.is_playing() && g.variant() == Variant::Blitz && g.score() == 0
        }),
        Shot("20f-blitz-portrait"),
        Wait(0.3),
    ]
}

/// Being quick in blitz, until it leads to blazing speed.
fn speed() -> Vec<Step> {
    use Step::*;
    vec![
        NewBlitz(7),
        Wait(2.5),
        PlayUntil(|g| g.visible_sim().speed_bonus() >= 500),
        Wait(0.2),
        Shot("21-speed-bonus"),
        PlayUntil(|g| g.visible_sim().ignition().is_some_and(|level| level > 0.5)),
        Wait(0.1),
        Shot("21b-ignition"),
        PlayUntil(|g| g.visible_sim().is_blazing()),
        Wait(0.4),
        Shot("21c-blazing"),
        DragSwap,
        Wait(0.35),
        Shot("21d-blazing-explosion"),
        Wait(0.2),
        DragSwap,
        Wait(0.6),
        Resize(450.0, 900.0),
        Wait(0.4),
        DragSwap,
        Wait(0.35),
        Check("still blazing", |g| g.visible_sim().is_blazing()),
        Shot("21e-blazing-portrait"),
        Wait(14.0),
        Check("blazing speed and the streak are over", |g| {
            let sim = g.visible_sim();
            !sim.is_blazing() && sim.speed_bonus() == 0 && sim.ignition().is_none()
        }),
        Shot("21f-over"),
        Wait(0.3),
    ]
}

fn has_cube(game: &Game) -> bool {
    game.visible_sim().gems().any(|(_, gem)| gem.is_hypercube())
}

fn has_lightning(game: &Game) -> bool {
    game.visible_sim().gems().any(|(_, gem)| gem.is_lightning())
}

fn has_flame(game: &Game) -> bool {
    game.visible_sim().gems().any(|(_, gem)| gem.is_flame())
}

/// A swap that causes such an event at once, found by trying them all on a copy.
fn swap_for(sim: &Sim, wanted: fn(&Event) -> bool) -> Option<Swap> {
    sim.available_moves().into_iter().find(|&swap| {
        let mut sim = sim.clone();
        sim.swap(swap) && (0..30).any(|_| sim.step().iter().any(wanted))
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
    if next.is_some() {
        return;
    }
    demo.wait -= time.delta_secs();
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
        Step::Speed(speed) => clock.set_relative_speed(speed),
        Step::Click(p) => demo.click(p),
        Step::Press(spot) => demo.click(spot(&places)),
        Step::PointAt(spot) => demo.rest = Some(spot(&places)),
        Step::PointNowhere => demo.rest = None,
        Step::Resize(width, height) => window.resolution.set(width, height),
        Step::CheckOrientation(expected) => {
            let what = format!("the interface is in {expected:?}");
            report(&what, *orientation == expected, demo, &mut exit);
        }
        Step::NewGame(seed) => commands.insert_resource(Game::new(seed, Variant::Classic)),
        Step::NewBlitz(seed) => commands.insert_resource(Game::new(seed, Variant::Blitz)),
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
        Step::PlayUntilReplay => {
            if game.replay_offered() {
                info!("demo: a move scored at least {AWESOME_POINTS}");
            } else {
                demo.play_on(sim, step);
            }
        }
        Step::PlayUntil(holds) => {
            if !holds(&game) {
                demo.play_on(sim, step);
            }
        }
        Step::PlayFor(wanted) => {
            // Settled, so that what the swap leads to does not change before it is made.
            if !sim.is_settled() {
                demo.steps.push_front(step);
            } else if let Some(swap) = swap_for(sim, wanted) {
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
