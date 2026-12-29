//! The rules that only classic has: that the gems are shuffled between its levels, see `levels.rs`, and that the
//! game is over once there is no move left.

use super::{ModeRules, Stage, levels::Levels};
use crate::sim::{Event, TICK_HZ, board::Board, saving::SavedRules};

/// How long the board is shown after that before the game is over, in ticks.
const OUTRO: u32 = (2.0 * TICK_HZ) as u32;

/// What a game of classic keeps track of besides the board.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(in crate::sim) struct Classic {
    pub(in crate::sim) levels: Levels,
    /// Ticks since the board came to rest without a move.
    stuck: u32,
}

impl Classic {
    pub(in crate::sim) fn new(level: u32, progress: u32) -> Self {
        Self {
            levels: Levels::new(level, progress),
            stuck: 0,
        }
    }

    fn is_stuck(&self) -> bool {
        self.stuck > 0
    }
}

impl ModeRules for Classic {
    fn stage(&self) -> Stage {
        if self.levels.is_done() {
            Stage::Interlude
        } else if self.is_stuck() {
            Stage::Ending
        } else {
            Stage::Playing
        }
    }

    fn step(&mut self, board: &mut Board, events: &mut Vec<Event>) {
        if self.levels.is_done() {
            // It does not matter whether there is a move left, as the shuffle brings some.
            if board.is_idle() {
                self.levels.wind_up(events);
            }
        } else if self.is_stuck() {
            if self.stuck < OUTRO {
                self.stuck += 1;
                if self.stuck == OUTRO {
                    events.push(Event::GameOver);
                }
            }
        } else if board.is_idle() && board.lacks_moves() {
            self.stuck = 1;
            events.push(Event::NoMoves);
        }
    }

    fn saved(&self) -> SavedRules {
        SavedRules::Classic {
            level: self.levels.level,
            progress: self.levels.progress,
        }
    }

    /// The next level would have begun if this one were done.
    fn is_sound(&self) -> bool {
        self.levels.is_sound() && !self.levels.is_done()
    }

    fn points(&mut self, base: u32) -> u32 {
        self.levels.points(base)
    }

    /// Only the first level is sure to go on until it is done.
    fn always_leaves_a_move(&self) -> bool {
        self.levels.level == 1
    }

    fn ends_without_moves(&self) -> bool {
        true
    }

    fn offers_replays(&self) -> bool {
        true
    }

    fn levels(&self) -> Option<&Levels> {
        Some(&self.levels)
    }

    fn levels_mut(&mut self) -> Option<&mut Levels> {
        Some(&mut self.levels)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::{
        board::matching::has_move,
        modes::{blitz::BLITZ_TIME, variant::Rules},
        tests::{PLAIN, board, colors, matches, settle, swap},
        *,
    };

    #[test]
    fn a_level_ends_once_its_progress_is_made() {
        // The first match on level 4, which is worth 50, after this much progress. Then all that follows.
        let play = |progress| {
            let mut sim = board(PLAIN);
            sim.rules = Rules::Classic(Classic::new(4, progress));
            assert!(sim.swap(swap((6, 2), (7, 2))));
            loop {
                let events = sim.step();
                if let [first] = matches(&events)[..] {
                    assert_eq!((first.points, sim.score), (200, 200), "times the level");
                    let is_done = sim.stage() == Stage::Interlude;
                    assert_ne!(sim.accepts_moves(), is_done);
                    return (sim, is_done);
                }
            }
        };
        let state = |sim: &Sim| match sim.rules {
            Rules::Classic(classic) => (classic.levels.level, classic.levels.progress),
            _ => unreachable!(),
        };
        for (before, after) in [(0, 50), (4_699, 4_749)] {
            let (mut sim, is_done) = play(before);
            assert!(!is_done && !sim.next_level());
            assert_eq!(state(&sim), (4, after), "progress is not multiplied");
        }
        for progress in [4_700, 4_740] {
            let (mut sim, is_done) = play(progress);
            assert!(is_done && !sim.next_level(), "the match has yet to clear");
            let later = settle(&mut sim);
            assert!(!sim.is_level_over(), "it is shown for a moment");
            let done = later.iter().filter(|e| **e == Event::LevelDone).count();
            assert!(done == 1 && later.last() == Some(&Event::LevelDone));
            // It waits for as long as it takes.
            let waiting: Vec<Event> = (0..1_000).flat_map(|_| sim.step()).collect();
            assert!(waiting.is_empty() && sim.is_level_over());
            assert!(sim.available_moves().is_empty() && sim.save().unwrap().level() == Some(5));
            let score = sim.score;
            let saved = sim.save();
            assert!(sim.next_level() && !sim.next_level());
            assert_eq!(state(&sim), (5, 0), "nothing is carried over");
            assert_eq!((sim.score, sim.save()), (score, saved));
            assert!(sim.accepts_moves() && sim.has_low_moves());
            assert!((0..1_000).all(|_| sim.step().is_empty()), "nothing matches");
        }
    }

    #[test]
    fn classic_has_no_time_limit() {
        let mut sim = Sim::new(3, Variant::Classic);
        for _ in 0..2 * BLITZ_TIME {
            let events = sim.step();
            assert!(!events.contains(&Event::TimeUp) && !events.contains(&Event::GameOver));
        }
        assert!(sim.time_left().is_none() && sim.accepts_moves());
    }

    /// Moves are made at random, not always the best, until each game ends by itself.
    #[test]
    fn games_of_classic_end_only_without_a_move() {
        let mut ended = 0;
        for seed in 0..20 {
            let mut sim = Sim::new(seed, Variant::Classic);
            for _ in 0..60_000 {
                sim.next_level();
                if sim.is_settled()
                    && let Some(swap) = sim.suggest_move()
                {
                    sim.swap(swap);
                }
                let events = sim.step();
                assert!(!events.contains(&Event::Shuffled));
                if events.contains(&Event::NoMoves) {
                    assert!(sim.is_idle() && !has_move(&colors(&sim)) && !sim.has_hypercube());
                    assert!(
                        sim.level() > Some(1),
                        "the first level always leaves a move"
                    );
                    ended += 1;
                    break;
                }
            }
        }
        assert!(ended > 0);
    }

    #[test]
    fn classic_has_no_speed_bonus() {
        let mut sim = Sim::new(5, Variant::Classic);
        for _ in 0..20_000 {
            if let Some(swap) = sim.suggest_move() {
                sim.swap(swap);
            }
            let events = sim.step();
            assert!(!events.iter().any(|e| matches!(e, Event::SpeedBonus { .. })));
        }
        assert!(sim.speed_bonus() == 0 && sim.ignition().is_none() && !sim.is_blazing());
    }
}
