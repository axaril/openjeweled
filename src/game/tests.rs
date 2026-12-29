use super::{
    controls::{direction_keys, handle_actions},
    *,
};
use crate::{
    game::SavedGame,
    settings::Setting,
    sim::{GemState, SpecialKind, Stage},
    window::{input::Pointer, layout::pos_center},
};

/// Press a key with the pointer over a cell, and return where the gem there is going.
fn press_key(game: Game, key: KeyCode, over: Pos) -> Option<Pos> {
    let mut keys = ButtonInput::default();
    keys.press(key);
    let mut app = App::new();
    app.insert_resource(game)
        .insert_resource(keys)
        .insert_resource(Pointer {
            position: Some(pos_center(over)),
            ..default()
        })
        .add_systems(Update, direction_keys);
    app.update();
    match app
        .world()
        .resource::<Game>()
        .visible_sim()
        .gem(over)?
        .state
    {
        GemState::Swapping { with, .. } => Some(with),
        _ => None,
    }
}

fn settled_game() -> Game {
    settled_game_of(7)
}

fn settled_game_of(seed: u64) -> Game {
    let mut game = Game::new(seed, Variant::Classic);
    while !game.visible_sim().is_settled() {
        game.step();
    }
    game
}

#[test]
fn direction_keys_swap_the_gem_under_the_pointer() {
    for (key, row, col) in [
        (KeyCode::KeyW, 2, 3),
        (KeyCode::ArrowUp, 2, 3),
        (KeyCode::KeyA, 3, 2),
        (KeyCode::ArrowLeft, 3, 2),
        (KeyCode::KeyS, 4, 3),
        (KeyCode::ArrowDown, 4, 3),
        (KeyCode::KeyD, 3, 4),
        (KeyCode::ArrowRight, 3, 4),
    ] {
        let to = press_key(settled_game(), key, Pos::new(3, 3));
        assert_eq!(to, Some(Pos::new(row, col)), "{key:?}");
    }
}

#[test]
fn debug_setups_wait_for_the_dialog_to_close() {
    let mut app = App::new();
    app.insert_resource(settled_game())
        .init_resource::<SavedGame>()
        .add_message::<Perform>()
        .add_systems(Update, handle_actions);
    let mut act = |action| {
        app.world_mut().write_message(Perform(action));
        app.update();
        let mut game = app.world_mut().resource_mut::<Game>();
        game.step();
        (game.is_debugging(), game.queued(), game.hint.is_some())
    };
    let (four, five) = (Setup::Line(4), Setup::Line(5));
    assert_eq!(act(Action::Queue(four)), (false, 0, false), "not open");
    assert_eq!(act(Action::ToggleDebug), (true, 0, false));
    assert_eq!(act(Action::Queue(four)), (true, 1, false));
    // Both are left, and the first is prepared at once.
    assert_eq!(act(Action::Prepare(five)), (false, 1, true));
    assert_eq!(act(Action::ToggleDebug), (true, 1, false));
    assert_eq!(act(Action::ToggleDebug), (false, 0, true));
    act(Action::OpenMenu);
    assert_eq!(act(Action::Prepare(four)), (false, 0, false), "paused");
}

#[test]
fn the_main_menu_waits_for_a_new_game() {
    let mut app = App::new();
    app.insert_resource(Game::at_title(7))
        .init_resource::<SavedGame>()
        .add_message::<Perform>()
        .add_systems(Update, handle_actions);
    let mut act = |action| {
        app.world_mut().write_message(Perform(action));
        app.update();
        let game = app.world().resource::<Game>();
        (game.is_at_title(), game.is_playing())
    };
    for ignored in [
        Action::Hint,
        Action::Replay,
        Action::ToggleDebug,
        Action::Prepare(Setup::Line(4)),
    ] {
        assert_eq!(act(ignored), (true, false), "{ignored:?}");
    }
    assert_eq!(act(Action::Play(Variant::Classic)), (false, true));
    act(Action::OpenMenu);
    assert_eq!(act(Action::MainMenu), (true, false));
}

#[test]
fn the_settings_are_part_of_the_main_menu() {
    let mut app = App::new();
    app.insert_resource(Game::at_title(7))
        .init_resource::<SavedGame>()
        .add_message::<Perform>()
        .add_systems(Update, handle_actions);
    let mut act = |action| {
        app.world_mut().write_message(Perform(action));
        app.update();
        let game = app.world().resource::<Game>();
        (game.is_at_title(), game.is_in_settings())
    };
    assert_eq!(act(Action::ToggleSettings), (true, true));
    assert_eq!(act(Action::Change(Setting::Vsync)), (true, true));
    assert_eq!(act(Action::ToggleSettings), (true, false));
    act(Action::Play(Variant::Classic));
    assert_eq!(act(Action::ToggleSettings), (false, false), "in a game");
}

