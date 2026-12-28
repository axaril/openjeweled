//! What must hold for every way to play. A new one is in [`Variant::ALL`], and so in all of these.

use super::{classic::Classic, variant::Rules};
use crate::sim::{
    board::matching::{Colors, has_match, has_move},
    tests::{colors, settle, swap},
    *,
};

/// Play at random, also while gems fall, and hand each tick with its events to `check`. Ends with the game, or after
/// so many ticks.
fn play(sim: &mut Sim, every: u64, ticks: u32, mut check: impl FnMut(&Sim, &[Event])) {
    let mut rng = Rng::new(every);
    for _ in 0..ticks {
        sim.next_level();
        if sim.tick.is_multiple_of(every) {
            let moves = sim.available_moves();
            if !moves.is_empty() {
                assert!(sim.swap(moves[rng.next() as usize % moves.len()]));
            }
        }
        let events = sim.step();
        check(sim, &events);
        if events.contains(&Event::GameOver) {
            return;
        }
    }
}

#[test]
fn moves_are_taken_only_while_playing() {
    for variant in Variant::ALL {
        for every in [17, 61] {
            let mut sim = Sim::new(every, variant);
            assert_eq!(sim.variant(), variant);
            play(&mut sim, every, 30_000, |sim, events| {
                assert_eq!(sim.accepts_moves(), sim.stage() == Stage::Playing);
                if !sim.accepts_moves() {
                    assert!(sim.available_moves().is_empty(), "{variant:?}");
                }
                // What ends stays ended.
                if events.contains(&Event::GameOver) {
                    assert_eq!(sim.stage(), Stage::Ending, "{variant:?}");
                }
            });
        }
    }
}

#[test]
fn a_game_is_over_once_and_for_all() {
    for variant in Variant::ALL {
        let mut sim = Sim::new(5, variant);
        let mut is_over = false;
        // Too slowly to go on earning time in alchemy blitz.
        play(&mut sim, 1_000, 400_000, |_, events| {
            is_over |= events.contains(&Event::GameOver);
        });
        // That may go on for as long as there is a move.
        if !is_over {
            assert!(sim.rules.mode().ends_without_moves(), "{variant:?}");
            continue;
        }
        let score = sim.score;
        assert!((0..2_000).all(|_| sim.step().is_empty()), "{variant:?}");
        assert_eq!((sim.score, sim.stage()), (score, Stage::Ending));
    }
}

#[test]
fn the_board_stays_whole() {
    for variant in Variant::ALL {
        for seed in 0..4 {
            let mut sim = Sim::new(seed, variant);
            play(&mut sim, 17, 20_000, |sim, _| {
                for col in 0..SIZE {
                    let mut last = f32::MIN;
                    for row in 0..SIZE {
                        if let Some(gem) = sim.gem(Pos::new(row, col)) {
                            assert!(gem.y <= row as f32 && gem.y - last > 0.999);
                            last = gem.y;
                        }
                    }
                }
            });
        }
    }
}

/// What is saved is sound, and comes back as the same game.
#[test]
fn every_state_that_is_saved_can_be_restored() {
    for variant in Variant::ALL {
        let mut sim = Sim::new(8, variant);
        play(&mut sim, 40, 20_000, |sim, _| {
            if !sim.tick.is_multiple_of(501) {
                return;
            }
            let saved = sim.save().unwrap();
            assert!(saved.is_sound() && saved.variant() == variant);
            assert_eq!(Sim::restore(&saved).save(), Some(saved));
        });
    }
}

/// The top two rows are new, and nothing below them can be matched.
#[test]
fn refills_leave_a_move_except_in_the_later_levels_of_classic() {
    let new: Vec<Pos> = positions().filter(|p| p.row < 2).collect();
    let refills = |rules| {
        let mut sim = Sim::new(1, Variant::Classic);
        sim.rules = rules;
        let boards: Vec<Colors> = (0..500)
            .map(|_| {
                for p in positions() {
                    sim.gem_mut(p).unwrap().color = (p.col + 2 * p.row) % COLORS;
                }
                let before = colors(&sim);
                assert!(!has_move(&before));
                let leaves_a_move = sim.rules.mode().always_leaves_a_move();
                sim.draw_colors(&new, Batch::Refill { leaves_a_move });
                let after = colors(&sim);
                assert_eq!(before[2..], after[2..], "only new gems change");
                after
            })
            .collect();
        assert!(boards.iter().any(has_match), "cascades may go on");
        boards.iter().filter(|board| !has_move(board)).count()
    };
    for variant in Variant::ALL {
        assert_eq!(refills(Rules::new(variant)), 0, "{variant:?}");
    }
    assert!(refills(Rules::Classic(Classic::new(2, 0))) > 0);
}

#[test]
fn a_board_without_a_move_gets_new_gems_unless_the_rules_end_the_game() {
    for seed in 0..COLORS as u64 * 3 {
        for variant in Variant::ALL {
            let mut sim = Sim::new(seed, variant);
            settle(&mut sim);
            while !sim.accepts_moves() {
                sim.step();
            }
            assert!(
                sim.prepare(Setup::Special(SpecialKind::Hypercube))
                    .is_some()
            );
            assert!(sim.prepare(Setup::Stuck).is_none());
            assert!(!has_match(&colors(&sim)) && !has_move(&colors(&sim)));
            let first = sim.step();
            if !sim.rules.mode().ends_without_moves() {
                assert_eq!(first, [Event::Shuffled]);
                assert!(sim.suggest_move().is_some());
                continue;
            }
            assert_eq!(first, [Event::NoMoves]);
            assert!(!sim.accepts_moves() && !sim.swap(swap((0, 0), (0, 1))));
            assert!(sim.prepare(Setup::Line(4)).is_none());
            let later: Vec<Event> = (0..1000).flat_map(|_| sim.step()).collect();
            assert_eq!(later, [Event::GameOver], "once, and nothing after it");
        }
    }
}
