//! The rules that only stratamax has: the bank of gems that moves are paid from, and that the game is over
//! once it is empty. The levels are those of classic, see `levels.rs`, but the board stays as it is between them.
//!
//! After `old_assets/endless_stratamax.md`. That is about one move at a time, but here they can overlap. Each is
//! charged and refunded for itself, and the bank is settled once all have come to rest. Until then a bank without
//! a gem only keeps new moves from being made.

use super::{ModeRules, Stage, SwapOutcome, levels::Levels, variant::Rules};
use crate::sim::{Event, Sim, TICK_HZ, board::Board, saving::SavedRules};

/// How many gems there are in the bank at first. There is no limit to it.
const FIRST_BANK: i32 = 30;
/// What each completed level adds.
const LEVEL_REWARD: i32 = 10;
/// What a move costs, besides one for each level.
const BASE_COST: u32 = 3;
/// How long the board is shown with an empty bank before the game is over, in ticks.
const OUTRO: u32 = (2.0 * TICK_HZ) as u32;

/// What a move costs on this level.
fn cost(level: u32) -> i32 {
    i32::try_from(level.saturating_add(BASE_COST)).unwrap_or(i32::MAX)
}

/// What a game of stratamax keeps track of besides the board.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(in crate::sim) struct Stratamax {
    pub(in crate::sim) levels: Levels,
    /// May be below zero until it is settled.
    pub(in crate::sim) bank: i32,
    /// The most it has been on this level, at the end of a tick.
    peak: i32,
    /// What it was before the last moves that changed it. None if there were none yet.
    before: Option<i32>,
    /// Whether it has changed since it was settled.
    is_open: bool,
    /// Ticks since it was settled without a gem left.
    empty: u32,
}

impl Stratamax {
    pub(in crate::sim) fn new() -> Self {
        Self::restore(1, 0, FIRST_BANK, FIRST_BANK)
    }

    /// Go on with a saved game. Its bank was settled, so if that is empty, only the ending is left.
    pub(in crate::sim) fn restore(level: u32, progress: u32, bank: i32, peak: i32) -> Self {
        Self {
            levels: Levels::new(level, progress),
            bank,
            peak: peak.max(bank),
            before: None,
            is_open: false,
            empty: u32::from(bank <= 0),
        }
    }

    fn change(&mut self, by: i32) {
        if !self.is_open {
            self.is_open = true;
            self.before = Some(self.bank);
        }
        self.bank = self.bank.saturating_add(by);
    }

    /// All moves have come to rest: reward the level if it is done, and only then see whether anything is
    /// left.
    fn settle(&mut self, events: &mut Vec<Event>) {
        self.is_open = false;
        if self.levels.is_done() {
            self.bank = self.bank.saturating_add(LEVEL_REWARD);
        }
        if self.bank <= 0 {
            self.empty = 1;
            events.push(Event::BankEmpty);
        }
    }
}

impl ModeRules for Stratamax {
    fn stage(&self) -> Stage {
        if self.empty > 0 {
            Stage::Ending
        } else if self.levels.is_done() || self.bank <= 0 {
            // Refunds, or the reward for the level, may still save it.
            Stage::Interlude
        } else {
            Stage::Playing
        }
    }

    fn step(&mut self, board: &mut Board, events: &mut Vec<Event>) {
        if self.empty > 0 {
            if self.empty < OUTRO {
                self.empty += 1;
                if self.empty == OUTRO {
                    events.push(Event::GameOver);
                }
            }
            return;
        }
        // Only now that this tick has both charged and refunded its moves.
        self.peak = self.peak.max(self.bank);
        if !board.is_idle() {
            return;
        }
        if self.is_open {
            self.settle(events);
            self.peak = self.peak.max(self.bank);
        }
        if self.empty == 0 && self.levels.is_done() {
            self.levels.wind_up(events);
        }
    }

    fn saved(&self) -> SavedRules {
        SavedRules::Stratamax {
            level: self.levels.level,
            progress: self.levels.progress,
            bank: self.bank,
            peak: self.peak,
        }
    }