#[test]
fn a_saved_game_can_be_gone_on_with_or_replaced() {
    let variant = Variant::Blitz;
    let mut saved = SavedGame::default();
    assert_eq!(saved.choose(variant), Action::Play(variant));
    let left = Game::new(7, variant);
    saved.keep(&left);
    assert_eq!(saved.choose(variant), Action::Choose(variant));
    let other = Variant::Classic;
    assert_eq!(saved.choose(other), Action::Play(other));

    let mut app = App::new();
    app.insert_resource(Game::at_title(1))
        .insert_resource(saved)
        .add_message::<Perform>()
        .add_systems(Update, handle_actions);
    let mut act = |action| {
        app.world_mut().write_message(Perform(action));
        app.update();
        let game = app.world().resource::<Game>();
        (game.is_at_title(), game.choosing(), game.save())
    };
    let asked = (true, Some(variant), None);
    assert_eq!(act(Action::Choose(variant)), asked);
    assert_eq!(act(Action::CancelChoice), (true, None, None));
    assert_eq!(act(Action::Choose(variant)), asked);
    assert_eq!(act(Action::Play(variant)), (false, None, left.save()));
    assert_eq!(act(Action::Choose(variant)), (false, None, left.save()));
    act(Action::MainMenu);
    act(Action::Choose(variant));
    let (is_at_title, _, new) = act(Action::StartOver(variant));
    assert!(!is_at_title && new.is_some() && new != left.save());
}

#[test]
fn blitz_ends_with_a_result_and_can_be_played_again() {
    let mut game = Game::new(7, Variant::Blitz);
    assert_eq!((game.seconds_left(), game.level()), (Some(60), None));
    for _ in 0..70 * TICK_HZ as u32 {
        game.step();
    }
    assert!(game.is_over() && game.seconds_left() == Some(0));
    let mut app = App::new();
    app.insert_resource(game)
        .init_resource::<SavedGame>()
        .add_message::<Perform>()
        .add_systems(Update, handle_actions);
    let mut act = |action| {
        app.world_mut().write_message(Perform(action));
        app.update();
        let game = app.world().resource::<Game>();
        (game.is_playing(), game.variant(), game.seconds_left())
    };
    let over = (false, Variant::Blitz, Some(0));
    assert_eq!(act(Action::ToggleDebug), over, "ignored");
    assert_eq!(act(Action::NewGame), (true, Variant::Blitz, Some(60)));
}

#[test]
fn classic_ends_without_moves_and_is_not_gone_on_with() {
    let mut game = settled_game();
    game.setups.push_back(Setup::Stuck);
    game.step();
    // The board is shown for a moment. Until the result, the game is still kept.
    assert!(game.is_playing() && !game.accepts_input());
    let mut saved = SavedGame::default();
    saved.keep(&game);
    assert!(saved.sim(Variant::Classic).is_some());
    for _ in 0..3 * TICK_HZ as u32 {
        game.step();
    }
    assert!(game.is_over() && game.variant() == Variant::Classic);
    let mut app = App::new();
    app.insert_resource(game)
        .insert_resource(saved)
        .add_message::<Perform>()
        .add_systems(Update, handle_actions);
    let mut act = |action| {
        app.world_mut().write_message(Perform(action));
        app.update();
        let saved = app.world().resource::<SavedGame>();
        saved.sim(Variant::Classic).is_some()
    };
    assert!(!act(Action::MainMenu));
    act(Action::Play(Variant::Classic));
    let mut game = app.world_mut().resource_mut::<Game>();
    for _ in 0..3 * TICK_HZ as u32 {
        game.step();
    }
    assert!(game.is_playing() && game.accepts_input(), "a new game");
}

