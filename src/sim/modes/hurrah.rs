//! The final hurrah of blitz: once the time is up, all special gems that are left go off, one
//! after another. If the gems that fall then make new ones, those follow in another pass.
//!
//! After `old_assets/last-hurrah.md`, but for when it starts and how hypercubes pick their colour.

use crate::sim::{
    Cause, MoveId, Pos, Sim, Swap,
    board::{Board, gem::Fuse},
    positions,
    scoring::ActiveMove,
};

/// How much later each special gem goes off than the one before it, in ticks: 0.25 s.
/// The first of a pass waits for as long.
pub(in crate::sim) const HURRAH_STEP: u32 = 30;

/// Each pass counts as a move, which its points belong to. It is not one of the player's, so it
/// leaves their count alone.
const HURRAH: Cause = Cause {
    move_id: MoveId::MAX,
    depth: 0,
};

impl Sim {
    /// Its passes have this in place of the id of a move.
    pub const HURRAH_ID: MoveId = HURRAH.move_id;
}

impl Board {
    /// Start a pass: give every special gem its countdown, row by row from the top left. The
    /// board must be at rest, and there must be at least one.
    pub(in crate::sim) fn begin_hurrah(&mut self) {
        let mut countdown = HURRAH_STEP;
        for p in positions() {
            if let Some(gem) = self.gem_mut(p)
                && gem.special.is_some()
            {
                gem.countdown = Some(countdown);
                gem.cause = Some(HURRAH);
                countdown += HURRAH_STEP;
            }
        }
        self.active.push(ActiveMove::new(HURRAH.move_id));
    }

    /// Let a tick of the countdowns pass, and set off the gems whose turn it is. One that something
    /// else has set off before its turn is left alone.
    pub(in crate::sim) fn advance_hurrah(&mut self) {
        for p in positions() {
            let Some(gem) = self.gem_mut(p).filter(|gem| !gem.is_doomed()) else {
                continue;
            };
            match gem.countdown {
                None => {}
                Some(0) if gem.is_hypercube() => {
                    // Without a partner yet, it tries again on the next tick.
                    if let Some(to) = self.hurrah_partner(p) {
                        self.trigger_hypercube(Swap { from: p, to }, HURRAH);
                    }
                }
                Some(0) => {
                    gem.fuse = Some(Fuse::new(0, HURRAH));
                    // Neither matched nor hit, so nothing else counts it.
                    self.tally(HURRAH, |tally| tally.gems += 1);
                }
                Some(left) => gem.countdown = Some(left - 1),
            }
        }
    }

    /// A random gem beside the hypercube at `p`, for it to go off as if swapped with. Another
    /// hypercube only if it has no other neighbours. None while it may still get one, as there is a hole.
    fn hurrah_partner(&mut self, p: Pos) -> Option<Pos> {
        let (mut plain, mut cubes, mut has_hole) = (Vec::new(), Vec::new(), false);
        for beside in p.neighbors() {
            match self.gem(beside) {
                Some(gem) if gem.is_hypercube() => cubes.push(beside),
                Some(_) => plain.push(beside),
                None => has_hole = true,
            }
        }
        let choices = match (plain.is_empty(), has_hole) {
            (false, _) => plain,
            (true, true) => return None,
            (true, false) => cubes,
        };
        Some(choices[self.rng.next() as usize % choices.len()])
    }
}

#[cfg(test)]
mod tests {
    use crate::sim::{
        tests::{blitz_board, explosions, make_special, timed},
        *,
    };

    /// A game of blitz with these special gems, whose time is up on the next tick.
    fn blitz_ending(specials: &[(usize, usize, SpecialKind)]) -> Sim {
        let mut sim = blitz_board(false);
        for &(row, col, kind) in specials {
            make_special(&mut sim, row, col, kind);
        }
        timed(&mut sim).set_time_left(1);
        assert!(sim.step().contains(&Event::TimeUp));
        sim
    }

