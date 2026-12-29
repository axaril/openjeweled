use super::*;
use crate::sim::{Event, TICK_HZ, Variant};

fn player(seconds: u32) -> Player {
    music(Theme::Speed, seconds * TICK_HZ as u32).decoder()
}

fn music(theme: Theme, ticks: u32) -> Music {
    Music {
        bank: Arc::new(Bank::default()),
        theme,
        remaining: Arc::new(AtomicU32::new(ticks)),
    }
}

#[test]
fn timed_games_play_from_go_to_time_up() {
    for variant in [Variant::Blitz, Variant::Alchemy] {
        let mut sim = Sim::new(7, variant);
        assert_eq!(clock(&sim), None);
        while sim.stage() == Stage::Starting {
            let events = sim.step();
            assert_eq!(clock(&sim).is_some(), events.contains(&Event::Started));
        }
        assert_eq!(clock(&sim), sim.time_left());
        while clock(&sim) != Some(FINISHED) {
            let events = sim.step();
            assert_eq!(
                clock(&sim) == Some(FINISHED),
                events.contains(&Event::TimeUp)
            );
        }
    }
}

#[test]
fn games_without_a_clock_play_on_between_levels_and_hands() {
    for variant in [Variant::Classic, Variant::Stratamax, Variant::Poker] {
        let mut sim = Sim::new(7, variant);
        let mut interludes = 0;
        while sim.stage() != Stage::Ending {
            assert_eq!(clock(&sim), Some(UNTIMED));
            interludes += u32::from(sim.stage() == Stage::Interlude);
            if let Some(swap) = sim.suggest_move() {
                sim.swap(swap);
            }
            sim.step();
            sim.next_level();
        }
        assert!(interludes > 0);
        assert_eq!(clock(&sim), Some(FINISHED));
    }
}

#[test]
fn both_loops_keep_the_tracker_tempo() {
    let mut pos = Position::start(Theme::Speed, 60 * TICK_HZ as u32);
    let mut advance = |rows| {
        let mut duration = 0;
        for _ in 0..rows {
            duration += pos.quarter_samples();
            pos.advance();
        }
        (pos.order, pos.row, duration)
    };
    assert_eq!(advance(9 * 128), (LOOP, 0, 9 * 128 * 5292 * 4));
    assert_eq!(advance(7 * 128), (LOOP, 0, 7 * 128 * 5292 * 4));
    let mut pos = Position::start(Theme::Speed, FINISHED);
    for row in 0..86 {
        assert_eq!(pos.quarter_samples(), if row < 4 { 21168 } else { 23625 });
        pos.advance();
    }
    for _ in 0..384 {
        assert_eq!(pos.quarter_samples(), 47250);
        pos.advance();
    }
    assert_eq!(
        pos,
        Position {
            order: RESULTS,
            row: 0
        }
    );
}

#[test]
fn zero_is_not_the_break_and_extra_time_relaxes_the_mix() {
    let mut p = player(12);
    assert_eq!(p.next.order, LOOP);
    assert!(p.panic > 0. && p.panic < 1.);
    p.remaining.store(90 * TICK_HZ as u32, Ordering::Relaxed);
    for _ in 0..5292 {
        p.frame();
    }
    assert!(p.panic < 0.15);
    p.remaining.store(0, Ordering::Relaxed);
    for _ in 0..5292 * 5 {
        p.frame();
    }
    assert_eq!(
        p.next,
        Position {
            order: LOOP,
            row: 6
        }
    );
    assert!(p.panic > 0.99);
    p.remaining.store(FINISHED, Ordering::Relaxed);
    for _ in 0..5292 * 2 {
        p.frame();
    }
    assert_eq!(
        p.next,
        Position {
            order: LOOP,
            row: 8
        }
    );
    p.frame();
    assert_eq!(
        p.next,
        Position {
            order: ENDING,
            row: 1
        }
    );
}

