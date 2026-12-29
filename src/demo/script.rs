//! What the demo does, part by part.

use super::{Spot, Step};
use crate::{
    game::{Action, Game, Section},
    graphics::background::Backdrop,
    sim::{Event, Gem, Metal, Pos, Rank, Setup, SpecialKind, Stage, Variant, positions},
    ui::Places,
    window::layout::{Orientation, cell_center, pos_center},
};
use bevy::prelude::*;
use std::collections::VecDeque;

const HINT: Spot = |places| places.buttons.middle(0);
const MENU: Spot = |places| places.buttons.middle(1);
const REPLAY: Spot = |places| places.replay.middle(0);
const DEBUG: Spot = |places| places.debug.middle(0);
const RESUME: Spot = |places| places.menu().buttons.middle(0);
const MAIN_MENU: Spot = |places| places.menu().buttons.middle(2);
const CLASSIC: Spot = |places| title_button(places, Action::Choose(Variant::Classic));
const BLITZ: Spot = |places| title_button(places, Action::Choose(Variant::Blitz));
const POKER: Spot = |places| title_button(places, Action::Choose(Variant::Poker));
const ALCHEMY: Spot = |places| title_button(places, Action::Choose(Variant::Alchemy));
/// In the dialog that comes up if there is a saved game.
const CONTINUE: Spot = |places| places.choice().buttons.middle(0);
const START_OVER: Spot = |places| places.choice().buttons.middle(1);
const BACK: Spot = |places| places.choice().buttons.middle(2);
const SETTINGS: Spot = |places| title_button(places, Action::ToggleSettings);

/// The middle of a button of the main menu.
fn title_button(places: &Places, action: Action) -> Vec2 {
    places.title_button(action).expect("there is one")
}

/// The middle of a button of the result, with this unfolded.
fn result_button(
    places: &Places,
    unfolded: Option<Section>,
    variant: Variant,
    has_replay: bool,
    action: Action,
) -> Vec2 {
    places
        .result_button(has_replay, unfolded, variant, action)
        .expect("there is one")
}

/// The middle of the button that prepares `setup`, in the dialog of debug mode.
fn debug_button(places: &Places, setup: Setup) -> Vec2 {
    places.debug_button(setup).expect("every setup has one")
}

