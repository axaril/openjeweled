//! Clearing the matches, and making the special gems that they earn. `matching.rs` finds the
//! matches, and `explosions.rs` has special gems go off.

use super::{
    Board,
    gem::{CLEAR_TICKS, Cell},
    matching::{crossing, earned_specials, match_groups},
};
use crate::sim::{
    CUBE_CHARGE, Cause, Ending, Event, GemState, Match, MoveId, Pos, Sim, SpecialKind,
    modes::SwapOutcome, positions, specials::explosions::Detonation,
};

/// The matches that were cleared on one tick.
#[derive(Default)]
struct Cleared {
    /// The cells of all of them.
    cells: Vec<Pos>,
    /// Where they have left special gems, which are safe from the explosions of this tick.
    created: Vec<Pos>,
    /// Those that were made by a swap.
    by_swaps: Vec<SwapOutcome>,
}

impl Sim {
    /// Clear the matches among the gems at rest, and set off the special gems that were hit.
    /// A match made by a swap may be left for later, see `waiting.rs`.
    pub(in crate::sim) fn find_matches(&mut self, events: &mut Vec<Event>) {
        let mut going_off = self.burn_fuses(events);
        let mut groups = match_groups(&self.colors_at_rest());
        self.postpone_matches(&mut groups);
        let cleared = self.clear_matches(groups, &mut going_off, events);
        self.set_off(&going_off, &cleared, events);
        // A hypercube that was swapped has a partner.
        let cubes = going_off.iter().filter(|gem| gem.partner.is_some());
        let mut swaps = cleared.by_swaps;
        for cube in cubes {
            // Neither matched nor hit, so nothing else counts it.
            self.credit_to(&[cube.at], cube.cause.move_id);
            swaps.push(SwapOutcome::Cube {
                move_id: cube.cause.move_id,
                color: cube.color,
            });
        }
        // Only now, so that the match that ignites blazing speed does not explode itself.
        self.report_swaps(&swaps, events);
        let board = &mut self.board;
        board.swapped.retain(|p| board.waiting.contains(p));
        self.release_resting_gems();
    }

    /// Clear these matches, each given as its colour and cells. Adds the special gems that they set
    /// off to `going_off`.
    fn clear_matches(
        &mut self,
        groups: Vec<(usize, Vec<Pos>)>,
        going_off: &mut Vec<Detonation>,
        events: &mut Vec<Event>,
    ) -> Cleared {
        let mut cleared = Cleared::default();
        let mut matching: Vec<MoveId> = Vec::new();
        for (color, cells) in groups {
            // Matches only form when a gem comes to rest, and those always carry a cause,
            // except for the opening drop, which is dealt without matches.
            let Some(cause) = self.strongest_cause(&cells) else {
                continue;
            };
            let detonation = |at, kind| Detonation {
                at,
                kind,
                color,
                cause,
                partner: None,
                is_blaze: false,
            };
            going_off.extend(
                cells
                    .iter()
                    .filter_map(|&at| Some(detonation(at, self.gem(at)?.special?))),
            );
            // Several matches at once are one wave.
            if !matching.contains(&cause.move_id) {
                matching.push(cause.move_id);
                self.tally(cause, |tally| tally.waves += 1);
            }
            let swap_behind = self.swap_behind(&cells);
            let matched = self.clear_match(color, cells, cause);
            if let Some(move_id) = swap_behind {
                let at = matched.origin;
                cleared.by_swaps.push(SwapOutcome::Matched {
                    move_id,
                    matched: matched.clone(),
                });
                if self.is_blazing() && !going_off.iter().any(|other| other.at == at) {
                    // The swapped gem explodes as a flame gem does.
                    going_off.push(Detonation {
                        is_blaze: true,
                        ..detonation(at, SpecialKind::Flame)
                    });
                }
            }
            let created = matched.specials.iter().map(|earned| earned.at);
            cleared.created.extend(created);
            cleared.cells.extend_from_slice(&matched.cells);
            events.push(Event::Matched(matched));
        }
        cleared
    }