    /// What explodes until the game is over, each with the ticks since now.
    fn step_to_the_end(sim: &mut Sim) -> Vec<(u64, Explosion)> {
        let start = sim.tick;
        let mut found = Vec::new();
        while sim.tick - start < 50_000 {
            let events = sim.step();
            let at = sim.tick - start;
            found.extend(explosions(&events).into_iter().map(|e| (at, e.clone())));
            if events.contains(&Event::GameOver) {
                return found;
            }
        }
        panic!("never over");
    }

    #[test]
    fn the_final_hurrah_sets_off_special_gems_row_by_row() {
        use SpecialKind::Flame;
        // Far enough apart, and the lower ones are in columns where nothing has moved before.
        let mut sim = blitz_ending(&[(7, 7, Flame), (0, 1, Flame), (0, 4, Flame), (4, 7, Flame)]);
        let found = step_to_the_end(&mut sim);
        let places: Vec<_> = found.iter().take(4).map(|(_, e)| (e.y, e.col)).collect();
        assert_eq!(places, [(0.0, 1), (0.0, 4), (4.0, 7), (7.0, 7)]);
        // 1.25 s, and then 0.25 s for each. A fuse burns out on the next tick.
        let times: Vec<_> = found.iter().take(4).map(|(at, _)| *at).collect();
        assert_eq!(times, [181, 211, 241, 271]);
    }

    #[test]
    fn the_final_hurrah_goes_on_until_no_special_gems_are_left() {
        let mut had_another_pass = false;
        for seed in 0..40 {
            let mut sim = blitz_ending(&[
                (1, 1, SpecialKind::Lightning),
                (3, 5, SpecialKind::Hypercube),
                (6, 2, SpecialKind::Flame),
            ]);
            sim.rng = Rng::new(seed);
            let (next_move, mut passes, mut is_over) = (sim.next_move, 0, false);
            let mut points = 0;
            while !is_over {
                assert!(sim.tick < 50_000, "never over");
                for event in sim.step() {
                    match event {
                        Event::MoveFinished { points: more, .. } => {
                            passes += 1;
                            points += more;
                        }
                        Event::GameOver => is_over = true,
                        _ => {}
                    }
                }
            }
            assert!(sim.gems().all(|(_, gem)| gem.special.is_none()));
            assert_eq!(points, sim.score, "every point belongs to a pass");
            assert_eq!(sim.next_move, next_move, "none of them is a player's move");
            had_another_pass |= passes > 1;
        }
        assert!(had_another_pass);
    }

    #[test]
    fn a_hypercube_in_the_final_hurrah_goes_off_with_a_gem_beside_it() {
        use SpecialKind::Hypercube;
        let mut colors = std::collections::HashSet::new();
        for seed in 0..20 {
            let mut sim = blitz_ending(&[(0, 0, Hypercube), (0, 1, Hypercube)]);
            sim.rng = Rng::new(seed);
            let below = sim.gem(Pos::new(1, 0)).unwrap().color;
            let (_, first) = step_to_the_end(&mut sim).swap_remove(0);
            assert_eq!((first.col, first.color), (0, below), "not the other one");

            let mut sim = blitz_ending(&[(4, 4, Hypercube)]);
            sim.rng = Rng::new(seed);
            let beside: Vec<_> = Pos::new(4, 4)
                .neighbors()
                .map(|p| sim.gem(p).unwrap().color)
                .collect();
            let (_, first) = step_to_the_end(&mut sim).swap_remove(0);
            assert!(beside.contains(&first.color));
            colors.insert(first.color);
        }
        assert!(colors.len() > 1, "always the same");

        // Only with another if there is nothing else.
        let mut sim = blitz_ending(&[(0, 0, Hypercube), (0, 1, Hypercube), (1, 0, Hypercube)]);
        let (_, first) = step_to_the_end(&mut sim).swap_remove(0);
        assert_eq!((first.col, first.color), (0, EVERY_COLOR));
    }
}