#[test]
fn channels_are_ordered_and_every_section_is_audible() {
    let mut p = player(0);
    for order in (MENU..=10)
        .chain(INTRO..=20)
        .chain(ENDING..=25)
        .chain(CLASSIC..CLASSIC_JUMP)
        .chain(POKER..=POKER_LAST)
        .chain([POKER_ENDING])
        .chain(STRATAMAX..=STRATAMAX_LAST)
        .chain([STRATAMAX_ENDING])
    {
        let position = Position { order, row: 0 };
        let parts = position.parts();
        for &(channel, notes) in parts {
            assert!((1..=20).contains(&channel));
            assert!(notes.windows(2).all(|n| n[0].0 < n[1].0));
            for &(row, instrument, pitch, length, level) in notes {
                assert!(
                    pitch < 128
                        && (length > 0 || instrument == Instrument::Fade)
                        && u16::from(row) + length <= position.rows()
                        && level <= 64
                );
            }
        }
        p.next = Position { order, row: 0 };
        p.voices.clear();
        p.echo.fill([0.; 2]);
        p.quarter_samples_left = 0;
        let peak = p
            .by_ref()
            .take(RATE as usize * 2)
            .map(f32::abs)
            .fold(0., f32::max);
        assert!((0.01..0.6).contains(&peak), "order {order}: {peak}");
    }
}

/// Render both clocks without moves, including the panic layer and ending.
#[test]
#[ignore]
fn save_speed_music() {
    std::fs::create_dir_all("target/sounds").unwrap();
    for (name, seconds, outro) in [("Blitz", 60, 18), ("AlchemyBlitz", 150, 116)] {
        let mut p = player(seconds);
        let frames = (seconds + outro) * RATE;
        let mut channels = [Vec::new(), Vec::new()];
        for i in 0..frames {
            if i % (RATE / 10) == 0 {
                let ticks = (seconds * RATE)
                    .checked_sub(i)
                    .filter(|&left| left > 0)
                    .map_or(FINISHED, |left| left * TICK_HZ as u32 / RATE);
                p.remaining.store(ticks, Ordering::Relaxed);
            }
            let fade = ((frames - i) as f32 / RATE as f32).min(1.);
            for (channel, sample) in channels.iter_mut().zip(p.frame()) {
                assert!(
                    sample.is_finite() && sample.abs() < 0.4,
                    "{name} at {i}: {sample}"
                );
                channel.push(sample * fade);
            }
        }
        std::fs::write(format!("target/sounds/{name}.wav"), synth::wav(&channels)).unwrap();
    }
}

#[test]
fn the_title_and_each_game_get_their_own_stream() {
    let mut app = App::new();
    app.init_resource::<Assets<Music>>()
        .init_resource::<Muted>()
        .init_resource::<Transition>()
        .init_resource::<Intro>()
        .add_message::<Perform>()
        .insert_resource(Game::at_title(1))
        .add_systems(Update, play);
    let mut streams = app
        .world_mut()
        .query_filtered::<Entity, With<AudioPlayer<Music>>>();
    app.update();
    // Nothing plays during the opening.
    assert_eq!(streams.iter(app.world()).count(), 0);
    app.insert_resource(Intro::over());
    app.update();
    let title = streams.single(app.world()).unwrap();
    app.update();
    assert_eq!(streams.single(app.world()).unwrap(), title);

    app.insert_resource(Game::new(1, Variant::Classic));
    app.update();
    let first = streams.single(app.world()).unwrap();
    assert_ne!(first, title);
    app.world_mut().write_message(Perform(Action::NextLevel));
    app.update();
    assert_eq!(streams.single(app.world()).unwrap(), first);

    app.world_mut().write_message(Perform(Action::NewGame));
    app.update();
    app.update();
    let second = streams.single(app.world()).unwrap();
    assert_ne!(second, first);
    app.insert_resource(Game::at_title(1));
    app.update();
    let returned = streams.single(app.world()).unwrap();
    assert_ne!(returned, second);
    let player = app.world().get::<AudioPlayer<Music>>(returned).unwrap();
    let sources = app.world().resource::<Assets<Music>>();
    assert_eq!(sources.get(&player.0).unwrap().decoder().next.order, MENU);

    // The title music stops before the timed game's countdown.
    app.insert_resource(Game::new(1, Variant::Blitz));
    app.update();
    assert_eq!(streams.iter(app.world()).count(), 0);
}

