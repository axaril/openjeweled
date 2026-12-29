//! Points, and the moves that earn them.
//!
//! After `old_assets/special-gem-scoring.md`, but without time gems and round multipliers, which this
//! game does not have. The awards here are base points, see [`Sim::award`].

use super::{
    Cause, Event, MoveId, Pos, Sim, SpecialKind,
    board::{Board, gem::Cell},
    compliments::Tally,
};

/// What a flame gem earns for going off.
const FLAME_POINTS: u32 = 20;
/// For each gem that a flame gem destroys, or a match made during blazing speed.
const BLAST_POINTS: u32 = 20;
/// For each gem that a lightning gem, a supernova gem or a hypercube destroys. Those beside a supernova
/// gem count as destroyed by its fire instead, as if a flame gem went off there.
const STRIKE_POINTS: u32 = 50;

/// A move whose cascades are still running, and what it has scored so far.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct ActiveMove {
    pub(super) id: MoveId,
    pub(super) points: u32,
    /// How many matches it has made, those at the same time included.
    pub(super) matches: u32,
    pub(super) tally: Tally,
    /// Whether its swap would have made a match on the board as it was when it began.
    pub(super) was_good: bool,
    /// Whether it has been dealt its card, in poker.
    pub(super) has_card: bool,
    /// Whether it has been paid for, in stratamax.
    pub(super) has_paid: bool,
}

impl ActiveMove {
    pub(super) fn new(id: MoveId) -> Self {
        Self {
            id,
            points: 0,
            matches: 0,
            tally: Tally::default(),
            was_good: false,
            has_card: false,
            has_paid: false,
        }
    }
}

impl Sim {
    /// Score a match of so many gems. Returns the points.
    pub(super) fn award_match(&mut self, gems: usize, cause: Cause) -> u32 {
        let position = match self.active.iter_mut().find(|m| m.id == cause.move_id) {
            Some(m) => {
                m.matches += 1;
                m.matches
            }
            None => 1,
        };
        self.award(match_points(gems as u32, position), cause)
    }

    /// Add base points to the score and to the move that earned them. Returns how many there are once
    /// the way to play has made of them what it does.
    pub(super) fn award(&mut self, points: u32, cause: Cause) -> u32 {
        let points = self.rules.mode_mut().points(points);
        let board = &mut self.board;
        board.score += points;
        if let Some(m) = board.active.iter_mut().find(|m| m.id == cause.move_id) {
            m.points += points;
            board.stats.rate_move(m.id, m.points);
        }
        points
    }
}

impl Sim {
    /// Tell the rules of the gems in these cells that a move clears. Returns how many count, as those that it has
    /// turned into special gems have done so already.
    pub(super) fn credit_to(&mut self, cells: &[Pos], move_id: MoveId) -> u32 {
        let mut count = 0;
        for &p in cells {
            if let Some(gem) = self.gem_mut(p) {
                count += u32::from(gem.credited_to.replace(move_id) != Some(move_id));
            }
        }
        if count > 0 {
            self.rules.mode_mut().credit_gems(count);
        }
        count
    }
}

impl Board {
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

/// Base points for a match of so many gems. `position` is its place among the matches of its move, from 1.
fn match_points(gems: u32, position: u32) -> u32 {
    50 * (position + gems.saturating_sub(3)) + 350 * gems.saturating_sub(4)
}

/// Base points for a special gem of this kind that goes off and destroys so many ordinary gems.
/// Other special gems that it hits do not count, as they go off and score by themselves. `is_blaze` if
/// it is not a gem that goes off, but a match made during blazing speed. `burnt` is how many of the gems
/// are within reach of a flame gem, which matters for a supernova gem: it is that and a lightning gem in one.
pub(super) fn explosion_points(kind: SpecialKind, is_blaze: bool, gems: u32, burnt: u32) -> u32 {
    match kind {
        SpecialKind::Flame if is_blaze => BLAST_POINTS * gems,
        SpecialKind::Flame => FLAME_POINTS + BLAST_POINTS * gems,
        SpecialKind::Lightning | SpecialKind::Hypercube => STRIKE_POINTS * gems,
        SpecialKind::Supernova => {
            FLAME_POINTS + BLAST_POINTS * burnt + STRIKE_POINTS * (gems - burnt)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::{
        Variant,
        modes::{classic::Classic, variant::Rules},
    };

    #[test]
    fn matches_score_by_their_size_and_position() {
        let first = [3, 4, 5, 6, 7, 8].map(|gems| match_points(gems, 1));
        assert_eq!(first, [50, 100, 500, 900, 1_300, 1_700]);
        assert_eq!([1, 2, 3].map(|k| match_points(3, k)), [50, 100, 150]);
        assert_eq!(match_points(5, 3), 600);
    }

    #[test]
    fn explosions_score_what_they_destroy() {
        use SpecialKind::*;
        assert_eq!(explosion_points(Flame, false, 8, 8), 180);
        assert_eq!(explosion_points(Flame, false, 0, 0), 20);
        assert_eq!(explosion_points(Flame, true, 8, 8), 160);
        assert_eq!(explosion_points(Lightning, false, 14, 2), 700);
        assert_eq!(explosion_points(Hypercube, false, 12, 3), 600);
        // 30 struck by lightning, and 6 beside it.
        assert_eq!(explosion_points(Supernova, false, 36, 6), 1_500 + 140);
        assert_eq!(explosion_points(Supernova, false, 0, 0), 20);
    }

    #[test]
    fn points_are_multiplied_by_the_level_or_in_blitz_by_five() {
        let cause = Cause {
            move_id: 0,
            depth: 0,
        };
        let mut classic = Sim::new(1, Variant::Classic);
        classic.rules = Rules::Classic(Classic::new(3, 0));
        classic.active.push(ActiveMove::new(0));
        // Several at once count one after another, whatever their depth.
        let points = [3, 3, 5].map(|gems| classic.award_match(gems, cause));
        assert_eq!(points, [150, 300, 1_800]);
        assert_eq!((classic.score, classic.active[0].points), (2_250, 2_250));
        let mut blitz = Sim::new(1, Variant::Blitz);
        assert_eq!(blitz.award_match(5, cause), 2_500);
        assert_eq!(blitz.score, 2_500);
    }
}
