//! Gems falling into the holes, and new ones that follow them.

use super::{Cause, Event, GemState, Pos, SIZE, Sim, TICK_HZ, gem::Cell, matching::has_move};

const DT: f32 = 1.0 / TICK_HZ as f32;
/// How often to redraw the colours of new gems that would leave no move.
const RECOLOR_ATTEMPTS: u32 = 20;
/// Rows per second squared.
const GRAVITY: f32 = 38.0;
/// Rows per second.
const MAX_FALL: f32 = 18.0;

impl Sim {
    /// Reassign gems above holes to the cells they will land in.
    pub(super) fn apply_gravity(&mut self) {
        for col in 0..SIZE {
            for row in (1..SIZE).rev() {
                let Cell::Empty(hole) = self.cells[row][col] else {
                    continue;
                };
                let above = (0..row)
                    .rev()
                    .find(|&r| self.gem(Pos::new(r, col)).is_some());
                let Some(above) = above else { break };
                let Cell::Gem(mut gem) = self.cells[above][col] else {
                    continue;
                };
                // A gem that is swapping, clearing or waiting for lightning holds up everything
                // above it.
                if gem.state != GemState::Free || gem.is_held() {
                    continue;
                }
                let cause = Cause::strongest(gem.cause, hole);
                gem.cause = cause;
                self.cells[row][col] = Cell::Gem(gem);
                self.cells[above][col] = Cell::Empty(cause);
            }
        }
    }

    /// Fill the holes at the top of each column with new gems, stacked up above the board.
    pub(super) fn spawn_gems(&mut self) {
        let mut spawned = Vec::new();
        for col in 0..SIZE {
            let holes = (0..SIZE)
                .take_while(|&row| self.gem(Pos::new(row, col)).is_none())
                .count();
            if holes == 0 {
                continue;
            }
            let mut y = -1.0_f32;
            let mut vy = 0.0;
            // Queue behind the top gem if it has yet to enter the board.
            if holes < SIZE
                && let Some(top) = self.gem(Pos::new(holes, col))
                && top.y - 1.0 < y
            {
                y = top.y - 1.0;
                vy = top.vy;
            }
            for row in (0..holes).rev() {
                let Cell::Empty(cause) = self.cells[row][col] else {
                    unreachable!("counted as empty above")
                };
                let color = self.rng.color();
                let mut gem = self.new_gem(color, y, cause);
                gem.vy = vy;
                self.cells[row][col] = Cell::Gem(gem);
                spawned.push(Pos::new(row, col));
                y -= 1.0;
            }
        }
        if !spawned.is_empty() {
            self.recolor_until_playable(&spawned);
        }
    }

    /// Prefer colours for new gems that leave a move on the board once everything lands.
    fn recolor_until_playable(&mut self, spawned: &[Pos]) {
        if self.has_hypercube() {
            return;
        }
        for _ in 0..RECOLOR_ATTEMPTS {
            let landed = self.colors_where(|p| self.gem(p).is_some_and(|gem| !gem.is_doomed()));
            if has_move(&landed) {
                break;
            }
            for &p in spawned {
                let color = self.rng.color();
                if let Some(gem) = self.gem_mut(p) {
                    gem.color = color;
                }
            }
        }
    }

    pub(super) fn move_falling_gems(&mut self, events: &mut Vec<Event>) {
        let mut has_landed = false;
        let gravity = GRAVITY * self.gravity_rate();
        for col in 0..SIZE {
            // The gem below, already moved this tick.
            let mut below: Option<(f32, f32)> = None;
            for row in (0..SIZE).rev() {
                let Some(gem) = self.gem_mut(Pos::new(row, col)) else {
                    continue;
                };
                let floor = row as f32;
                if gem.state == GemState::Free && !gem.is_held() && gem.y < floor {
                    gem.vy = (gem.vy + gravity * DT).min(MAX_FALL);
                    gem.y += gem.vy * DT;
                    if let Some((y, vy)) = below
                        && gem.y > y - 1.0
                    {
                        gem.y = y - 1.0;
                        gem.vy = gem.vy.min(vy);
                    }
                    if gem.y >= floor {
                        gem.y = floor;
                        gem.vy = 0.0;
                        has_landed = true;
                    }
                }
                below = Some((gem.y, gem.vy));
            }
        }
        if has_landed {
            events.push(Event::Landed);
        }
    }
}