#[test]
fn the_board_takes_no_input_until_lightning_is_over_and_gems_fall_again() {
    for kind in [SpecialKind::Lightning, SpecialKind::Hypercube] {
        let mut game = settled_game();
        let swap = game.session.prepare(Setup::Special(kind)).unwrap();
        // One picked up before must be let go.
        let elsewhere = |game: &Game| {
            let sim = game.session.sim();
            let mut gems = sim.gems().map(|(p, _)| p);
            gems.find(|&p| sim.is_at_rest(p) && p != swap.from && p != swap.to)
        };
        game.swap(swap.from, swap.to);
        game.press(pos_center(elsewhere(&game).unwrap()));
        assert!(game.selected.is_some());
        let mut locked = 0;
        loop {
            game.step();
            if game.session.sim().is_detonating() {
                locked += 1;
                assert!(game.selected.is_none() && game.drag.is_none());
                if let Some(p) = elsewhere(&game) {
                    game.press(pos_center(p));
                }
                assert!(game.selected.is_none(), "{kind:?}");
            } else if locked > 0 {
                break;
            }
        }
        assert!(locked > 60, "{kind:?}: {locked}");
        assert!(game.accepts_input());
    }
}

#[test]
fn a_flame_gem_does_not_lock_the_board() {
    let mut game = settled_game();
    let flame = Setup::Special(SpecialKind::Flame);
    let swap = game.session.prepare(flame).unwrap();
    game.swap(swap.from, swap.to);
    let mut has_exploded = false;
    for _ in 0..60 {
        let events = game.step();
        has_exploded |= events.iter().any(|e| matches!(e, Event::Exploded(_)));
        assert!(game.accepts_input());
    }
    assert!(has_exploded);
}

#[test]
fn debug_setups_wait_for_the_start() {
    let mut game = Game::new(7, Variant::Blitz);
    game.setups.push_back(Setup::Line(4));
    while game.session.sim().stage() == Stage::Starting {
        assert_eq!(game.queued(), 1);
        game.step();
    }
    game.step();
    assert!(game.queued() == 0 && game.hint.is_some());
}

#[test]
fn only_games_with_levels_offer_replays() {
    for variant in Variant::ALL {
        let mut game = Game::new(5, variant);
        let mut is_offered = false;
        for tick in 0..60 * TICK_HZ as u32 {
            if tick % 60 == 0
                && let Some(swap) = game.session.sim().suggest_move()
            {
                game.swap(swap.from, swap.to);
            }
            if game.awaits_next_level() {
                game.next_level();
            }
            game.step();
            is_offered |= game.replay_offered();
        }
        let has_levels = game.level().is_some();
        assert_eq!(is_offered, has_levels, "{variant:?}");
    }
}

/// It covers all the moves that were under way, from the first on.
#[test]
fn a_replay_is_offered_once_the_moves_that_earned_it_have_finished() {
    let mut checked = 0;
    for seed in 0..20 {
        let mut game = Game::new(seed, Variant::Classic);
        // Fast enough that moves overlap.
        for tick in 0..60 * TICK_HZ as u32 {
            if tick % 40 == 0
                && let Some(swap) = game.session.sim().suggest_move()
            {
                game.swap(swap.from, swap.to);
            }
            if game.awaits_next_level() {
                game.next_level();
            }
            let before = game
                .recording
                .as_ref()
                .map(|r| (r.first, r.running.clone()));
            let had_offer = game.offer.as_ref().map(|offer| offer.until);
            game.step();
            let Some((first, running)) = before else {
                continue;
            };
            let active: Vec<MoveId> = game.session.sim().active_moves().collect();
            let is_done = running.iter().all(|id| !active.contains(id));
            let offer = game.offer.as_ref();
            if is_done {
                // The move itself is shown, not only what came of it.
                assert!(offer.unwrap().replay.sim().next_move_id() <= first);
                checked += 1;
            } else {
                let is_new = offer.is_some_and(|offer| Some(offer.until) != had_offer);
                assert!(!is_new, "offered too early");
            }
        }
    }
    assert!(checked > 10, "only {checked}");
}

