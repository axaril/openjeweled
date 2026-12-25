//! Instant replays.
//!
//! The simulation is deterministic, so nothing is filmed: [`Session`] keeps a snapshot
//! for each recent second and a log of inputs, and a [`Replay`] re-runs the simulation
//! from a snapshot taken shortly before the move.

use crate::sim::{Event, MoveId, Setup, Sim, Swap, TICK_HZ, Variant};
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

/// Anything done to the simulation from outside.
#[derive(Clone, Copy)]
enum Input {
    Swap(Swap),
    /// In debug mode.
    Prepare(Setup),
}

/// A game in progress, along with enough history to replay its latest moves.
pub struct Session {
    sim: Sim,
    /// One for each second, oldest first. Never empty.
    snapshots: VecDeque<Sim>,
    /// Accepted inputs, each with the tick it follows.
    inputs: VecDeque<(u64, Input)>,
    /// The tick at which each move was made.
    move_starts: VecDeque<(u64, MoveId)>,
}

impl Session {
    pub fn new(seed: u64, variant: Variant) -> Self {
        Self::resume(Sim::new(seed, variant))
    }

    /// Go on with a game. What came before cannot be replayed.
    pub fn resume(sim: Sim) -> Self {
        Self {
            snapshots: VecDeque::from([sim.clone()]),
            sim,
            inputs: VecDeque::new(),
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
            self.inputs.push_back((self.sim.tick, Input::Swap(swap)));
            self.move_starts.push_back((self.sim.tick, id));
        }
        accepted
    }

    /// See [`Sim::prepare`].
    pub fn prepare(&mut self, setup: Setup) -> Option<Swap> {
        let swap = self.sim.prepare(setup)?;
        self.inputs
            .push_back((self.sim.tick, Input::Prepare(setup)));
        Some(swap)
    }

    pub fn step(&mut self) -> Vec<Event> {
        let events = self.sim.step();
        // Inputs are logged against the tick they follow, so snapshots are taken here,
        // before there can be any on this tick.
        if self.sim.tick.is_multiple_of(SECOND) {
            self.snapshots.push_back(self.sim.clone());
            self.forget_old();
        }
        events
    }

    /// Drop what is too old for any replay. The oldest snapshot decides which inputs are kept.
    fn forget_old(&mut self) {
        let oldest = self.sim.tick.saturating_sub(HISTORY);
        while self.snapshots.len() > 1 && self.snapshots[0].tick < oldest {
            self.snapshots.pop_front();
        }
        let oldest = self.snapshots[0].tick;
        while self.inputs.front().is_some_and(|s| s.0 < oldest) {
            self.inputs.pop_front();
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
            inputs: self
                .inputs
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
    /// Those still to come, each with the tick it follows.
    inputs: VecDeque<(u64, Input)>,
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

    /// Repeat the inputs that are due, and advance by one tick.
    pub fn step(&mut self) -> Vec<Event> {
        while let Some(&(tick, input)) = self.inputs.front()
            && tick <= self.sim.tick
        {
            match input {
                Input::Swap(swap) => {
                    self.sim.swap(swap);
                }
                Input::Prepare(setup) => {
                    self.sim.prepare(setup);
                }
            }
            self.inputs.pop_front();
        }
        self.sim.step()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::SpecialKind;

    /// Play available moves at an interval, handing each finished move to `check`.
    fn play(
        (seed, variant): (u64, Variant),
        ticks: u32,
        every: u32,
        mut check: impl FnMut(&Session, MoveId, u32),
    ) {
        let mut session = Session::new(seed, variant);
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
        let classic = (0..5).map(|seed| (seed, Variant::Classic));
        let blitz = (0..5).map(|seed| (seed, Variant::Blitz));
        for game in classic.chain(blitz) {
            // Fast enough that moves overlap.
            play(game, 40_000, 40, |session, move_id, _| {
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

    #[test]
    fn replays_include_debug_setups() {
        for setup in [
            Setup::Special(SpecialKind::Flame),
            Setup::Special(SpecialKind::Lightning),
            Setup::Special(SpecialKind::Hypercube),
            Setup::Line(5),
            Setup::Line(8),
            Setup::Multi(4),
            Setup::Multi(8),
            Setup::Waiting(4),
            Setup::Waiting(5),
        ] {
            let mut session = Session::new(3, Variant::Classic);
            while !session.sim().is_settled() {
                session.step();
            }
            let move_id = session.sim().next_move_id();
            let swap = session.prepare(setup).unwrap();
            assert!(session.swap(swap));
            for _ in 0..200 {
                session.step();
            }
            let mut replay = session.replay_of(move_id);
            while replay.sim().tick < session.sim().tick {
                replay.step();
            }
            assert_eq!(replay.sim(), session.sim());
        }
    }

    /// Not a check of correctness: prints how often moves earn a replay, for tuning.
    /// `cargo test tuning -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn tuning() {
        let mut points: Vec<u32> = Vec::new();
        for seed in 0..10 {
            play((seed, Variant::Classic), 60_000, 180, |_, _, p| {
                points.push(p)
            });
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
