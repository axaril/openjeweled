//! The final hurrah of blitz: once the time is up, all special gems that are left go off, one
//! after another. If the gems that fall then make new ones, those follow in another pass.
//!
//! After `old_assets/last-hurrah.md`, but for when it starts and how hypercubes pick their colour.

use crate::sim::{Cause, MoveId, Pos, Sim, Swap, board::gem::Fuse, positions, scoring::ActiveMove};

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