    /// Have special gems go off, along with the matches that were `cleared` on this tick.
    fn set_off(&mut self, going_off: &[Detonation], cleared: &Cleared, events: &mut Vec<Event>) {
        for detonation in going_off {
            if detonation.kind.strikes() {
                self.is_striking = true;
                self.hold = self.hold.max(match detonation.kind {
                    // Longer if it has a lot to destroy, see `explode`.
                    SpecialKind::Hypercube => CUBE_CHARGE + CLEAR_TICKS,
                    _ => self.begin_storm(detonation.at),
                });
                self.delay_clears(detonation, &cleared.cells);
            }
            let explosion = self.explode(detonation, &cleared.created);
            events.push(Event::Exploded(explosion));
        }
        // Only now, as lightning gems that go off on the same tick may keep some of them.
        for detonation in going_off {
            if detonation.kind == SpecialKind::Flame {
                self.vanish(detonation);
            }
        }
    }

    /// Score a match and start clearing its gems, except those that become special gems.
    pub(in crate::sim) fn clear_match(
        &mut self,
        color: usize,
        cells: Vec<Pos>,
        cause: Cause,
    ) -> Match {
        let points = self.award_match(cells.len(), cause);
        self.credit_to(&cells, cause.move_id);
        let origin = cells
            .iter()
            .copied()
            .find(|p| self.swapped.contains(p))
            .or_else(|| crossing(&cells))
            .unwrap_or(cells[cells.len() / 2]);
        let matched = Match {
            specials: earned_specials(&cells, origin),
            cells,
            color,
            origin,
            cause,
            points,
        };
        let protected_until = self.protected_until();
        // The special gems, which the others are pulled into.
        let earned: Vec<(Pos, u32)> = matched
            .specials
            .iter()
            .filter_map(|earned| Some((earned.at, self.gem(earned.at)?.id)))
            .collect();
        for &p in &matched.cells {
            let Some(gem) = self.gem_mut(p) else { continue };
            if let Some(earned) = matched.specials.iter().find(|earned| earned.at == p) {
                // If it was a special gem already, it goes off and is made anew.
                gem.special = Some(earned.kind);
                gem.countdown = None;
                gem.protected_until = protected_until;
            } else {
                let nearest = earned.iter().min_by_key(|(at, _)| at.distance(p));
                gem.state = GemState::Clearing {
                    ticks: 0.0,
                    cause,
                    ending: nearest.map_or(Ending::Shrinks, |&(_, id)| Ending::Joins(id)),
                };
            }
        }
        self.tally(cause, |tally| {
            let earned = matched.specials.iter().map(|earned| earned.kind);
            tally.add_match(matched.cells.len() as u32, earned);
        });
        matched
    }
}

impl Board {
    /// Turn gems that have finished clearing into holes. That goes `rate` times as fast as usual.
    pub(in crate::sim) fn advance_clears(&mut self, rate: f32) {
        for cell in self.cells.iter_mut().flatten() {
            if let Cell::Gem(gem) = cell
                && let GemState::Clearing {
                    ticks,
                    cause,
                    ending,
                } = &mut gem.state
            {
                *ticks += ending.advance(*ticks, rate);
                if *ticks >= CLEAR_TICKS as f32 {
                    *cell = Cell::Empty(Some(Cause {
                        depth: cause.depth + 1,
                        ..*cause
                    }));
                }
            }
        }
    }

    /// The move that has made this match by a swap, if it is not from a cascade.
    fn swap_behind(&self, cells: &[Pos]) -> Option<MoveId> {
        let at = *cells.iter().find(|p| self.swapped.contains(p))?;
        Some(self.gem(at)?.cause?.move_id)
    }

    fn strongest_cause(&self, cells: &[Pos]) -> Option<Cause> {
        cells
            .iter()
            .filter_map(|&p| self.gem(p)?.cause)
            .fold(None, |best, cause| Cause::strongest(best, Some(cause)))
    }

    /// Gems that came to rest without matching have left their chain.
    fn release_resting_gems(&mut self) {
        for p in positions() {
            if self.is_ready(p)
                && let Some(gem) = self.gem_mut(p)
                // The final hurrah goes on until its turn has come.
                && gem.countdown.is_none()
            {
                gem.cause = None;
            }
        }
    }
}