/// The steps of one part, or of all of them, and the checks at the end.
pub(super) fn steps(part: Option<&str>) -> VecDeque<Step> {
    [
        ("basics", basics()),
        ("flames", flames()),
        ("lightning", lightning()),
        ("nova", nova()),
        ("counts", counts()),
        ("debug", debug()),
        ("multi", multi()),
        ("cube", cube()),
        ("turn", turn()),
        ("title", title()),
        ("intro", intro()),
        ("warps", warps()),
        ("blitz", blitz()),
        ("best", best()),
        ("speed", speed()),
        ("alchemy", alchemy()),
        ("stratamax", stratamax()),
        ("poker", poker()),
        ("saved", saved()),
        ("over", over()),
        ("level", level()),
        ("backdrops", backdrops()),
        ("settings", settings()),
    ]
    .into_iter()
    .filter(|(name, _)| part.is_none_or(|part| part == *name))
    .flat_map(|(_, steps)| steps)
    .chain([Step::CheckShaders, Step::Exit])
    .collect()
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
        // Good enough for a replay by itself.
        Do(Action::Prepare(Setup::Line(6))),
        DragHint,
        Wait(0.6),
        Shot("5b-compliment"),
        Wait(5.0),
        Check("replay is offered", |g| g.replay_offered()),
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
        Wait(0.7),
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
        Wait(0.2),
        PointAt(|_| cell_center(5.0, 0.0)),
        Wait(0.04),
        Shot("8d-hint-going-out"),
        Wait(0.4),
        Shot("8e-board-pointed-at"),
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

/// Supernova gems, prepared in debug mode: one is made, and another goes off.
fn nova() -> Vec<Step> {
    use Step::*;
    vec![
        NewGame(7),
        Wait(2.5),
        // Swaps by itself.
        Do(Action::Prepare(Setup::Waiting(6))),
        WaitUntil(has_nova),
        Wait(0.12),
        Shot("36-nova-created"),
        Wait(0.12),
        Shot("36-nova-created-b"),
        Wait(0.12),
        Shot("36-nova-created-c"),
        Wait(0.2),
        Shot("36-nova-created-d"),
        WaitUntil(|g| g.visible_sim().is_settled()),
        Wait(1.5),
        Check("there is a supernova gem", has_nova),
        Shot("36b-nova-gem"),
        Wait(0.4),
        Shot("36b-nova-gem-b"),
        Wait(0.4),
        Shot("36b-nova-gem-c"),
        ClickSpecial,
        Wait(0.25),
        Check("supernova gem is selected", |g| g.selected.is_some()),
        Shot("36c-nova-gem-turning"),
        ClickSpecial,
        NewGame(7),
        Wait(2.5),
        Do(Action::Prepare(Setup::Special(SpecialKind::Supernova))),
        DragHint,
        WaitUntil(|g| g.visible_sim().is_detonating()),
        Wait(0.08),
        Shot("37-nova"),
        Check("the board is locked", |g| g.visible_sim().is_detonating()),
        Wait(0.3),
        Shot("37b-nova"),
        Wait(0.35),
        Shot("37c-nova"),
        Wait(0.25),
        Shot("37d-nova"),
        Wait(0.25),
        Shot("37e-nova"),
        Wait(0.2),
        Shot("37f-nova"),
        Wait(3.3),
        Check("supernova gem is gone", |g| !has_nova(g) && g.score() > 0),
        Press(DEBUG),
        Wait(0.7),
        Shot("37g-debug-dialog"),
        Do(Action::ToggleDebug),
        Wait(0.5),
    ]
}

/// The counts of gems and cascades beside the board, both at once.
fn counts() -> Vec<Step> {
    use Step::*;
    vec![
        NewGame(7),
        Wait(2.5),
        PlayUntil(|g| g.visible_sim().cascades() >= 3 && g.visible_sim().gems_cleared() >= 10),
        Wait(0.3),
        Shot("38-counts"),
        Wait(6.0),
        Shot("38b-counts-gone"),
    ]
}

fn debug() -> Vec<Step> {
    use Step::*;
    vec![
        NewGame(7),
        Wait(0.5),
        // Asked for while the gems still fall.
        Press(DEBUG),
        Wait(0.7),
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
        Wait(0.7),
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
        Wait(0.7),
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
        Wait(0.7),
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
        Wait(0.7),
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
        Wait(0.7),
        Press(|places| debug_button(places, Setup::Multi(8))),
        Wait(2.5),
        Check("a multimatch of eight is prepared", |g| {
            g.hint.is_some() && g.visible_sim().is_settled()
        }),
        Shot("14c-multi-eight"),
        DragHint,
        Wait(0.6),
        Shot("14d-multi-eight-matched"),
        Check("it leaves a lightning gem and a supernova gem", |g| {
            has_lightning(g) && has_nova(g)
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
        Wait(0.7),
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
        Wait(1.8),
        Check("the main menu is shown", |g| g.is_at_title()),
        Shot("19-title"),
        // Where buttons and gems are during a game.
        Press(MENU),
        Click(pos_center(Pos::new(0, 7))),
        Wait(0.2),
        Check("nothing of the game can be used", |g| {
            g.is_at_title() && g.selected.is_none()
        }),
        // What it is about is the longest.
        PointAt(ALCHEMY),
        Wait(0.5),
        Shot("19b-title-pointed-at"),
        PointNowhere,
        // Without a saved game, there is nothing to ask.
        Forget,
        Press(CLASSIC),
        Wait(2.5),
        Check("a classic game has started", |g| {
            g.is_playing() && g.visible_sim().is_settled()
        }),
        Shot("19c-classic"),
        // To tell this game from a new one.
        DragSwap,
        Wait(2.5),
        Press(MENU),
        Wait(0.6),
        Shot("19d-menu"),
        Press(MAIN_MENU),
        Wait(1.8),
        Check("back in the main menu", |g| g.is_at_title()),
        Shot("19e-title-saved"),
        Resize(450.0, 900.0),
        Wait(0.5),
        CheckOrientation(Orientation::Portrait),
        Shot("19e-title-portrait"),
        PointAt(ALCHEMY),
        Wait(0.5),
        Shot("19e1-title-portrait-pointed-at"),
        Press(CLASSIC),
        Wait(0.7),
        Check("it asks whether to go on", |g| {
            g.choosing() == Some(Variant::Classic)
        }),
        Shot("19e2-choice-portrait"),
        Press(BACK),
        Wait(0.5),
        Check("nothing was chosen", |g| {
            g.is_at_title() && g.choosing().is_none()
        }),
        Press(CLASSIC),
        Wait(0.7),
        Press(CONTINUE),
        WaitUntil(|g| !g.is_at_title()),
        Check("the gems of the saved game are in place", |g| {
            g.is_playing() && g.visible_sim().is_settled()
        }),
        Wait(1.0),
        Shot("19f-saved"),
        Wait(1.5),
        Check("the game goes on in portrait", |g| {
            g.is_playing() && g.visible_sim().is_settled() && g.score() > 0
        }),
    ]
}

/// What plays when the program starts.
fn intro() -> Vec<Step> {
    use Step::*;
    vec![
        Boot,
        Forget,
        Wait(0.4),
        Shot("22a-intro"),
        Wait(0.3),
        Shot("22b-intro"),
        Wait(0.25),
        Shot("22c-intro"),
        Wait(0.12),
        Shot("22d-intro"),
        Wait(0.12),
        Shot("22e-intro"),
        Wait(0.2),
        Shot("22f-intro"),
        Wait(0.25),
        Shot("22g-intro"),
        Wait(0.2),
        Shot("22h-intro"),
        Wait(2.0),
        Shot("22i-intro-over"),
        // The menu works afterwards.
        Press(CLASSIC),
        Wait(2.5),
        Check("a game can be started after the intro", |g| g.is_playing()),
    ]
}

/// The ways from one scene to another.
fn warps() -> Vec<Step> {
    use Step::*;
    let shots =
        |names: [&'static str; 8]| names.into_iter().flat_map(|name| [Shot(name), Wait(0.15)]);
    let mut steps = vec![Do(Action::MainMenu), Wait(2.0), Forget];
    steps.extend([Press(CLASSIC), Wait(0.1)]);
    steps.extend(shots([
        "23a1", "23a2", "23a3", "23a4", "23a5", "23a6", "23a7", "23a8",
    ]));
    steps.extend([Wait(2.0), Do(Action::MainMenu), Wait(0.1)]);
    steps.extend(shots([
        "23b1", "23b2", "23b3", "23b4", "23b5", "23b6", "23b7", "23b8",
    ]));
    steps.extend([Wait(1.0), Press(BLITZ), Wait(0.1)]);
    steps.extend(shots([
        "23c1", "23c2", "23c3", "23c4", "23c5", "23c6", "23c7", "23c8",
    ]));
    steps.push(Wait(2.0));
    steps
}

/// A whole game of blitz, most of it sped up.
fn blitz() -> Vec<Step> {
    use Step::*;
    vec![
        Do(Action::MainMenu),
        Wait(1.8),
        Forget,
        Press(BLITZ),
        WaitUntil(|g| g.variant() == Variant::Blitz && g.visible_sim().accepts_moves()),
        Wait(0.3),
        Shot("20a-blitz-go"),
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
        // The final hurrah takes longer the more special gems are left.
        PlayUntil(|g| g.is_over()),
        Wait(1.0),
        Check("the result is shown", |g| g.is_over() && g.score() > 0),
        Shot("20d-blitz-result"),
        Resize(450.0, 900.0),
        Wait(0.5),
        Shot("20e-blitz-result-portrait"),
        // Where the buttons are depends on whether the best move has a replay.
        Do(Action::Unfold(Section::Leaderboard)),
        Wait(0.5),
        Shot("20e2-blitz-leaderboard-portrait"),
        Do(Action::NewGame),
        Wait(2.0),
        Check("another game of blitz has started", |g| {
            g.is_playing() && g.variant() == Variant::Blitz && g.score() == 0
        }),
        Shot("20f-blitz-portrait"),
        Wait(0.3),
    ]
}

/// The replay of the best move, from the result of a game of blitz.
fn best() -> Vec<Step> {
    use Step::*;
    const WATCH: Spot = |places| {
        let unfolded = Some(Section::Statistics);
        result_button(places, unfolded, Variant::Blitz, true, Action::Replay)
    };
    vec![
        NewBlitz(7),
        WaitUntil(|g| g.visible_sim().accepts_moves()),
        Do(Action::Prepare(Setup::Line(8))),
        DragHint,
        Wait(4.0),
        Speed(8.0),
        WaitUntil(|g| g.is_over()),
        Speed(1.0),
        Wait(1.0),
        Check("the best move has a replay", |g| g.has_best_replay()),
        Shot("37a-result"),
        Press(WATCH),
        Wait(0.12),
        Shot("37b-result-sinking"),
        Wait(1.2),
        Check("the best move is shown again", |g| g.is_replaying()),
        Shot("37c-best-move"),
        WaitUntil(|g| !g.is_replaying()),
        Wait(1.0),
        Check("the result is back", |g| g.is_over()),
        Shot("37d-result-again"),
        Resize(450.0, 900.0),
        Wait(0.5),
        Shot("37e-result-portrait"),
        Press(WATCH),
        Wait(0.8),
        Check("it can be watched again", |g| g.is_replaying()),
        Click(Vec2::ZERO),
        Wait(0.8),
        Check("a click skips to the result", |g| g.is_over()),
        Do(Action::Unfold(Section::Leaderboard)),
        Wait(0.5),
        Shot("37f-leaderboard-portrait"),
        Resize(1280.0, 720.0),
        Wait(0.5),
    ]
}

/// Hands of poker until a skull ends the game, in both orientations.
fn poker() -> Vec<Step> {
    use Step::*;
    vec![
        Do(Action::MainMenu),
        Wait(1.8),
        Shot("38-title"),
        Forget,
        Press(POKER),
        WaitUntil(|g| g.variant() == Variant::Poker && !g.is_at_title()),
        NewPoker(7),
        Wait(2.5),
        Shot("38a-poker"),
        Do(Action::Prepare(Setup::Line(5))),
        Wait(0.2),
        DragHint,
        Wait(2.0),
        Do(Action::Prepare(Setup::Multi(4))),
        Wait(0.2),
        DragHint,
        Wait(2.0),
        DragSwap,
        Wait(1.0),
        Check("swaps deal cards", |g| {
            let poker = g.visible_sim().poker();
            poker.is_some_and(|poker| poker.cards()[2].is_some())
        }),
        Check("matches do not score", |g| g.score() == 0),
        Shot("38b-cards"),
        PlayUntil(|g| g.visible_sim().stage() == Stage::Interlude),
        Wait(0.4),
        Shot("38c-hand"),
        Check("the hand has scored", |g| g.score() >= 2_500),
        Resize(450.0, 900.0),
        PlayUntil(|g| {
            let poker = g.visible_sim().poker();
            poker.is_some_and(|poker| poker.has_skull(Rank::Spectrum))
        }),
        Wait(2.0),
        Shot("38d-skulls-portrait"),
        PlayUntil(|g| g.visible_sim().poker().is_some_and(|p| p.coin().is_some())),
        Shot("38e-coin-portrait"),
        Resize(1280.0, 720.0),
        Wait(2.0),
        Shot("38f-coin-lies"),
        PlayUntil(|g| g.is_over()),
        Wait(1.0),
        Shot("38g-result"),
        Resize(450.0, 900.0),
        Wait(0.5),
        Shot("38h-result-portrait"),
        Resize(1280.0, 720.0),
        Wait(0.5),
    ]
}

/// The bank of stratamax, from a first move to the end.
fn stratamax() -> Vec<Step> {
    use Step::*;
    vec![
        NewStratamax(7),
        Wait(2.5),
        Check("the bank has 30 gems", |g| {
            g.visible_sim().bank().is_some_and(|bank| bank.gems == 30)
        }),
        Shot("41a-start"),
        DragSwap,
        Wait(0.5),
        Shot("41b-charged"),
        WaitUntil(|g| {
            g.visible_sim()
                .bank()
                .is_some_and(|bank| bank.change.is_some() && bank.is_settled)
        }),
        Wait(0.3),
        Shot("41c-settled"),
        Do(Action::Prepare(Setup::Special(SpecialKind::Hypercube))),
        DragHint,
        Wait(1.0),
        Shot("41d-refunds"),
        Wait(3.0),
        PlayUntil(|g| g.visible_sim().stage() == Stage::Interlude),
        WaitUntil(|g| g.level() == Some(2) && g.visible_sim().accepts_moves()),
        Wait(1.5),
        Check("a move costs more on the next level", |g| {
            g.visible_sim().bank().is_some_and(|bank| bank.cost == 5)
        }),
        Shot("41e-next-level"),
        Resize(450.0, 900.0),
        Wait(0.5),
        Shot("41f-portrait"),
        Resize(1280.0, 720.0),
        Wait(0.5),
        PlayUntil(|g| g.visible_sim().stage() == Stage::Ending),
        Wait(0.6),
        Shot("41g-empty"),
        WaitUntil(|g| g.is_over()),
        Wait(1.0),
        Shot("41h-result"),
        Do(Action::MainMenu),
        WaitUntil(|g| g.is_at_title()),
        Wait(1.5),
        PointAt(|places| title_button(places, Action::Choose(Variant::Stratamax))),
        Wait(0.6),
        Shot("41i-title"),
        // Where there is no button yet.
        Press(|places| places.title_menu().middle(6)),
        Wait(0.5),
        Check("nothing happens", |g| {
            g.is_at_title() && g.choosing().is_none() && !g.is_in_settings()
        }),
        PointNowhere,
        Resize(450.0, 900.0),
        Wait(0.6),
        Shot("41j-title-portrait"),
        Resize(1280.0, 720.0),
        Wait(0.5),
    ]
}

/// Leaving games against the clock, and going on with them.
fn saved() -> Vec<Step> {
    use Step::*;
    vec![
        NewBlitz(7),
        Wait(2.5),
        DragSwap,
        Wait(3.0),
        Do(Action::MainMenu),
        Wait(1.8),
        NewAlchemy(7),
        Wait(2.5),
        PlayUntil(|g| gold(g) >= 24),
        Wait(1.5),
        Shot("27a-left"),
        Do(Action::MainMenu),
        WaitUntil(|g| g.is_at_title()),
        Wait(1.0),
        Shot("27b-title"),
        Press(ALCHEMY),
        Wait(0.7),
        Shot("27b2-choice"),
        Press(CONTINUE),
        WaitUntil(|g| !g.is_at_title()),
        Check("alchemy blitz waits with its gems in place", |g| {
            let sim = g.visible_sim();
            g.variant() == Variant::Alchemy
                && g.score() > 0
                && gold(g) >= 24
                && sim.is_settled()
                && sim.stage() == Stage::Starting
        }),
        WaitUntil(|g| g.visible_sim().accepts_moves()),
        Wait(0.3),
        Shot("27c-alchemy-again"),
        DragSwap,
        Wait(1.0),
        Do(Action::MainMenu),
        Wait(1.8),
        Press(BLITZ),
        Wait(0.7),
        Press(CONTINUE),
        WaitUntil(|g| !g.is_at_title()),
        Check("blitz has its score and less time", |g| {
            g.variant() == Variant::Blitz
                && g.score() > 0
                && g.visible_sim().is_settled()
                && g.seconds_left().is_some_and(|left| left < 60)
        }),
        Wait(2.0),
        Check("blitz goes on", |g| g.visible_sim().accepts_moves()),
        Do(Action::MainMenu),
        Wait(1.8),
        Press(BLITZ),
        Wait(0.7),
        Press(START_OVER),
        WaitUntil(|g| !g.is_at_title()),
        Check("a new game of blitz has started", |g| {
            g.variant() == Variant::Blitz && g.score() == 0
        }),
        Wait(2.0),
    ]
}

/// A game of classic that ends, and how a dialog comes and goes.
fn over() -> Vec<Step> {
    use Step::*;
    vec![
        NewGame(7),
        Wait(2.5),
        DragSwap,
        Wait(2.5),
        Press(MENU),
        Wait(0.1),
        Shot("24a-menu-rising"),
        Wait(0.1),
        Shot("24b-menu-rising"),
        Wait(0.6),
        Shot("24c-menu"),
        Press(RESUME),
        Wait(0.12),
        Shot("24d-menu-sinking"),
        Wait(0.5),
        Check("the menu has gone", |g| g.is_playing()),
        Shot("24e-resumed"),
        Do(Action::Prepare(Setup::Stuck)),
        Wait(0.6),
        Check("there are no moves left", |g| {
            g.is_playing() && !g.visible_sim().accepts_moves()
        }),
        Shot("24f-no-moves"),
        Wait(1.7),
        Shot("24g-result-rising"),
        Wait(0.8),
        Check("the game is over", |g| g.is_over() && g.score() > 0),
        Shot("24h-result"),
        Press(|places| {
            let action = Action::Unfold(Section::Leaderboard);
            let unfolded = Some(Section::Statistics);
            result_button(places, unfolded, Variant::Classic, false, action)
        }),
        Wait(0.08),
        Shot("24h1a-unfolding"),
        Wait(0.08),
        Shot("24h1b-unfolding"),
        Wait(0.5),
        Check("the leaderboard is unfolded", |g| {
            g.unfolded() == Some(Section::Leaderboard)
        }),
        Shot("24h2-leaderboard"),
        Press(|places| {
            let action = Action::Unfold(Section::Leaderboard);
            let unfolded = Some(Section::Leaderboard);
            result_button(places, unfolded, Variant::Classic, false, action)
        }),
        Wait(0.5),
        Check("everything is folded", |g| g.unfolded().is_none()),
        Shot("24h3-folded"),
        Press(|places| result_button(places, None, Variant::Classic, false, Action::NewGame)),
        Wait(0.75),
        Shot("24i-next-scene"),
        Wait(2.5),
        Check("another game of classic has started", |g| {
            g.is_playing() && g.variant() == Variant::Classic && g.score() == 0
        }),
    ]
}

/// The end of the first level of classic, and the way to the next.
fn level() -> Vec<Step> {
    use Step::*;
    let mut steps = vec![
        NewGame(7),
        Wait(2.5),
        PlayUntil(|g| g.visible_sim().stage() == Stage::Interlude),
        WaitUntil(|g| g.visible_sim().is_settled()),
        Wait(0.3),
        Shot("26a-level-complete"),
        WaitUntil(|g| g.visible_sim().is_level_over()),
        Speed(0.25),
    ];
    let names = [
        "26b1", "26b2", "26b3", "26b4", "26b5", "26b6", "26b7", "26b8", "26b9",
    ];
    steps.extend(names.into_iter().flat_map(|name| [Shot(name), Wait(0.14)]));
    steps.extend([
        Speed(1.0),
        Wait(1.5),
        Check("the second level has begun", |g| {
            g.level() == Some(2) && g.visible_sim().accepts_moves()
        }),
        Shot("26c-next-level"),
        DragSwap,
        Wait(2.0),
        Check("it can be played", |g| g.visible_sim().next_move_id() > 0),
    ]);
    steps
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

/// How many tiles are gold.
fn gold(game: &Game) -> usize {
    let sim = game.visible_sim();
    positions()
        .filter(|p| sim.metal(*p) == Some(Metal::Gold))
        .count()
}

/// Turning a whole board to gold in alchemy blitz, and then most of another in portrait.
fn alchemy() -> Vec<Step> {
    use Step::*;
    vec![
        Do(Action::MainMenu),
        Wait(1.8),
        Forget,
        Wait(0.1),
        Shot("25-title"),
        Press(ALCHEMY),
        Wait(2.5),
        Check("a game of alchemy blitz has started", |g| {
            g.is_playing()
                && g.variant() == Variant::Alchemy
                && g.seconds_left().is_some_and(|left| left > 140)
        }),
        NewAlchemy(7),
        Wait(2.5),
        Shot("25a-stone"),
        PlayFor(|e| matches!(e, Event::Flipped { .. })),
        Wait(0.35),
        Shot("25b-fading"),
        Wait(1.5),
        Shot("25c-lead"),
        PlayUntil(|g| gold(g) >= 24),
        Wait(1.5),
        Shot("25d-gold"),
        PlayUntil(|g| gold(g) >= 48),
        Wait(1.5),
        Shot("25e-mostly-gold"),
        // Looks for the last flip itself, to be there when it happens.
        // The board is only complete once the clock goes on.
        PlayForWithin(360, |e| matches!(e, Event::BoardGilded { .. })),
        WaitUntil(|g| g.visible_sim().multiplier() >= Some(2)),
        Wait(0.5),
        Shot("25f-all-gold"),
        Wait(0.35),
        Shot("25g-lifting"),
        Wait(0.35),
        Shot("25h-lifting"),
        Wait(1.5),
        Check("the multiplier has gone up", |g| {
            g.is_playing() && g.visible_sim().multiplier() >= Some(2)
        }),
        Shot("25i-anew"),
        Resize(450.0, 900.0),
        PlayUntil(|g| gold(g) >= 24),
        Wait(1.5),
        Shot("25j-portrait"),
        PlayUntil(|g| g.visible_sim().is_blazing()),
        Wait(0.6),
        Shot("25k-blazing"),
        Wait(0.3),
    ]
}

fn has_cube(game: &Game) -> bool {
    game.visible_sim().gems().any(|(_, gem)| gem.is_hypercube())
}

fn has_lightning(game: &Game) -> bool {
    game.visible_sim().gems().any(|(_, gem)| gem.is_lightning())
}

fn has_nova(game: &Game) -> bool {
    game.visible_sim().gems().any(|(_, gem)| gem.is_supernova())
}

fn has_flame(game: &Game) -> bool {
    game.visible_sim().gems().any(|(_, gem)| gem.is_flame())
}

/// That of the main menu, and those of the levels, in landscape and in portrait.
fn backdrops() -> Vec<Step> {
    use Step::*;
    let names: [[&str; 2]; Backdrop::LEVELS.len()] = [
        ["30a-astrolabe", "30b-astrolabe-tall"],
        ["31a-quadrature", "31b-quadrature-tall"],
        ["32a-armillary", "32b-armillary-tall"],
        ["33a-rose", "33b-rose-tall"],
        ["34a-shaft", "34b-shaft-tall"],
        ["34c-nautilus", "34d-nautilus-tall"],
        ["34e-corona", "34f-corona-tall"],
        ["34g-guilloche", "34h-guilloche-tall"],
    ];
    let mut steps = Vec::new();
    for (tall, title) in ["35a-dial", "35b-dial-tall"].into_iter().enumerate() {
        if tall == 1 {
            steps.extend([Resize(450.0, 900.0), Wait(0.5)]);
        }
        steps.extend([Do(Action::MainMenu), Wait(1.8), Shot(title), Wait(0.1)]);
        steps.extend([NewGame(7), Wait(2.5)]);
        for (backdrop, names) in Backdrop::LEVELS.into_iter().zip(names) {
            steps.extend([Show(backdrop), Wait(0.3), Shot(names[tall]), Wait(0.1)]);
        }
    }
    // As it was, for the parts after this.
    steps.extend([Resize(1280.0, 720.0), Wait(0.5)]);
    steps
}

/// The dialog with the settings, and the game with each of them changed.
fn settings() -> Vec<Step> {
    use Step::*;
    const LIMIT: Spot = |places| places.settings().buttons.middle(0);
    const SMOOTHING: Spot = |places| places.settings().buttons.middle(1);
    const RESOLUTION: Spot = |places| places.settings().buttons.middle(2);
    const DISTORTION: Spot = |places| places.settings().buttons.middle(3);
    const VSYNC: Spot = |places| places.settings().buttons.middle(4);
    const ERASE: Spot = |places| places.settings().buttons.middle(5);
    const CLOSE: Spot = |places| places.settings().buttons.middle(6);
    vec![
        Do(Action::MainMenu),
        Wait(1.8),
        Press(SETTINGS),
        Wait(0.7),
        Check("the settings are open", |g| g.is_in_settings()),
        Shot("36a-settings"),
        // Edges, first right after the change.
        Press(SMOOTHING),
        Wait(0.05),
        Shot("36b1-smoothing-off-at-once"),
        Wait(0.08),
        Shot("36b2-smoothing-off"),
        Wait(0.08),
        Shot("36b3-smoothing-off"),
        Wait(0.15),
        Shot("36b4-smoothing-off"),
        Wait(0.7),
        Press(RESOLUTION),
        Wait(0.1),
        Shot("36c-resolution-90"),
        Press(RESOLUTION),
        Press(RESOLUTION),
        Press(LIMIT),
        Press(LIMIT),
        Press(DISTORTION),
        Press(VSYNC),
        PointAt(LIMIT),
        Wait(0.5),
        Shot("36d-all-changed"),
        PointNowhere,
        // A button of the main menu that is beside the dialog must not work.
        Resize(450.0, 900.0),
        Wait(0.5),
        Shot("36e-settings-portrait"),
        Resize(1280.0, 720.0),
        Wait(0.5),
        Press(CLOSE),
        Wait(0.5),
        Check("the settings are closed", |g| {
            g.is_at_title() && !g.is_in_settings()
        }),
        Shot("36f-title-75"),
        NewGame(7),
        Wait(2.5),
        Do(Action::Prepare(Setup::Special(SpecialKind::Flame))),
        Wait(0.8),
        Shot("36g-game-75"),
        DragHint,
        Wait(0.45),
        Shot("36h-explosion-75"),
        Wait(2.0),
        Do(Action::MainMenu),
        Wait(1.8),
        Press(SETTINGS),
        Wait(0.7),
        // Back to all as it was.
        Press(LIMIT),
        Press(LIMIT),
        Press(RESOLUTION),
        Press(DISTORTION),
        Press(VSYNC),
        Press(SMOOTHING),
        Wait(0.05),
        Shot("36i-smoothing-on-at-once"),
        Wait(0.7),
        Shot("36j-as-before"),
        // The demo has nothing stored, so this only forgets what is in memory.
        Press(LIMIT),
        Press(ERASE),
        Wait(0.7),
        Shot("36k-erase-asked"),
        Press(ERASE),
        Wait(0.7),
        Shot("36l-erased"),
        Press(CLOSE),
        Wait(0.5),
    ]
}
