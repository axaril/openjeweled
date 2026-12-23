//! Matches that a swap has made, but that wait for falling gems which will make them better.

use super::{
    GemState, Pos, SIZE, Sim,
    matching::{Colors, earned_specials, match_groups},
};

/// How far above the board a gem may be and still be waited for: only if it is in sight.
const IN_SIGHT: f32 = -0.5;

impl Sim {
    /// Take the matches out of `groups` that are better left until more gems have landed, and
    /// remember them. This is decided anew on every tick, so a match stops waiting as soon as
    /// there is nothing left to wait for, or what it waited for will not come.
    pub(super) fn postpone_matches(&mut self, groups: &mut Vec<(usize, Vec<Pos>)>) {
        self.waiting.clear();
        if !self.swapped.is_empty() && !groups.is_empty() {
            let mut coming = match_groups(&self.colors_to_come());
            coming.retain(|(_, cells)| self.swapped.iter().any(|p| cells.contains(p)));
            groups.retain(|(_, cells)| {
                let waits = coming.iter().any(|(_, more)| is_better(more, cells));
                if waits {
                    self.waiting.extend_from_slice(cells);
                }
                !waits
            });
        }
    }

    /// The colours once the gems in sight have landed. Leaves out all that may yet fall further,
    /// because something below is being destroyed.
    fn colors_to_come(&self) -> Colors {
        let mut colors = [[None; SIZE]; SIZE];
        for col in 0..SIZE {
            for row in (0..SIZE).rev() {
                let p = Pos::new(row, col);
                let Some(gem) = self.gem(p) else {
                    break;
                };
                if gem.is_doomed() || gem.y < IN_SIGHT {
                    break;
                }
                if gem.state == GemState::Free {
                    colors[p.row][p.col] = Some(gem.color);
                }
            }
        }
        colors
    }
}

/// Whether `more` is the match `now` with further gems, and leaves no fewer special gems.
fn is_better(more: &[Pos], now: &[Pos]) -> bool {
    let created = |cells: &[Pos]| {
        earned_specials(cells, cells[0])
            .iter()
            .filter(|earned| earned.kind.is_created())
            .count()
    };
    more.len() > now.len() && now.iter().all(|p| more.contains(p)) && created(more) >= created(now)
}
