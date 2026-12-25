//! The colours of new gems, after `assets/gem-generation.md`: drawn for a whole batch at once, and
//! all drawn again if the board they lead to is no good.

use super::{
    Pos, Sim, Variant,
    matching::{has_match, has_move, has_special_move},
};

/// How many draws hold out for a move that would earn a special gem. After that any move will do.
const PICKY_ATTEMPTS: u32 = 5;
/// How many draws there are before the next one is taken as it is. A few gems among others that are
/// being destroyed may have no colours that leave a move, so this must not take long. The original
/// has a limit of 200 too, though it normally goes on up to 200,000.
const MAX_ATTEMPTS: u32 = 200;

/// What a batch of new gems is for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Batch {
    /// The whole board. It must have a move and no ready-made match.
    Board,
    /// The holes at the top. It may bring matches, which is how cascades go on.
    Refill,
}

impl Sim {
    /// Draw colours for the gems at `new`, which leaves all others as they are.
    pub(super) fn draw_colors(&mut self, new: &[Pos], batch: Batch) {
        for attempt in 0..=MAX_ATTEMPTS {
            for &p in new {
                let color = self.rng.color();
                if let Some(gem) = self.gem_mut(p) {
                    gem.color = color;
                }
            }
            if self.accepts_batch(batch, attempt) {
                return;
            }
        }
    }

    /// Whether the board will do once everything has landed.
    fn accepts_batch(&self, batch: Batch, attempt: u32) -> bool {
        if batch == Batch::Refill && self.may_run_out_of_moves() {
            return true;
        }
        let landed = self.colors_where(|p| self.gem(p).is_some_and(|gem| !gem.is_doomed()));
        if batch == Batch::Board && has_match(&landed) {
            return false;
        }
        self.has_hypercube()
            || if attempt < PICKY_ATTEMPTS {
                has_special_move(&landed, self.moves())
            } else {
                has_move(&landed, self.moves())
            }
    }

    /// Whether new gems may leave no move: in classic, from the second level on.
    fn may_run_out_of_moves(&self) -> bool {
        self.variant() == Variant::Classic && self.level() > Some(1)
    }
}