#[test]
fn a_replay_can_be_watched_again_until_three_moves_later() {
    // One in which a replay is earned before the moves run out.
    let mut game = settled_game_of(5);
    let make_move = |game: &mut Game| {
        let swap = loop {
            if let Some(swap) = game.session.sim().suggest_move() {
                break swap;
            }
            assert!(!game.is_over(), "out of moves");
            game.step();
        };
        game.swap(swap.from, swap.to);
        game.step();
    };
    while !game.replay_offered() {
        make_move(&mut game);
        while !game.session.sim().is_settled() {
            game.step();
        }
    }
    // Time alone does not take it away.
    for _ in 0..60 * TICK_HZ as u32 {
        game.step();
    }
    assert!(game.replay_offered());

    let mut app = App::new();
    app.insert_resource(game)
        .init_resource::<SavedGame>()
        .add_message::<Perform>()
        .add_systems(Update, handle_actions);
    for _ in 0..2 {
        app.world_mut().write_message(Perform(Action::Replay));
        app.update();
        let mut game = app.world_mut().resource_mut::<Game>();
        assert!(game.is_replaying() && !game.replay_offered());
        while game.is_replaying() {
            game.step();
        }
        assert!(game.replay_offered());
    }

    let mut game = app.world_mut().resource_mut::<Game>();
    // Another good move would be offered instead, so look at this offer only.
    let until = game.offer.as_ref().unwrap().until;
    for left in [2, 1, 0] {
        make_move(&mut game);
        let is_same = game.offer.as_ref().is_some_and(|o| o.until == until);
        assert_eq!(is_same, left > 0, "{left} left");
    }
}

#[test]
fn the_next_level_begins_once_the_last_is_over_and_replays_only_itself() {
    let mut checked = 0;
    for seed in 0..5 {
        let mut game = settled_game_of(seed);
        let play_until = |game: &mut Game, holds: fn(&Game) -> bool| {
            for _ in 0..100_000 {
                if holds(game) {
                    return true;
                }
                if game.accepts_input()
                    && let Some(swap) = game.session.sim().suggest_move()
                {
                    game.swap(swap.from, swap.to);
                }
                game.step();
            }
            false
        };
        assert!(play_until(&mut game, |game| game.awaits_next_level()));
        // What is asked for now is kept for the next level.
        game.setups.push_back(Setup::Line(4));
        game.step();
        assert_eq!((game.level(), game.queued()), (Some(1), 1));
        let old = game.offer.as_ref().map(|offer| offer.replay.sim().clone());

        game.next_level();
        assert!(!game.awaits_next_level() && game.accepts_input());
        assert_eq!(game.level(), Some(2));
        let kept = game.offer.as_ref().map(|offer| offer.replay.sim().clone());
        assert_eq!(kept, old, "that of the last level can still be watched");
        let first = game.session.sim().next_move_id();
        game.step();
        assert!(game.queued() == 0 && game.hint.is_some());
        let swap = game.session.sim().available_moves()[0];
        game.swap(swap.from, swap.to);
        let mut replay = game.session.replay_of(first);
        assert_eq!(replay.sim().level(), Some(2));
        for _ in 0..300 {
            game.step();
        }
        while replay.sim().tick < game.session.sim().tick {
            replay.step();
        }
        assert_eq!(replay.sim(), game.session.sim());
        checked += 1;
    }
    assert_eq!(checked, 5);
}

/// A game in which only one move is made, which is good enough for a replay.
fn game_with_a_good_move(variant: Variant) -> Game {
    let mut game = Game::new(7, variant);
    game.setups.push_back(Setup::Line(8));
    while game.hint.is_none() {
        game.step();
    }
    let swap = game.hint.as_ref().unwrap().swap;
    game.swap(swap.from, swap.to);
    for _ in 0..20 * TICK_HZ as u32 {
        game.step();
    }
    game
}

#[test]
fn the_result_of_a_timed_game_has_a_replay_of_the_best_move() {
    for variant in [Variant::Blitz, Variant::Alchemy] {
        let mut game = game_with_a_good_move(variant);
        game.start_replay();
        assert!(!game.is_replaying(), "not before the end");
        while !game.is_over() {
            game.step();
        }
        let (score, best) = (game.score(), game.stats().best_move);
        let mut saved = SavedGame::default();
        for is_skipped in [false, true, false] {
            game.start_replay();
            assert!(game.is_replaying());
            saved.keep(&game);
            assert!(saved.sim(variant).is_none(), "it is still over");
            // The clock is that of the move, and goes on from there.
            let shown = (game.seconds_left().unwrap(), game.time_part().unwrap());
            assert!(shown.0 > 0 && shown.1 > 0.0);
            // So is the score, which the move then adds to.
            let before = game.score();
            assert!(before < score);
            let mut points = None;
            while game.is_replaying() {
                assert!(game.time_part().unwrap() <= shown.1);
                if is_skipped {
                    game.end_replay();
                }
                for event in game.step() {
                    assert_ne!(event, Event::GameOver, "it would be entered again");
                    if let Event::MoveFinished { points: p, .. } = event {
                        points = Some(p);
                        assert!(game.score() >= before + p);
                    }
                }
            }
            assert_eq!(points, (!is_skipped).then_some(best));
            assert!(game.is_over() && game.score() == score);
            assert_eq!(
                (game.seconds_left(), game.time_part()),
                (Some(0), Some(0.0))
            );
        }
    }
    assert!(!game_with_a_good_move(Variant::Classic).has_best_replay());
}

