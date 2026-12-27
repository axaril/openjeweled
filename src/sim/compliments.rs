//! How good the moves under way are, which earns compliments and replays.
//!
//! After `old_assets/compliments-and-replays.md`. Points do not matter, only what the moves have done.

use super::{Cause, Event, Sim, SpecialKind, Variant};

/// The rating needed for each compliment, from the least to the best.
const RATINGS: [u32; COMPLIMENT_TIERS] = [3, 6, 12, 20, 30, 45];
/// How many compliments there are.
pub const COMPLIMENT_TIERS: usize = 6;
/// The first compliment that comes with a replay.
const REPLAY_TIER: usize = 1;

/// What a move and its cascades have done so far.
#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub(super) struct Tally {
    /// Ticks on which it made matches, however many at once.
    pub(super) waves: u32,
    /// Special gems that went off.
    pub(super) flames: u32,
    pub(super) lightnings: u32,
    pub(super) hypercubes: u32,
    /// Special gems that it made.
    pub(super) new_flames: u32,
    pub(super) new_lightnings: u32,
    pub(super) new_hypercubes: u32,
    /// How many gems its largest match had.
    pub(super) largest: u32,
    /// Gems cleared, including those that became special gems.
    pub(super) gems: u32,
}

impl Tally {
    /// A supernova gem counts as both a flame gem and a lightning gem, also in [`Self::add_match`].
    pub(super) fn add_detonation(&mut self, kind: SpecialKind) {
        match kind {
            SpecialKind::Flame => self.flames += 1,
            SpecialKind::Lightning => self.lightnings += 1,
            SpecialKind::Hypercube => self.hypercubes += 1,
            SpecialKind::Supernova => {
                self.flames += 1;
                self.lightnings += 1;
            }
        }
    }

    pub(super) fn add_match(&mut self, gems: u32, earned: impl Iterator<Item = SpecialKind>) {
        self.gems += gems;
        self.largest = self.largest.max(gems);
        for kind in earned {
            match kind {
                SpecialKind::Flame => self.new_flames += 1,
                SpecialKind::Lightning => self.new_lightnings += 1,
                SpecialKind::Hypercube => self.new_hypercubes += 1,
                SpecialKind::Supernova => {
                    self.new_flames += 1;
                    self.new_lightnings += 1;
                }
            }
        }
    }

    pub(super) fn rating(&self) -> u32 {
        // The powers of 1.5 are roots of cubes here, which is exact.
        let chain = self.waves.saturating_sub(1).pow(3).isqrt();
        let cleared = (u64::from(self.gems).pow(3) / 15_u64.pow(3)).isqrt() as u32;
        chain
            + (2 * self.flames).saturating_sub(1)
            + (5 * self.lightnings / 2).saturating_sub(1)
            + (3 * self.hypercubes).saturating_sub(1)
            + self.new_flames
            + self.new_lightnings
            + 2 * self.new_hypercubes
            + 8 * self.largest.saturating_sub(5)
            + cleared
    }
}

/// How many of the compliments a rating is good enough for.
fn earned(rating: u32) -> usize {
    RATINGS.iter().filter(|least| rating >= **least).count()
}

/// What to remember after a rating that earns `now` compliments, when `before` were remembered.
/// Falling back by one is overlooked, so that going back and forth does not repeat a compliment.
fn remember(before: usize, now: usize, rating: u32) -> usize {
    if rating == 0 {
        0
    } else if now + 1 < before {
        now + 1
    } else {
        before.max(now)
    }
}

impl Sim {
    /// Add to the tally of the move behind `cause`.
    pub(super) fn tally(&mut self, cause: Cause, add: impl FnOnce(&mut Tally)) {
        if let Some(m) = self.active.iter_mut().find(|m| m.id == cause.move_id) {
            add(&mut m.tally);
        }
    }

    /// How many gems the moves under way have cleared together.
    pub fn gems_cleared(&self) -> u32 {
        self.active.iter().map(|m| m.tally.gems).sum()
    }

    /// How many waves of matches one of the moves under way has made, the first included: the most of any,
    /// as those of different moves do not add up.
    pub fn cascades(&self) -> u32 {
        let waves = self.active.iter().map(|m| m.tally.waves);
        waves.max().unwrap_or(0)
    }

    /// All the moves under way together.
    fn rating(&self) -> u32 {
        self.active.iter().map(|m| m.tally.rating()).sum()
    }

    /// Whether the moves under way are good enough for a replay by now, whatever the way to play.
    pub fn deserves_replay(&self) -> bool {
        earned(self.rating()) > REPLAY_TIER
    }

