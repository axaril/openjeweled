//! Points, and the moves that earn them.

use super::{Cause, Event, MoveId, Sim, compliments::Tally, gem::Cell, variant::Rules};

/// A move whose cascades are still running, and what it has scored so far.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct ActiveMove {
    pub(super) id: MoveId,
    pub(super) points: u32,
    pub(super) tally: Tally,
}

impl ActiveMove {
    pub(super) fn new(id: MoveId) -> Self {
        Self {
            id,
            points: 0,
            tally: Tally::default(),
        }
    }
}

impl Sim {
    /// Add points to the score and to the move that earned them. Returns how many there are once
    /// they are multiplied by the level, if there are levels.
    pub(super) fn award(&mut self, points: u32, cause: Cause) -> u32 {
        let points = match &mut self.rules {
            Rules::Classic(classic) => {
                classic.progress += points;
                points * classic.level
            }
            Rules::Blitz(_) => points,
        };
        self.score += points;
        if let Some(m) = self.active.iter_mut().find(|m| m.id == cause.move_id) {
            m.points += points;
        }
        points
    }

    /// Report the moves that no gem or hole on the board belongs to any more.
    pub(super) fn finish_moves(&mut self, events: &mut Vec<Event>) {
        let cells = &self.cells;
        self.active.retain(|m| {
            let is_running = cells
                .iter()
                .flatten()
                .filter_map(Cell::cause)
                .any(|cause| cause.move_id == m.id);
            if !is_running {
                events.push(Event::MoveFinished {
                    move_id: m.id,
                    points: m.points,
                });
            }
            is_running
        });
    }
}

/// 50, 100, 250, 400... for 3, 4, 5, 6... gems, multiplied by the position in the chain.
pub(super) fn points_for(gems: usize, depth: u32) -> u32 {
    let base = match gems {
        0..=3 => 50,
        4 => 100,
        n => 250 + 150 * (n as u32 - 5),
    };
    base * (depth + 1)
}
