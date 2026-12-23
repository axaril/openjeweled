//! A self-playing run that saves screenshots, for checking the game without a person.
//!
//! Set `BEGILDED_DEMO` to an existing folder. It drives the real pointer, so clicks,
//! drags and buttons go through the same code as a player's.

use crate::{
    Frame,
    game::{Game, Mode},
    input::{Pointer, read_pointer},
    layout::cell_center,
    replay::AWESOME_POINTS,
    sim::{Pos, Swap},
    ui::{HINT, MENU, REPLAY, RESUME},
};
use bevy::{
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
};
use std::{collections::VecDeque, path::PathBuf};

enum Step {
    Wait(f32),
    Shot(&'static str),
    Click(Vec2),
    /// Click one gem, then its neighbour.
    ClickSwap,
    DragSwap,
    /// Keep swapping until a replay is offered.
    PlayUntilReplay,
    /// Fail unless this holds.
    Check(&'static str, fn(&Game) -> bool),
    Exit,
}

#[derive(Resource)]
struct Demo {
    folder: PathBuf,
    steps: VecDeque<Step>,
    /// Pointer states still to be played, one per frame.
    pointer: VecDeque<(Vec2, bool)>,
    was_pressed: bool,
    wait: f32,
}

pub fn plugin(app: &mut App) {
    let Some(folder) = std::env::var_os("BEGILDED_DEMO") else {
        return;
    };
    use Step::*;
    app.insert_resource(Game::new(7))
        .insert_resource(Demo {
            folder: folder.into(),
            steps: VecDeque::from([
                Wait(0.75),
                Shot("1-dropping"),
                Wait(2.0),
                Check("board is settled", |g| g.visible_sim().is_settled()),
                Click(center(Pos::new(3, 3))),
                Wait(0.4),
                Check("gem is selected", |g| g.selected == Some(Pos::new(3, 3))),
                Shot("1b-spinning"),
                Click(center(Pos::new(3, 3))),
                Wait(1.0),
                Check("gem is put down", |g| g.selected.is_none()),
                Click(HINT),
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
                Click(REPLAY),
                Wait(1.6),
                Check("replay is running", |g| {
                    matches!(g.mode, Mode::Replaying(_))
                }),
                Shot("7-replaying"),
                Wait(12.0),
                Check("replay ended", |g| matches!(g.mode, Mode::Playing)),
                Click(MENU),
                Wait(0.3),
                Shot("8-menu"),
                Check("menu pauses", |g| matches!(g.mode, Mode::Paused)),
                Click(RESUME),
                Wait(0.3),
                Check("resumed", |g| matches!(g.mode, Mode::Playing)),
                Exit,
            ]),
            pointer: VecDeque::new(),
            was_pressed: false,
            wait: 0.0,
        })
        .add_systems(Update, run.in_set(Frame::Read).after(read_pointer));
}

fn center(p: Pos) -> Vec2 {
    cell_center(p.row as f32, p.col as f32)
}

fn run(
    mut commands: Commands,
    mut demo: ResMut<Demo>,
    mut pointer: ResMut<Pointer>,
    game: Res<Game>,
    time: Res<Time>,
    mut exit: MessageWriter<AppExit>,
) {
    let demo = &mut *demo;
    *pointer = Pointer::default();
    if let Some((position, pressed)) = demo.pointer.pop_front() {
        *pointer = Pointer {
            position: Some(position),
            just_pressed: pressed && !demo.was_pressed,
            pressed,
        };
        demo.was_pressed = pressed;
        return;
    }
    demo.wait -= time.delta_secs();
    if demo.wait > 0.0 {
        return;
    }
    let sim = game.visible_sim();
    let best = || -> Option<Swap> {
        let moves = sim.available_moves();
        moves.get(sim.tick as usize % moves.len().max(1)).copied()
    };
    let click = |p: Vec2| [(p, false), (p, true), (p, false)];
    let drag = |swap: Swap| {
        let (from, to) = (center(swap.from), center(swap.to));
        [
            (from, true),
            (from.lerp(to, 0.3), true),
            (to, true),
            (to, false),
        ]
    };
    let Some(step) = demo.steps.pop_front() else {
        return;
    };
    match step {
        Step::Wait(seconds) => demo.wait = seconds,
        Step::Click(p) => demo.pointer.extend(click(p)),
        Step::ClickSwap => match best() {
            Some(swap) => {
                demo.pointer.extend(click(center(swap.from)));
                demo.pointer.extend(click(center(swap.to)));
            }
            None => demo.steps.push_front(step),
        },
        Step::DragSwap => match best() {
            Some(swap) => demo.pointer.extend(drag(swap)),
            None => demo.steps.push_front(step),
        },
        Step::PlayUntilReplay => {
            if !game.replay_offered() {
                demo.pointer.extend(best().map(drag).into_iter().flatten());
                demo.wait = 0.5;
                demo.steps.push_front(step);
            } else {
                info!("demo: a move scored at least {AWESOME_POINTS}");
            }
        }
        Step::Shot(name) => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(demo.folder.join(format!("{name}.png"))));
        }
        Step::Check(what, holds) => {
            if holds(&game) {
                info!("demo: ok: {what}");
            } else {
                error!("demo: FAILED: {what}");
                exit.write(AppExit::error());
            }
        }
        Step::Exit => {
            exit.write(AppExit::Success);
        }
    }
}