    /// The next level would have begun if this one were done, unless the bank was empty.
    fn is_sound(&self) -> bool {
        self.levels.is_sound() && (self.bank <= 0 || !self.levels.is_done())
    }

    fn points(&mut self, base: u32) -> u32 {
        self.levels.points(base)
    }

    /// Each gem is worth one, however it was cleared.
    fn credit_gems(&mut self, count: u32) {
        self.change(count as i32);
    }

    /// Charge the moves that have turned out to be valid, once each. The level cannot have changed since they
    /// began, as the next one waits for them.
    fn after_swaps(&mut self, board: &mut Board, swaps: &[SwapOutcome], _events: &mut Vec<Event>) {
        for swap in swaps {
            let id = swap.move_id();
            let Some(active) = board.active.iter_mut().find(|m| m.id == id) else {
                continue;
            };
            // Of two matches made by one swap, the second may come later.
            if !std::mem::replace(&mut active.has_paid, true) {
                self.change(-cost(self.levels.level));
            }
        }
    }

    /// Between two levels, new gems wait for the next.
    fn ends_without_moves(&self) -> bool {
        self.levels.is_done()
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

    fn begin_level(&mut self) {
        self.peak = self.bank;
    }

    fn shuffles_between_levels(&self) -> bool {
        true
    }
}

/// The bank as it is shown.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Bank {
    /// Below zero while moves have yet to earn back what they cost.
    pub gems: i32,
    /// What the next move costs.
    pub cost: i32,
    /// The most gems there were on this level.
    pub peak: i32,
    /// By how much the moves under way have changed it so far, or else the last ones, rewards included.
    /// None before the first.
    pub change: Option<i32>,
    /// Whether that is all, as they have come to rest.
    pub is_settled: bool,
}

