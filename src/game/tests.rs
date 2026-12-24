use super::{
    controls::{direction_keys, handle_actions},
    *,
};
use crate::{
    input::Pointer,
    layout::pos_center,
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
        GemState::Swapping { with, .. } => Some(with),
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
        .add_message::<Action>()
        .add_systems(Update, handle_actions);
    let mut act = |action| {
        app.world_mut().write_message(action);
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
        .add_message::<Action>()
        .add_systems(Update, handle_actions);
    let mut act = |action| {
        app.world_mut().write_message(action);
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
        .add_message::<Action>()
        .add_systems(Update, handle_actions);
    let mut act = |action| {
        app.world_mut().write_message(action);
        app.update();
        let game = app.world().resource::<Game>();
        (game.is_playing(), game.variant(), game.seconds_left())
    };
    let over = (false, Variant::Blitz, Some(0));
    assert_eq!(act(Action::ToggleDebug), over, "ignored");
    assert_eq!(act(Action::NewGame), (true, Variant::Blitz, Some(60)));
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
fn only_classic_offers_replays() {
    for variant in [Variant::Classic, Variant::Blitz] {
        let mut game = Game::new(7, variant);
        let mut is_offered = false;
        for tick in 0..60 * TICK_HZ as u32 {
            if tick % 60 == 0
                && let Some(swap) = game.session.sim().suggest_move()
            {
                game.swap(swap.from, swap.to);
            }
            game.step();
            is_offered |= game.replay_offered();
        }
        assert_eq!(is_offered, variant == Variant::Classic);
    }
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
