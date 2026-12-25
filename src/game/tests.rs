use super::{
    controls::{direction_keys, handle_actions},
    *,
};
use crate::{
    input::Pointer,
    layout::pos_center,
    save::SavedGame,
    sim::{GemState, SpecialKind},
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
        GemState::Swapping { play, .. } => Some(play.target(over)),
        _ => None,
    }
}

fn settled_game() -> Game {
    let mut game = Game::new(7, Variant::Classic);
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
        app.world()
            .resource::<SavedGame>()
            .sim(Variant::Classic)
            .is_some()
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
            gems.find(|&p| sim.is_at_rest(p) && swap.cells().all(|cell| cell != p))
        };
        game.play(swap);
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
    game.play(swap);
    let mut has_exploded = false;
    for _ in 0..60 {
        let events = game.step();
        has_exploded |= events.iter().any(|e| matches!(e, Event::Exploded(_)));
        assert!(game.accepts_input());
    }
    assert!(has_exploded);
}

#[test]
fn only_games_without_a_clock_offer_replays() {
    for variant in [Variant::Classic, Variant::Twist, Variant::Blitz] {
        let mut game = Game::new(7, variant);
        let mut is_offered = false;
        for tick in 0..60 * TICK_HZ as u32 {
            if tick % 60 == 0
                && let Some(swap) = game.session.sim().suggest_move()
            {
                game.play(swap);
            }
            game.step();
            is_offered |= game.replay_offered();
        }
        assert_eq!(is_offered, variant != Variant::Blitz);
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
                game.play(swap);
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
    let mut game = settled_game();
    let make_move = |game: &mut Game| {
        let swap = loop {
            if let Some(swap) = game.session.sim().suggest_move() {
                break swap;
            }
            game.step();
        };
        game.play(swap);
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
    assert_eq!(speed_in(Mode::Playing), 1.0);
    assert_eq!(speed_in(Mode::Replaying(Box::new(replay))), REPLAY_SPEED);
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
fn classic_goes_on_where_it_was_and_blitz_does_not() {
    let mut game = settled_game();
    let swap = game.visible_sim().available_moves()[0];
    game.play(swap);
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
    let blitz = act(Action::Play(Variant::Blitz));
    assert_eq!(blitz, (Variant::Blitz, 0, None));
    act(Action::MainMenu);
    let (_, score, resumed) = act(Action::Play(Variant::Classic));
    assert!(score > 0 && resumed == left);
    // A new game takes its place.
    let (_, score, new) = act(Action::NewGame);
    assert!(score == 0 && new != left);
    act(Action::MainMenu);
    assert_eq!(act(Action::Play(Variant::Classic)).2, new);
}

fn settled_twist() -> Game {
    let mut game = Game::new(7, Variant::Twist);
    while !game.visible_sim().is_settled() {
        game.step();
    }
    game
}

/// The twist under way, if there is one.
fn turning(game: &Game) -> Option<Twist> {
    let mut gems = game.visible_sim().gems();
    gems.find_map(|(_, gem)| match gem.state {
        GemState::Swapping {
            play: Move::Twist(twist),
            ..
        } => Some(twist),
        _ => None,
    })
}

#[test]
fn a_click_twists_the_four_gems_around_it() {
    let middle = |row, col| pos_center(Pos::new(row, col));
    for (point, corner) in [
        (middle(3, 3) + 10.0, Some((3, 3))),
        (middle(3, 3) - 10.0, Some((2, 2))),
        (middle(3, 3) + Vec2::new(10.0, -10.0), Some((2, 3))),
        // At the edge of the board there is no other.
        (middle(0, 0) - 60.0, Some((0, 0))),
        (middle(7, 7) + 60.0, Some((6, 6))),
        (middle(0, 0) - 70.0, None),
    ] {
        let corner = corner.map(|(row, col)| Pos::new(row, col));
        let mut game = settled_twist();
        game.aim(Some(point));
        assert_eq!(game.aimed, corner);
        game.press(point);
        assert!(game.selected.is_none() && turning(&game).is_none());
        // Not far enough to be a drag.
        game.drag_to(point + 20.0);
        game.release();
        assert_eq!(turning(&game), corner.and_then(|p| Twist::at(p, false)));
        let mut game = settled_twist();
        game.press_right(point);
        assert_eq!(turning(&game), corner.and_then(|p| Twist::at(p, true)));
    }
}

/// The gem that is dragged goes where it is pulled.
#[test]
fn a_drag_twists_either_way() {
    let corner = Pos::new(3, 3);
    let middle = block_center(corner);
    for clockwise in [false, true] {
        let play = Move::Twist(Twist::at(corner, clockwise).unwrap());
        for gem in play.cells() {
            let mut game = settled_twist();
            let (from, to) = (pos_center(gem), pos_center(play.target(gem)));
            // Nearer to the middle, so that it is this block and no other.
            let start = from.lerp(middle, 0.2);
            game.press(start);
            game.drag_to(start + (to - from) * 0.5);
            assert_eq!(turning(&game).map(Move::Twist), Some(play), "{gem:?}");
            // Letting go does not turn it again.
            assert!(game.grip.is_none());
        }
    }
}

#[test]
fn a_right_click_does_nothing_unless_there_are_twists() {
    let mut game = settled_game();
    game.press_right(pos_center(Pos::new(3, 3)));
    assert!(game.visible_sim().is_settled());
}

#[test]
fn only_twist_marks_what_a_click_would_turn() {
    let mut game = settled_game();
    game.aim(Some(pos_center(Pos::new(3, 3))));
    assert!(game.aimed.is_none());
}