    /// Rate all the moves under way together, and pay a compliment if they have become good enough
    /// for a better one.
    pub(super) fn rate_moves(&mut self, events: &mut Vec<Event>) {
        let rating = self.rating();
        let now = earned(rating);
        if now > self.praised {
            let tier = now - 1;
            events.push(Event::Praised {
                tier,
                // Not in blitz, where there is no time to watch it. That of the best move comes with the result.
                earns_replay: tier >= REPLAY_TIER && self.variant() == Variant::Classic,
            });
        }
        self.praised = remember(self.praised, now, rating);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::{MoveId, scoring::ActiveMove};

    /// A game with these moves under way.
    fn sim_with(tallies: &[Tally]) -> Sim {
        let mut sim = Sim::new(1, Variant::Classic);
        sim.active = tallies
            .iter()
            .enumerate()
            .map(|(id, &tally)| ActiveMove {
                tally,
                ..ActiveMove::new(id as MoveId)
            })
            .collect();
        sim
    }

    /// The tier of the compliment for a rating, if there is one, given what is remembered.
    fn praise(sim: &mut Sim) -> Option<(usize, bool)> {
        let mut events = Vec::new();
        sim.rate_moves(&mut events);
        events.first().map(|event| match event {
            Event::Praised { tier, earns_replay } => (*tier, *earns_replay),
            other => panic!("{other:?}"),
        })
    }

    /// A move with a rating of so much: each new flame gem counts 1.
    fn rated(rating: u32) -> Tally {
        Tally {
            new_flames: rating,
            ..Tally::default()
        }
    }

    fn triples(waves: u32) -> Tally {
        Tally {
            waves,
            gems: 3 * waves,
            largest: 3,
            ..Tally::default()
        }
    }

    #[test]
    fn the_examples_of_the_document_hold() {
        assert_eq!(triples(4).rating(), 5);
        assert_eq!(praise(&mut sim_with(&[triples(4)])), Some((0, false)));
        assert_eq!(triples(5).rating(), 9);
        assert_eq!(praise(&mut sim_with(&[triples(5)])), Some((1, true)));
        let mixed = Tally {
            waves: 3,
            flames: 1,
            hypercubes: 1,
            gems: 15,
            largest: 3,
            ..Tally::default()
        };
        assert_eq!(mixed.rating(), 6);
        assert_eq!(praise(&mut sim_with(&[mixed])), Some((1, true)));
        let mut sim = sim_with(&[rated(5), rated(7)]);
        assert_eq!(praise(&mut sim), Some((2, true)));
        assert_eq!(praise(&mut sim), None, "it stays the same");
    }

    #[test]
    fn every_term_counts() {
        let none = Tally::default();
        let ratings = [
            (Tally { flames: 2, ..none }, 3),
            (
                Tally {
                    lightnings: 1,
                    ..none
                },
                1,
            ),
            (
                Tally {
                    lightnings: 2,
                    ..none
                },
                4,
            ),
            (
                Tally {
                    lightnings: 3,
                    ..none
                },
                6,
            ),
            (
                Tally {
                    hypercubes: 2,
                    ..none
                },
                5,
            ),
            (
                Tally {
                    new_lightnings: 2,
                    ..none
                },
                2,
            ),
            (
                Tally {
                    new_hypercubes: 2,
                    ..none
                },
                4,
            ),
            (Tally { largest: 5, ..none }, 0),
            (Tally { largest: 7, ..none }, 16),
            (Tally { gems: 14, ..none }, 0),
            (Tally { gems: 60, ..none }, 8),
            (Tally { gems: 64, ..none }, 8),
        ];
        for (tally, rating) in ratings {
            assert_eq!(tally.rating(), rating, "{tally:?}");
        }
    }

    #[test]
    fn a_supernova_gem_counts_as_a_flame_gem_and_a_lightning_gem() {
        let mut made = Tally::default();
        made.add_match(6, [SpecialKind::Supernova].into_iter());
        assert_eq!((made.new_flames, made.new_lightnings), (1, 1));
        // Another 8 for a match of six.
        assert_eq!(made.rating(), 10);
        let mut gone = Tally::default();
        gone.add_detonation(SpecialKind::Supernova);
        assert_eq!((gone.flames, gone.lightnings), (1, 1));
        assert_eq!(gone.rating(), 2);
    }

    #[test]
    fn overlapping_moves_add_up_their_gems_but_not_their_cascades() {
        let sim = sim_with(&[triples(2), triples(3)]);
        assert_eq!((sim.gems_cleared(), sim.cascades()), (15, 3));
        let idle = sim_with(&[]);
        assert_eq!((idle.gems_cleared(), idle.cascades()), (0, 0));
    }

    #[test]
    fn the_least_rating_for_a_compliment_is_enough() {
        for (tier, least) in RATINGS.into_iter().enumerate() {
            assert_eq!((earned(least - 1), earned(least)), (tier, tier + 1));
        }
    }

    #[test]
    fn a_compliment_is_not_repeated_until_the_rating_has_dropped_by_two() {
        let mut sim = sim_with(&[]);
        for (rating, expected) in [
            (12, Some(2)),
            // One less is overlooked.
            (6, None),
            (12, None),
            // Two less is not.
            (3, None),
            (6, None),
            (12, Some(2)),
            // Less than any compliment, but not nothing.
            (1, None),
            (3, None),
            (6, Some(1)),
            (0, None),
            (3, Some(0)),
            (45, Some(5)),
        ] {
            sim.active = sim_with(&[rated(rating)]).active;
            let tier = praise(&mut sim).map(|(tier, _)| tier);
            assert_eq!(tier, expected, "at {rating}");
        }
    }

    #[test]
    fn blitz_has_compliments_but_no_replays() {
        let mut sim = Sim::new(1, Variant::Blitz);
        sim.active = sim_with(&[rated(45)]).active;
        assert_eq!(praise(&mut sim), Some((5, false)));
    }
}