impl Sim {
    /// Only stratamax has one.
    pub fn bank(&self) -> Option<Bank> {
        match &self.rules {
            Rules::Stratamax(rules) => Some(Bank {
                gems: rules.bank,
                cost: cost(rules.levels.level),
                peak: rules.peak,
                change: rules.before.map(|before| rules.bank - before),
                is_settled: !rules.is_open,
            }),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::{
        tests::{PLAIN, board, colors, make_special, settle, swap},
        *,
    };

    fn game(rows: [&str; SIZE], level: u32, progress: u32, bank: i32) -> Sim {
        let mut sim = board(rows);
        sim.rules = Rules::Stratamax(Stratamax::restore(level, progress, bank, bank));
        sim
    }

    /// Makes the match in [`PLAIN`], and stops the tick it is cleared.
    fn match_three(sim: &mut Sim) {
        assert!(sim.swap(swap((6, 2), (7, 2))));
        while !sim.step().iter().any(|e| matches!(e, Event::Matched(_))) {}
    }

    /// Lets the board come to rest without any cascade.
    fn rest(sim: &mut Sim) -> Vec<Event> {
        let mut events = Vec::new();
        while !sim.is_idle() {
            // Refills could match by chance.
            let falling: Vec<Pos> = (sim.gems())
                .filter(|(p, gem)| gem.state == GemState::Free && !sim.is_at_rest(*p))
                .map(|(p, _)| p)
                .collect();
            for p in falling {
                sim.gem_mut(p).unwrap().color = (p.col + 3 * p.row) % 2 + 5 * (p.row % 2);
            }
            events.extend(sim.step());
        }
        events
    }

    #[test]
    fn a_move_costs_more_with_each_level_and_is_refunded_by_the_gem() {
        assert_eq!([1, 2, 3, 10].map(cost), [4, 5, 6, 13]);
        for (level, change) in [(1, -1), (2, -2), (5, -5)] {
            let mut sim = game(PLAIN, level, 0, 30);
            match_three(&mut sim);
            let bank = sim.bank().unwrap();
            assert_eq!((bank.gems, bank.change), (30 + change, Some(change)));
            assert!(!bank.is_settled && sim.accepts_moves());
        }
    }

    /// The bar is as long as the bank has been on this level.
    #[test]
    fn the_peak_is_the_most_of_the_level() {
        let peak = |sim: &Sim| sim.bank().unwrap().peak;
        let mut sim = game(PLAIN, 1, 0, 30);
        match_three(&mut sim);
        assert_eq!((sim.bank().unwrap().gems, peak(&sim)), (29, 30));
        // It grows with the bank, and is kept when that is saved.
        let mut sim = game(PLAIN, 1, 0, 30);
        make_special(&mut sim, 4, 4, SpecialKind::Hypercube);
        assert!(sim.swap(swap((4, 4), (4, 5))));
        sim.step();
        assert!(peak(&sim) > 30 && peak(&sim) == sim.bank().unwrap().gems);
        sim.rules = Rules::Stratamax(Stratamax::restore(1, 0, 20, 50));
        assert_eq!(peak(&Sim::restore(&sim.save().unwrap())), 50);
        // The next level starts over with what is left, the reward included.
        let mut sim = game(PLAIN, 1, 2_499, 30);
        sim.rules = Rules::Stratamax(Stratamax::restore(1, 2_499, 30, 90));
        match_three(&mut sim);
        rest(&mut sim);
        assert_eq!(peak(&sim), 90);
        assert!(sim.next_level());
        assert_eq!(peak(&sim), 39);
    }

    #[test]
    fn a_swap_without_a_match_is_free() {
        let mut sim = game(PLAIN, 1, 0, 1);
        assert!(sim.swap(swap((0, 0), (0, 1))));
        let events = settle(&mut sim);
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Event::SwapRejected { .. }))
        );
        let bank = sim.bank().unwrap();
        assert_eq!((bank.gems, bank.change), (1, None));
        assert!(sim.accepts_moves());
    }

    /// The level reward comes before the end. There is no limit.
    #[test]
    fn the_bank_is_settled_once_everything_rests() {
        // Level 3 costs 6 and the match returns 3. With this progress, it completes the level.
        let almost = 3_999;
        for (progress, bank, after) in [
            (0, 4, 1),
            (0, 3, 0),
            (0, 1, -2),
            (almost, 1, 8),
            (almost, 3, 10),
            (almost, 95, 102),
        ] {
            let mut sim = game(PLAIN, 3, progress, bank);
            match_three(&mut sim);
            assert_eq!(sim.bank().unwrap().gems, bank - 3);
            let is_waiting = bank <= 3 || progress > 0;
            assert_eq!(sim.stage() == Stage::Interlude, is_waiting);
            // Without cascades that depend on chance.
            let events = rest(&mut sim);
            let cascades = events.iter().filter(|e| matches!(e, Event::Matched(_)));
            assert_eq!(cascades.count(), 0);
            let settled = sim.bank().unwrap();
            assert_eq!((settled.gems, settled.is_settled), (after, true));
            assert_eq!(settled.change, Some(after - bank));
            let is_empty = events.contains(&Event::BankEmpty);
            assert_eq!(is_empty, after <= 0);
            assert_eq!(sim.stage() == Stage::Ending, is_empty);
            assert_eq!(events.contains(&Event::LevelDone), progress > 0);
            if is_empty {
                let later: Vec<Event> = (0..1_000).flat_map(|_| sim.step()).collect();
                assert_eq!(later, [Event::GameOver]);
            }
        }
    }

    #[test]
    fn a_reward_that_is_not_enough_does_not_save_the_game() {
        // Level 20 costs 23.
        let mut sim = game(PLAIN, 20, 16_749, 1);
        match_three(&mut sim);
        let events = rest(&mut sim);
        assert!(events.contains(&Event::BankEmpty) && !events.contains(&Event::LevelDone));
        assert_eq!(sim.bank().unwrap().gems, 1 - 23 + 3 + 10);
        assert!(!sim.next_level() && !sim.is_level_over());
        // It is not rewarded again when it is gone on with.
        let saved = sim.save().unwrap();
        assert!(saved.is_sound());
        let mut restored = Sim::restore(&saved);
        let later: Vec<Event> = (0..1_000).flat_map(|_| restored.step()).collect();
        assert_eq!(later, [Event::GameOver]);
        assert_eq!(restored.save(), Some(saved));
    }

    #[test]
    fn the_gems_are_shuffled_between_levels() {
        let mut sim = game(PLAIN, 1, 2_499, 30);
        make_special(&mut sim, 0, 7, SpecialKind::Lightning);
        match_three(&mut sim);
        rest(&mut sim);
        while !sim.is_level_over() {
            sim.step();
        }
        let places = |sim: &Sim| -> Vec<_> { sim.gems().map(|(p, gem)| (p, gem.id)).collect() };
        // Which gems there are, wherever they lie.
        let gems = |sim: &Sim| {
            let gems = sim.gems();
            let mut gems: Vec<_> = gems
                .map(|(_, gem)| (gem.id, gem.color, gem.is_lightning()))
                .collect();
            gems.sort_unstable_by_key(|gem| gem.0);
            gems
        };
        let (before, kept) = (places(&sim), gems(&sim));
        assert!(kept.iter().any(|gem| gem.2));
        assert_eq!(sim.bank().unwrap().cost, 4);
        assert!(sim.next_level() && !sim.next_level());
        assert_ne!(places(&sim), before);
        assert_eq!(gems(&sim), kept);
        let bank = sim.bank().unwrap();
        assert_eq!((sim.level(), bank.gems, bank.cost), (Some(2), 39, 5));
        assert_eq!(sim.level_progress(), Some(0.0));
    }

    /// Two moves at once, with whatever cascades follow. The tallies of compliments count the same gems.
    #[test]
    fn overlapping_moves_are_each_charged_once() {
        let mut pairs = 0;
        for seed in 0..60 {
            let mut sim = Sim::new(seed, Variant::Stratamax);
            settle(&mut sim);
            // The second swap is made while the first is under way.
            let mut rejected = 0;
            let mut cleared = [0; 2];
            let mut has_specials = false;
            let mut tick = 0;
            while tick < 10 || !sim.is_idle() {
                if [0, 9].contains(&tick)
                    && let Some(swap) = sim.suggest_move()
                {
                    assert!(sim.swap(swap));
                }
                for event in sim.step() {
                    rejected += i32::from(matches!(event, Event::SwapRejected { .. }));
                    if let Event::Matched(m) = event {
                        cleared[m.cause.move_id as usize] += m.cells.len() as i32;
                        has_specials |= !m.specials.is_empty();
                    }
                }
                tick += 1;
            }
            // A special gem may go off, which clears more than the matches.
            if has_specials || sim.stage() != Stage::Playing {
                continue;
            }
            let moves = sim.next_move_id() as i32;
            pairs += i32::from(moves - rejected == 2);
            let change = cleared.iter().sum::<i32>() - 4 * (moves - rejected);
            assert_eq!(sim.bank().unwrap().change, Some(change), "{seed}");
        }
        assert!(pairs > 10, "{pairs}");
    }

    /// Also if it became a special gem, and then went off in the same move.
    #[test]
    fn a_gem_is_credited_once_for_each_move() {
        let mut sim = game(PLAIN, 1, 0, 30);
        let p = Pos::new(0, 0);
        let mut credit = |move_id| sim.credit_to(&[p], move_id);
        assert_eq!([credit(1), credit(1), credit(2)], [1, 0, 1]);
    }

    #[test]
    fn a_hypercube_is_charged_and_refunded_with_all_it_destroys() {
        let mut sim = game(PLAIN, 1, 0, 30);
        make_special(&mut sim, 4, 4, SpecialKind::Hypercube);
        let color = sim.gem(Pos::new(4, 5)).unwrap().color;
        let count = colors(&sim).into_iter().flatten();
        let count = count.filter(|other| *other == Some(color)).count() as i32;
        assert!(sim.swap(swap((4, 4), (4, 5))));
        sim.step();
        assert_eq!(sim.bank().unwrap().gems, 30 - 4 + 1 + count);
    }
}