#[test]
fn menu_plays_the_opening_once_then_loops_at_order_five() {
    let mut pos = music(Theme::Menu, UNTIMED).decoder().next;
    assert_eq!(pos.order, MENU);
    for (rows, frames) in [(128, 470_016), (1024, 3_760_128), (1024, 3_760_128)] {
        let mut duration = 0;
        for _ in 0..rows {
            assert!(!pos.can_break());
            duration += pos.quarter_samples() / 4;
            pos.advance();
        }
        assert_eq!(duration, frames);
        assert_eq!(
            pos,
            Position {
                order: MENU_LOOP,
                row: 0
            }
        );
    }
}

/// The complete menu score and the first few seconds after the loop point.
#[test]
#[ignore]
fn save_menu_music() {
    std::fs::create_dir_all("target/sounds").unwrap();
    let mut p = music(Theme::Menu, UNTIMED).decoder();
    let mut channels = [Vec::new(), Vec::new()];
    let frames = 102 * RATE;
    for i in 0..frames {
        let fade = ((frames - i) as f32 / RATE as f32).min(1.);
        for (channel, sample) in channels.iter_mut().zip(p.frame()) {
            assert!(sample.is_finite() && sample.abs() < 0.6, "at {i}: {sample}");
            channel.push(sample * fade);
        }
    }
    std::fs::write("target/sounds/Menu.wav", synth::wav(&channels)).unwrap();
}

#[test]
fn classic_plays_through_level_changes_until_no_moves() {
    let mut sim = Sim::new(7, Variant::Classic);
    for _ in 0..30000 {
        assert_eq!(clock(&sim), Some(UNTIMED));
        if sim.is_level_over() {
            assert!(sim.next_level());
            break;
        }
        if sim.is_settled() && sim.accepts_moves() {
            sim.swap(sim.suggest_move().unwrap());
        }
        sim.step();
    }
    assert_eq!(sim.level(), Some(2));
    assert_eq!(clock(&sim), Some(UNTIMED));
    while !sim.is_settled() {
        sim.step();
    }
    sim.prepare(crate::sim::Setup::Stuck);
    assert!(sim.step().contains(&Event::NoMoves));
    assert_eq!(clock(&sim), Some(FINISHED));
}

#[test]
fn classic_plays_the_intro_once_and_breaks_into_the_shared_ending() {
    let mut pos = Position::start(Theme::Classic, UNTIMED);
    assert_eq!(pos.order, CLASSIC);
    let mut frames = 0;
    for _ in 0..5633 {
        frames += pos.quarter_samples() / 4;
        pos.advance();
    }
    assert_eq!(frames, 25_398_144);
    assert_eq!(
        pos,
        Position {
            order: CLASSIC_LOOP,
            row: 0
        }
    );

    let mut p = music(Theme::Classic, UNTIMED).decoder();
    p.next = Position {
        order: 66,
        row: 253,
    };
    p.remaining.store(FINISHED, Ordering::Relaxed);
    for _ in 0..3 {
        p.begin_row();
    }
    assert_eq!(p.next, Position { order: 67, row: 0 });
    p.begin_row();
    assert_eq!(
        p.next,
        Position {
            order: ENDING,
            row: 1
        }
    );
    for _ in 0..85 {
        p.begin_row();
    }
    assert_eq!(
        p.next,
        Position {
            order: RESULTS,
            row: 0
        }
    );
}