#[test]
fn only_a_best_move_that_is_good_enough_has_a_replay() {
    let mut game = game_with_a_good_move(Variant::Blitz);
    assert!(game.has_best_replay() && game.deserving.is_empty());
    let best = game.stats().best_move;
    // Neither a lesser move nor the final hurrah takes its place.
    game.keep_best(1, best);
    game.keep_best(Sim::HURRAH_ID, best + 1);
    assert!(game.has_best_replay());
    game.keep_best(1, best + 1);
    assert!(!game.has_best_replay(), "a better one, but too plain");

    // Going on with a saved game, the best move may have been before.
    let game = game_with_a_good_move(Variant::Blitz);
    let mut resumed = Game::resume(&game.save().unwrap(), 0);
    resumed.deserving.push(1);
    resumed.keep_best(1, best);
    assert!(!resumed.has_best_replay());
    resumed.deserving.push(2);
    resumed.keep_best(2, best + 1);
    assert!(resumed.has_best_replay());
}

#[test]
fn the_clock_is_slower_during_a_replay_only() {
    let mut app = App::new();
    app.insert_resource(settled_game())
        .init_resource::<Time<Virtual>>()
        .add_systems(Update, set_pace);
    let mut speed_in = |mode| {
        app.world_mut().resource_mut::<Game>().mode = mode;
        app.update();
        app.world().resource::<Time<Virtual>>().relative_speed()
    };
    let replay = settled_game().session.replay_of(0);
    let replaying = Mode::Replaying {
        replay: Box::new(replay),
        is_over: false,
    };
    assert_eq!(speed_in(Mode::Playing), 1.0);
    assert_eq!(speed_in(replaying), REPLAY_SPEED);
    assert_eq!(speed_in(Mode::Playing), 1.0);
}

#[test]
fn direction_keys_do_nothing_off_the_board_in_gaps_or_while_paused() {
    let corner = Pos::new(0, 0);
    assert_eq!(press_key(settled_game(), KeyCode::KeyW, corner), None);
    // The gems have yet to drop in.
    assert_eq!(
        press_key(Game::new(7, Variant::Classic), KeyCode::KeyD, corner),
        None
    );
    let mut paused = settled_game();
    paused.mode = Mode::Paused;
    assert_eq!(press_key(paused, KeyCode::KeyD, corner), None);
}

#[test]
fn every_game_goes_on_where_it_was() {
    for (variant, other) in [
        (Variant::Classic, Variant::Blitz),
        (Variant::Blitz, Variant::Alchemy),
        (Variant::Alchemy, Variant::Classic),
    ] {
        goes_on_where_it_was(variant, other);
    }
}

/// Also after a game of another kind.
fn goes_on_where_it_was(variant: Variant, other: Variant) {
    let mut game = Game::new(7, variant);
    while !game.visible_sim().is_settled() || !game.accepts_input() {
        game.step();
    }
    let swap = game.visible_sim().available_moves()[0];
    game.swap(swap.from, swap.to);
    for _ in 0..40 {
        game.step();
    }
    assert!(!game.visible_sim().is_settled());
    let left = game.save();
    assert!(left.as_ref().is_some_and(|saved| saved.score > 0));
    let mut app = App::new();
    app.insert_resource(game)
        .init_resource::<SavedGame>()
        .add_message::<Perform>()
        .add_systems(Update, handle_actions);
    let mut act = |action| {
        app.world_mut().write_message(Perform(action));
        app.update();
        let game = app.world().resource::<Game>();
        (game.variant(), game.score(), game.save())
    };
    act(Action::MainMenu);
    let (played, score, _) = act(Action::Play(other));
    assert_eq!((played, score), (other, 0));
    act(Action::MainMenu);
    let (played, score, resumed) = act(Action::Play(variant));
    assert!(played == variant && score > 0 && resumed == left);
    // A new game takes its place.
    let (_, score, new) = act(Action::NewGame);
    assert!(score == 0 && new != left);
    act(Action::MainMenu);
    assert_eq!(act(Action::Play(variant)).2, new);
}
