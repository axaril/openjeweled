//! The rules that only classic has: its levels, and that the game is over once there is no move left.
//!
//! A level is over once the board has come to rest after its progress is made. The simulation then waits
//! for [`Sim::next_level`], which `game` calls while the board is out of sight, as it shuffles the gems.
//!
//! The levels are after `old_assets/classic-level-threshold.md`. In the original, progress also grows
//! more slowly the more a move has scored already. How much is not known, so here it does not.

use super::{ModeRules, Stage, variant::Rules};
use crate::sim::{Event, SavedSim, Sim, TICK_HZ, board::Board, saving::SavedRules};

/// How long the board is shown after that before the game is over, in ticks.
const OUTRO: u32 = (2.0 * TICK_HZ) as u32;
/// The same for the end of a level. A replay of the last move ends sooner, see `LEAD_OUT` in
/// `game/replay.rs`.
const LEVEL_OUTRO: u32 = (0.75 * TICK_HZ) as u32;

/// The progress needed to finish the first level, and how much more each one after it takes.
const FIRST_LEVEL: u32 = 2_500;
const LEVEL_STEP: u32 = 750;

/// The progress needed to finish `level`, the first of which is 1.
pub(in crate::sim) fn progress_needed(level: u32) -> u32 {
    FIRST_LEVEL.saturating_add(LEVEL_STEP.saturating_mul(level.saturating_sub(1)))
}

/// What a game of classic keeps track of besides the board.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(in crate::sim) struct Classic {
    /// From 1. All points are multiplied by it.
    pub(in crate::sim) level: u32,
    /// The points scored on this level, before they are multiplied.
    pub(in crate::sim) progress: u32,
    /// Ticks since the board came to rest without a move.
    stuck: u32,
    /// Ticks since the board came to rest with the level done.
    done: u32,
}

impl Classic {
    pub(in crate::sim) fn new(level: u32, progress: u32) -> Self {
        Self {
            level,
            progress,
            stuck: 0,
            done: 0,
        }
    }

    fn is_stuck(&self) -> bool {
        self.stuck > 0
    }

    /// Whether the progress for this level is made. Nothing more can be swapped on it.
    fn is_done(&self) -> bool {
        self.progress >= progress_needed(self.level)
    }
}

impl ModeRules for Classic {
    fn stage(&self) -> Stage {
        if self.is_done() {
            Stage::Interlude
        } else if self.is_stuck() {
            Stage::Ending
        } else {
            Stage::Playing
        }
    }

    fn step(&mut self, board: &mut Board, events: &mut Vec<Event>) {
        if self.is_done() {
            // It does not matter whether there is a move left, as the shuffle brings some.
            if board.is_idle() && self.done < LEVEL_OUTRO {
                if self.done == 0 {
                    events.push(Event::LevelDone);
                }
                self.done += 1;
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
            level: self.level,
            progress: self.progress,
        }
    }

    /// The next level would have begun if this one were done.
    fn is_sound(&self) -> bool {
        self.level >= 1 && !self.is_done()
    }

    fn points(&mut self, base: u32) -> u32 {
        self.progress += base;
        base * self.level
    }

    /// Only the first level is sure to go on until it is done.
    fn always_leaves_a_move(&self) -> bool {
        self.level == 1
    }

    fn ends_without_moves(&self) -> bool {
        true
    }

    fn offers_replays(&self) -> bool {
        true
    }
}

impl Rules {
    fn level(&self) -> Option<u32> {
        match self {
            Self::Classic(classic) => Some(classic.level),
            _ => None,
        }
    }
}

impl SavedSim {
    /// Only classic has levels.
    pub fn level(&self) -> Option<u32> {
        self.rules().level()
    }
}

impl Sim {
    /// Only classic has levels. The first is 1.
    pub fn level(&self) -> Option<u32> {
        self.rules.level()
    }

    /// How much of the progress for this level is made, from 0 to 1. Only classic has levels.
    pub fn level_progress(&self) -> Option<f32> {
        match &self.rules {
            Rules::Classic(classic) => {
                let needed = progress_needed(classic.level);
                Some((classic.progress as f32 / needed as f32).min(1.0))
            }
            _ => None,
        }
    }

    /// Whether the level is over, and has been shown for long enough.
    pub fn is_level_over(&self) -> bool {
        matches!(&self.rules, Rules::Classic(classic) if classic.done == LEVEL_OUTRO)
    }

    /// Shuffle the board and begin the next level. Does nothing, and returns false, unless this one is done
    /// and everything has come to rest.
    pub fn next_level(&mut self) -> bool {
        let Rules::Classic(classic) = self.rules else {
            return false;
        };
        if !classic.is_done() || !self.is_idle() {
            return false;
        }
        // What is left over does not count for the next level.
        self.rules = Rules::Classic(Classic::new(classic.level + 1, 0));
        self.shuffle();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::{
        board::matching::has_move,
        modes::blitz::BLITZ_TIME,
        tests::{PLAIN, board, colors, matches, settle, swap},
        *,
    };

    #[test]
    fn levels() {
        for (level, needed) in [
            (1, 2_500),
            (2, 3_250),
            (4, 4_750),
            (20, 16_750),
            (100, 76_750),
        ] {
            assert_eq!(progress_needed(level), needed);
        }
    }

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
            Rules::Classic(classic) => (classic.level, classic.progress),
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