/// One whole Classic cycle, the return to the loop and then the no-moves cue.
#[test]
#[ignore]
fn save_classic_music() {
    std::fs::create_dir_all("target/sounds").unwrap();
    let mut p = music(Theme::Classic, UNTIMED).decoder();
    let mut channels = [Vec::new(), Vec::new()];
    let frames = 600 * RATE;
    for i in 0..frames {
        if i == 583 * RATE {
            p.remaining.store(FINISHED, Ordering::Relaxed);
        }
        let fade = ((frames - i) as f32 / RATE as f32).min(1.);
        for (channel, sample) in channels.iter_mut().zip(p.frame()) {
            assert!(sample.is_finite() && sample.abs() < 0.6, "at {i}: {sample}");
            channel.push(sample * fade);
        }
    }
    std::fs::write("target/sounds/Classic.wav", synth::wav(&channels)).unwrap();
}

#[test]
fn poker_and_stratamax_loop_until_their_own_ending_and_then_stop() {
    for (theme, first, orders, rows, row_frames, ending, ending_rows) in [
        (Theme::Poker, POKER, 7, 128, 8400, POKER_ENDING, 32),
        (
            Theme::Stratamax,
            STRATAMAX,
            8,
            192,
            3936,
            STRATAMAX_ENDING,
            64,
        ),
    ] {
        let start = Position {
            order: first,
            row: 0,
        };
        let mut pos = Position::start(theme, UNTIMED);
        assert_eq!(pos, start);
        for _ in 0..orders * rows {
            assert_eq!(pos.quarter_samples(), row_frames * 4);
            pos.advance();
        }
        assert_eq!(pos, start);

        let mut p = music(theme, UNTIMED).decoder();
        p.begin_row();
        p.remaining.store(FINISHED, Ordering::Relaxed);
        for row in 2..=4 {
            p.begin_row();
            assert_eq!((p.next.order, p.next.row), (first, row));
        }
        p.begin_row();
        assert_eq!((p.next.order, p.next.row), (ending, 1));
        for _ in 1..ending_rows {
            p.begin_row();
        }
        assert_eq!(p.next.order, SILENCE);
        for _ in 0..1000 {
            p.begin_row();
        }
        assert_eq!(p.next.order, SILENCE);
    }
}

#[test]
fn a_fade_changes_the_held_note_of_its_channel_only() {
    let bank = Bank::default();
    let play = |channel| bank.play(channel, Instrument::Sub, 60, RATE, 64, false);
    let loudest = |voice: &mut Voice| {
        (0..RATE / 10).fold(0_f32, |peak, _| {
            let mut out = [0.; 2];
            voice.mix(&mut out, 0.);
            peak.max(out[0].abs())
        })
    };
    let mut voice = play(3);
    assert!(voice.is_held_on(3) && !voice.is_held_on(4));
    let before = loudest(&mut voice);
    voice.fade(16, 0);
    loudest(&mut voice);
    let after = loudest(&mut voice);
    assert!((0.2..0.3).contains(&(after / before)), "{before} {after}");
    voice.release();
    assert!(!voice.is_held_on(3));
}

/// A whole cycle, the return to its beginning and then the ending.
fn save_loop(name: &str, theme: Theme, seconds: u32) {
    std::fs::create_dir_all("target/sounds").unwrap();
    let mut p = music(theme, UNTIMED).decoder();
    let mut channels = [Vec::new(), Vec::new()];
    for i in 0..(seconds + 10) * RATE {
        if i == seconds * RATE {
            p.remaining.store(FINISHED, Ordering::Relaxed);
        }
        for (channel, sample) in channels.iter_mut().zip(p.frame()) {
            assert!(sample.is_finite() && sample.abs() < 0.6, "at {i}: {sample}");
            channel.push(sample);
        }
    }
    std::fs::write(format!("target/sounds/{name}.wav"), synth::wav(&channels)).unwrap();
}

#[test]
#[ignore]
fn save_poker_music() {
    save_loop("Poker", Theme::Poker, 176);
}

#[test]
#[ignore]
fn save_stratamax_music() {
    save_loop("Stratamax", Theme::Stratamax, 143);
}
