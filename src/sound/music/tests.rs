use super::*;
use crate::sim::{Event, TICK_HZ, Variant};

fn player(seconds: u32) -> Player {
    Music {
        bank: Arc::new(Bank::default()),
        remaining: Arc::new(AtomicU32::new(seconds * TICK_HZ as u32)),
    }
    .decoder()
}

#[test]
fn only_timed_games_play_from_go_to_time_up() {
    assert_eq!(clock(&Sim::new(7, Variant::Classic)), None);
    for variant in [Variant::Blitz, Variant::Alchemy] {
        let mut sim = Sim::new(7, variant);
        assert_eq!(clock(&sim), None);
        while sim.is_starting() {
            let events = sim.step();
            assert_eq!(clock(&sim).is_some(), events.contains(&Event::Started));
        }
        assert_eq!(clock(&sim), sim.time_left());
        while clock(&sim) != Some(TIME_UP) {
            let events = sim.step();
            assert_eq!(
                clock(&sim) == Some(TIME_UP),
                events.contains(&Event::TimeUp)
            );
        }
    }
}

#[test]
fn both_loops_keep_the_tracker_tempo() {
    let mut pos = Position::start(60 * TICK_HZ as u32);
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
    let mut pos = Position::start(TIME_UP);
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
    p.remaining.store(TIME_UP, Ordering::Relaxed);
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
    for (i, &parts) in score::ORDERS.iter().enumerate() {
        let order = INTRO + i as u8;
        if order == 21 {
            continue;
        }
        for &(channel, notes) in parts {
            assert!((1..=20).contains(&channel));
            assert!(notes.windows(2).all(|n| n[0].0 < n[1].0));
            for &(row, _, pitch, length, level) in notes {
                assert!(pitch < 128 && length > 0 && row + length <= 128 && level <= 64);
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
                    .map_or(TIME_UP, |left| left * TICK_HZ as u32 / RATE);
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
