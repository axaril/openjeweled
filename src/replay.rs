//! Instant replays.
//!
//! The simulation is deterministic, so nothing is filmed: [`Session`] keeps a snapshot
//! for each recent second and a log of swaps, and a [`Replay`] re-runs the simulation
//! from a snapshot taken shortly before the move.

use crate::sim::{Event, MoveId, Sim, Swap, TICK_HZ};
use std::collections::VecDeque;

/// Points a single move, including its cascades, must score to earn a replay.
pub const AWESOME_POINTS: u32 = 300;

/// In ticks, as are the times below.
const SECOND: u64 = TICK_HZ as u64;
/// How far back a replay can reach. Longer chains lose their beginning.
const HISTORY: u64 = 120 * SECOND;
/// How much is shown before the move, and after its end.
const LEAD_IN: u64 = SECOND / 2;
const LEAD_OUT: u64 = SECOND / 2;

/// A game in progress, along with enough history to replay its latest moves.
pub struct Session {
    sim: Sim,
    /// One for each second, oldest first. Never empty.
    snapshots: VecDeque<Sim>,
    /// Accepted swaps, each with the tick it follows.
    swaps: VecDeque<(u64, Swap)>,
    /// The tick at which each move was made.
    move_starts: VecDeque<(u64, MoveId)>,
}

impl Session {
    pub fn new(seed: u64) -> Self {
        let sim = Sim::new(seed);
        Self {
            snapshots: VecDeque::from([sim.clone()]),
            sim,
            swaps: VecDeque::new(),
            move_starts: VecDeque::new(),
        }
    }

    pub fn sim(&self) -> &Sim {
        &self.sim
    }

    pub fn swap(&mut self, swap: Swap) -> bool {
        let id = self.sim.next_move_id();
        let accepted = self.sim.swap(swap);
        if accepted {
            self.swaps.push_back((self.sim.tick, swap));
            self.move_starts.push_back((self.sim.tick, id));
        }
        accepted
    }

    pub fn step(&mut self) -> Vec<Event> {
        let events = self.sim.step();
        // Swaps are logged against the tick they follow, so snapshots are taken here,
        // before any swap can be made on this tick.
        if self.sim.tick.is_multiple_of(SECOND) {
            self.snapshots.push_back(self.sim.clone());
            self.forget_old();
        }
        events
    }

    /// Drop what is too old for any replay. The oldest snapshot decides which swaps are kept.
    fn forget_old(&mut self) {
        let oldest = self.sim.tick.saturating_sub(HISTORY);
        while self.snapshots.len() > 1 && self.snapshots[0].tick < oldest {
            self.snapshots.pop_front();
        }
        let oldest = self.snapshots[0].tick;
        while self.swaps.front().is_some_and(|s| s.0 < oldest) {
            self.swaps.pop_front();
        }
        while self.move_starts.front().is_some_and(|s| s.0 < oldest) {
            self.move_starts.pop_front();
        }
    }

    /// A replay from just before `move_id` was made until now.
    pub fn replay_of(&self, move_id: MoveId) -> Replay {
        let started = self
            .move_starts
            .iter()
            .find(|(_, id)| *id == move_id)
            .map_or(0, |(tick, _)| *tick);
        let from = started.saturating_sub(LEAD_IN);
        let snapshot = self
            .snapshots
            .iter()
            .rfind(|s| s.tick <= from)
            .unwrap_or(&self.snapshots[0]);
        let mut replay = Replay {
            sim: snapshot.clone(),
            swaps: self
                .swaps
                .iter()
                .copied()
                .filter(|(tick, _)| *tick >= snapshot.tick)
                .collect(),
            end: self.sim.tick + LEAD_OUT,
        };
        // Skip from the snapshot to the lead-in.
        while replay.sim.tick < from {
            replay.step();
        }
        replay
    }
}

/// A part of a game being played again.
#[derive(Clone)]
pub struct Replay {
    sim: Sim,
    /// Swaps still to be made, each with the tick it follows.
    swaps: VecDeque<(u64, Swap)>,
    /// The tick at which to stop.
    end: u64,
}

impl Replay {
    pub fn sim(&self) -> &Sim {
        &self.sim
    }

    pub fn is_finished(&self) -> bool {
        self.sim.tick >= self.end
    }

    /// Make the swaps that are due, and advance by one tick.
    pub fn step(&mut self) -> Vec<Event> {
        while let Some(&(tick, swap)) = self.swaps.front()
            && tick <= self.sim.tick
        {
            self.sim.swap(swap);
            self.swaps.pop_front();
        }
        self.sim.step()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Play available moves at an interval, handing each finished move to `check`.
    fn play(seed: u64, ticks: u32, every: u32, mut check: impl FnMut(&Session, MoveId, u32)) {
        let mut session = Session::new(seed);
        for tick in 0..ticks {
            if tick % every == 0 {
                let moves = session.sim().available_moves();
                if let Some(&m) = moves.get(tick as usize % moves.len().max(1)) {
                    session.swap(m);
                }
            }
            for event in session.step() {
                if let Event::MoveFinished { move_id, points } = event {
                    check(&session, move_id, points);
                }
            }
        }
    }

    #[test]
    fn replays_reproduce_the_game_exactly() {
        let mut checked = 0;
        for seed in 0..5 {
            // Fast enough that moves overlap.
            play(seed, 40_000, 40, |session, move_id, _| {
                let mut replay = session.replay_of(move_id);
                while replay.sim().tick < session.sim().tick {
                    replay.step();
                }
                assert_eq!(replay.sim(), session.sim());
                assert!(!replay.is_finished());
                checked += 1;
            });
        }
        assert!(checked > 100);
    }

    /// Not a check of correctness: prints how often moves earn a replay, for tuning.
    /// `cargo test tuning -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn tuning() {
        let mut points: Vec<u32> = Vec::new();
        for seed in 0..10 {
            play(seed, 60_000, 180, |_, _, p| points.push(p));
        }
        for threshold in [200, 300, 400, 500, 600, 800, 1000] {
            let n = points.iter().filter(|&&p| p >= threshold).count();
            println!(
                "{threshold}+: 1 in {:.0} moves",
                points.len() as f64 / n as f64
            );
        }
        println!(
            "average {}",
            points.iter().sum::<u32>() / points.len() as u32
        );
    }
}
