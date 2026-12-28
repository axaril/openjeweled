//! Blitz: as many points as possible in a minute. The multiplier is in `combo.rs`, and all else in `timed.rs`.

use super::{
    ModeRules, Stage, SwapOutcome,
    combo::Combo,
    timed::{TIMED_FACTOR, Timed},
    variant::Rules,
};
use crate::sim::{Event, Sim, TICK_HZ, board::Board, saving::SavedRules};

/// How long a game lasts, in ticks.
pub(in crate::sim) const BLITZ_TIME: u32 = 60 * TICK_HZ as u32;

/// What a game of blitz keeps track of besides the board.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(in crate::sim) struct Blitz {
    pub(in crate::sim) timed: Timed,
    pub(in crate::sim) combo: Combo,
}

impl Blitz {
    pub(in crate::sim) fn new() -> Self {
        Self {
            timed: Timed::new(BLITZ_TIME),
            combo: Combo::default(),
        }
    }
}

impl ModeRules for Blitz {
    fn stage(&self) -> Stage {
        self.timed.stage()
    }

    fn step(&mut self, board: &mut Board, events: &mut Vec<Event>) {
        // Once the time is up it stays as it is, for the last moves and the final hurrah.
        if self.stage() == Stage::Playing {
            self.combo.apply_events(events);
        }
        self.timed.step(board, events);
    }

    fn saved(&self) -> SavedRules {
        SavedRules::Timed {
            time_left: self.timed.time_left(),
            speed: self.timed.speed.saved(),
            alchemy: None,
            combo: Some(self.combo),
        }
    }

    fn is_sound(&self) -> bool {
        self.timed.is_sound(BLITZ_TIME) && self.combo.is_sound()
    }

    fn points(&mut self, base: u32) -> u32 {
        base * TIMED_FACTOR * self.combo.multiplier()
    }

    fn after_swaps(&mut self, board: &mut Board, swaps: &[SwapOutcome], events: &mut Vec<Event>) {
        let factor = self.combo.multiplier();
        self.timed.credit_swaps(factor, board, swaps, events);
    }

    fn multiplier(&self) -> Option<u32> {
        Some(self.combo.multiplier())
    }

    fn timed(&self) -> Option<&Timed> {
        Some(&self.timed)
    }

    #[cfg(test)]
    fn timed_mut(&mut self) -> Option<&mut Timed> {
        Some(&mut self.timed)
    }
}

impl Sim {
    /// How many matches have been made towards the next multiplier, and how many it takes. Only in blitz.
    pub fn combo_progress(&self) -> Option<(u32, u32)> {
        match &self.rules {
            Rules::Blitz(blitz) => Some(blitz.combo.progress()),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::sim::{
        tests::{blitz_board, matches, settle, swap},
        *,
    };

    #[test]
    fn matches_without_a_mistake_raise_what_all_points_are_multiplied_by() {
        let mut sim = Sim::new(7, Variant::Blitz);
        let (mut made, mut raised) = (0, Vec::new());
        while sim.multiplier() < Some(3) {
            if let Some(swap) = sim.suggest_move() {
                sim.swap(swap);
            }
            let before = sim.multiplier().unwrap();
            let events = sim.step();
            assert!(!events.contains(&Event::TimeUp));
            for m in matches(&events) {
                assert_eq!(m.points % (250 * before), 0);
                made += 1;
            }
            raised.extend(events.iter().filter_map(|event| match event {
                Event::MultiplierRaised { multiplier } => Some((*multiplier, made)),
                _ => None,
            }));
            // Some may be made at once.
            assert!(!events.contains(&Event::SwapRejected { was_spoiled: false }));
        }
        assert_eq!(raised.len(), 2);
        assert!(raised[0].0 == 2 && (4..8).contains(&raised[0].1));
        assert!(raised[1].0 == 3 && (12..16).contains(&raised[1].1));
    }

    #[test]
    fn swaps_that_match_nothing_are_mistakes() {
        let mut sim = blitz_board(false);
        assert!(sim.swap(swap((7, 2), (6, 2))));
        settle(&mut sim);
        assert!(sim.combo_progress() > Some((0, 4)));
        let wasted = swap((0, 0), (0, 1));
        let good = sim.available_moves();
        assert!(!good.contains(&wasted) && !good.contains(&swap((0, 1), (0, 0))));
        assert!(sim.swap(wasted));
        assert!(settle(&mut sim).contains(&Event::SwapRejected { was_spoiled: false }));
        assert_eq!(
            (sim.multiplier(), sim.combo_progress()),
            (Some(1), Some((0, 4)))
        );
    }
}
