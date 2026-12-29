//! The multiplier of blitz, which grows with the matches made without a mistake: a swap that matches
//! nothing. One that lost its match to something else on the way is not a mistake.

use crate::sim::Event;
use serde::{Deserialize, Serialize};

const TOP_MULTIPLIER: u32 = 10;

/// How many matches fill the meter of this multiplier.
fn goal(multiplier: u32) -> u32 {
    match multiplier {
        1 => 4,
        2 => 8,
        3 => 16,
        4..6 => 24,
        _ => 32
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub(in crate::sim) struct Combo {
    multiplier: u32,
    /// Made towards the next multiplier. Stays at the goal once the highest is full.
    matches: u32,
    /// Whether there was a mistake, and no match since. The next one lowers the multiplier.
    has_slipped: bool,
}

impl Default for Combo {
    fn default() -> Self {
        Self {
            multiplier: 1,
            matches: 0,
            has_slipped: false,
        }
    }
}

impl Combo {
    pub(in crate::sim) fn multiplier(&self) -> u32 {
        self.multiplier
    }

    /// How many matches have been made towards the next multiplier, and how many it takes.
    pub(in crate::sim) fn progress(&self) -> (u32, u32) {
        (self.matches, goal(self.multiplier))
    }

    /// Whether there can be such a state. One read from a file may hold anything.
    pub(in crate::sim) fn is_sound(&self) -> bool {
        let is_top = self.multiplier == TOP_MULTIPLIER;
        let goal = goal(self.multiplier);
        (1..=TOP_MULTIPLIER).contains(&self.multiplier)
            && (self.matches < goal || is_top && self.matches == goal)
            && !(self.has_slipped && self.matches > 0)
    }

    /// Count the matches and mistakes of a tick, cascades included. Adds what comes of it to `events`.
    pub(in crate::sim) fn apply_events(&mut self, events: &mut Vec<Event>) {
        for i in 0..events.len() {
            match events[i] {
                Event::Matched(_) => {
                    if self.add_match() {
                        events.push(Event::MultiplierRaised {
                            multiplier: self.multiplier,
                        });
                    }
                }
                Event::SwapRejected { was_spoiled: false } => self.slip(),
                _ => {}
            }
        }
    }

    /// Returns whether it has raised the multiplier.
    fn add_match(&mut self) -> bool {
        self.has_slipped = false;
        let goal = goal(self.multiplier);
        self.matches = (self.matches + 1).min(goal);
        if self.matches < goal || self.multiplier == TOP_MULTIPLIER {
            return false;
        }
        self.multiplier += 1;
        self.matches = 0;
        true
    }

    /// The first mistake costs the matches made towards the next multiplier, and each one right after it a
    /// multiplier.
    fn slip(&mut self) {
        if self.has_slipped {
            self.multiplier = (self.multiplier - 1).max(1);
        }
        self.matches = 0;
        self.has_slipped = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn after(matches: u32) -> Combo {
        let mut combo = Combo::default();
        for _ in 0..matches {
            combo.add_match();
            assert!(combo.is_sound());
        }
        combo
    }

    #[test]
    fn each_multiplier_takes_its_number_of_matches() {
        let mut total = 0;
        for (multiplier, goal) in [4, 8, 16, 24, 24, 32, 32, 32, 32].into_iter().enumerate() {
            let multiplier = multiplier as u32 + 1;
            assert_eq!(after(total).multiplier(), multiplier);
            assert_eq!(after(total).progress(), (0, goal));
            total += goal;
            assert_eq!(after(total - 1).multiplier(), multiplier);
        }
        assert_eq!(after(total).multiplier(), 10);
        // The highest fills up and stays full.
        assert_eq!(after(total + 31).progress(), (31, 32));
        for more in [32, 100] {
            let top = after(total + more);
            assert_eq!((top.multiplier(), top.progress()), (10, (32, 32)));
        }
    }

    #[test]
    fn a_mistake_costs_the_progress_and_another_the_multiplier() {
        let mut combo = after(4 + 8 + 5);
        for multiplier in [3, 2, 1, 1] {
            combo.slip();
            assert_eq!((combo.multiplier(), combo.matches), (multiplier, 0));
            assert!(combo.is_sound());
        }
    }

    #[test]
    fn a_spoiled_swap_changes_nothing() {
        let mut combo = after(4 + 5);
        let before = combo;
        combo.apply_events(&mut vec![Event::SwapRejected { was_spoiled: true }]);
        assert_eq!(combo, before);
        combo.apply_events(&mut vec![Event::SwapRejected { was_spoiled: false }]);
        assert_eq!((combo.multiplier(), combo.matches), (2, 0));
    }

    #[test]
    fn a_match_between_two_mistakes_saves_the_multiplier() {
        let mut combo = after(4);
        for _ in 0..3 {
            combo.slip();
            combo.add_match();
        }
        assert_eq!((combo.multiplier(), combo.matches), (2, 1));
    }
}
