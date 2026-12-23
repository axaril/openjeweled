//! The game rules: a deterministic, fixed-timestep simulation with no engine types.
//!
//! The board is *live*. There is no global "resolving" phase: every gem is
//! independently idle, falling, swapping or clearing, and a swap only needs its own
//! two gems to be at rest.
//!
//! Everything that affects the outcome (including the RNG) lives in [`Sim`], so a clone
//! of it plus the swaps (and debug setups) that followed reproduces the same game. Replays rely on this.

mod event;
mod grid;
mod matching;
mod rng;
mod setup;
#[cfg(test)]
mod tests;

pub use event::*;
pub use grid::*;
pub use setup::Setup;

use matching::{Colors, classify, crossing, makes_match, match_groups, moves_in};
use rng::Rng;

/// Rows and columns of the board.
pub const SIZE: usize = 8;
/// How many colours of gem there are. A colour is an index below this.
pub const COLORS: usize = 7;
pub const TICK_HZ: f64 = 120.0;
const DT: f32 = 1.0 / TICK_HZ as f32;

/// How long a swap takes.
const SWAP_TICKS: u32 = 24;
/// How long a gem takes to vanish. Until then it holds up the gems above it.
const CLEAR_TICKS: u32 = 30;
/// How long a special gem caught in an explosion waits before it goes off too.
const FUSE_TICKS: u32 = 14;
/// How long a lightning gem takes to go off. Until then nothing starts to fall.
pub const STRIKE_TICKS: u32 = 150;
/// How long its lightning plays before it destroys anything.
pub const STRIKE_DELAY: u32 = 90;
/// How long it then takes to destroy the gems, one after another from the lightning gem outwards.
pub const STRIKE_SPREAD: u32 = 60;
/// How far the explosion of a flame gem reaches from its centre, in cells: 3 x 3.
const BLAST_REACH: f32 = 1.5;
/// Points for each gem an explosion destroys, multiplied by the position in the chain.
const BLAST_POINTS: u32 = 20;
/// How often to redraw the colours of new gems that would leave no move.
const RECOLOR_ATTEMPTS: u32 = 20;
/// Rows per second squared.
const GRAVITY: f32 = 38.0;
/// Rows per second.
const MAX_FALL: f32 = 18.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum GemState {
    /// At rest, or falling if `y` is still above its row.
    Free,
    /// Trading places with the gem at `with`.
    Swapping {
        with: Pos,
        ticks: u32,
        returning: bool,
    },
    Clearing {
        ticks: u32,
        cause: Cause,
    },
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Gem {
    pub id: u32,
    pub color: usize,
    /// Vertical position in rows. A gem owns the cell it is falling to, so `y <= row`.
    pub y: f32,
    /// Falling speed in rows per second.
    vy: f32,
    pub state: GemState,
    /// Never a [`SpecialKind::Hypercube`] so far.
    pub special: Option<SpecialKind>,
    /// Burns down while the gem is free, so a gem hit in mid-swap finishes the swap first.
    fuse: Option<Fuse>,
    /// Set while the gem is being moved by a player's move, directly or by cascade.
    cause: Option<Cause>,
}

impl Gem {
    fn at_rest(&self, row: usize) -> bool {
        self.state == GemState::Free && self.fuse.is_none() && self.y == row as f32
    }

    pub fn is_flame(&self) -> bool {
        self.special == Some(SpecialKind::Flame)
    }

    pub fn is_lightning(&self) -> bool {
        self.special == Some(SpecialKind::Lightning)
    }

    /// Whether the gem waits to be destroyed by lightning. It stays where it is until then.
    fn is_held(&self) -> bool {
        self.fuse.is_some_and(|fuse| fuse.struck)
    }

    /// Whether the gem is being destroyed, or is about to be.
    fn is_doomed(&self) -> bool {
        self.fuse.is_some() || matches!(self.state, GemState::Clearing { .. })
    }

    /// Have lightning from a lightning gem at `y` and `from_col` destroy this gem in its turn.
    fn strike(&mut self, col: usize, y: f32, from_col: usize, cause: Cause) {
        let away = (self.y - y).abs().max(col.abs_diff(from_col) as f32);
        self.vy = 0.0;
        self.fuse = Some(Fuse {
            ticks: strike_delay(away, strike_reach(y, from_col)),
            cause,
            struck: true,
            spent: false,
        });
    }

    fn blasted(&self, col: usize) -> Blasted {
        Blasted {
            y: self.y,
            col,
            color: self.color,
        }
    }

    /// Progress of the current swap or clear, 0 to 1.
    pub fn progress(&self) -> f32 {
        match self.state {
            GemState::Free => 0.0,
            GemState::Swapping { ticks, .. } => ticks as f32 / SWAP_TICKS as f32,
            GemState::Clearing { ticks, .. } => ticks as f32 / CLEAR_TICKS as f32,
        }
    }
}

/// A gem that an explosion has reached but not yet destroyed.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Fuse {
    ticks: u32,
    cause: Cause,
    /// Whether it was lit by lightning.
    struck: bool,
    /// Whether the gem has gone off already, if it is a special gem.
    spent: bool,
}

/// A special gem that is to go off on this tick. The gem itself may already have been made
/// anew as another kind.
struct Detonation {
    at: Pos,
    kind: SpecialKind,
    cause: Cause,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Cell {
    /// A hole remembers what made it, so that gems falling into it join the chain.
    Empty(Option<Cause>),
    Gem(Gem),
}

impl Cell {
    /// What the cell is part of: what is destroying its gem, or else what moved it.
    fn cause(&self) -> Option<Cause> {
        match self {
            Cell::Empty(cause) => *cause,
            Cell::Gem(gem) => match (gem.fuse, gem.state) {
                (Some(fuse), _) => Some(fuse.cause),
                (None, GemState::Clearing { cause, .. }) => Some(cause),
                (None, _) => gem.cause,
            },
        }
    }
}

/// A move whose cascades are still running, and what it has scored so far.
#[derive(Clone, Copy, PartialEq, Debug)]
struct ActiveMove {
    id: MoveId,
    points: u32,
}

/// A game: the board, the score, and everything that decides what happens next.
#[derive(Clone, PartialEq, Debug)]
pub struct Sim {
    cells: [[Cell; SIZE]; SIZE],
    rng: Rng,
    next_gem: u32,
    next_move: MoveId,
    active: Vec<ActiveMove>,
    /// Ticks until gems may start to fall again, after a lightning gem has gone off.
    hold: u32,
    pub tick: u64,
    pub score: u32,
}

impl Sim {
    pub fn new(seed: u64) -> Self {
        let mut sim = Self {
            cells: [[Cell::Empty(None); SIZE]; SIZE],
            rng: Rng::new(seed),
            next_gem: 0,
            next_move: 0,
            active: Vec::new(),
            hold: 0,
            tick: 0,
            score: 0,
        };
        let colors = sim.fresh_colors();
        for (row, line) in colors.iter().enumerate() {
            for (col, &color) in line.iter().enumerate() {
                // Drop in from above, bottom rows first.
                let y = row as f32 - SIZE as f32 - (SIZE - row) as f32 * 0.3;
                sim.cells[row][col] = Cell::Gem(sim.new_gem(color, y, None));
            }
        }
        sim
    }

    fn new_gem(&mut self, color: usize, y: f32, cause: Option<Cause>) -> Gem {
        self.next_gem += 1;
        Gem {
            id: self.next_gem,
            color,
            y,
            vy: 0.0,
            state: GemState::Free,
            special: None,
            fuse: None,
            cause,
        }
    }

    /// Random colours with no ready-made match and at least one move.
    fn fresh_colors(&mut self) -> [[usize; SIZE]; SIZE] {
        loop {
            let mut colors = [[0; SIZE]; SIZE];
            for row in 0..SIZE {
                for col in 0..SIZE {
                    colors[row][col] = loop {
                        let c = self.rng.color();
                        let across =
                            col >= 2 && colors[row][col - 1] == c && colors[row][col - 2] == c;
                        let down =
                            row >= 2 && colors[row - 1][col] == c && colors[row - 2][col] == c;
                        if !across && !down {
                            break c;
                        }
                    };
                }
            }
            if !moves_in(&colors.map(|line| line.map(Some))).is_empty() {
                return colors;
            }
        }
    }

    pub fn gem(&self, p: Pos) -> Option<&Gem> {
        match &self.cells[p.row][p.col] {
            Cell::Gem(gem) => Some(gem),
            Cell::Empty(_) => None,
        }
    }

    fn gem_mut(&mut self, p: Pos) -> Option<&mut Gem> {
        match &mut self.cells[p.row][p.col] {
            Cell::Gem(gem) => Some(gem),
            Cell::Empty(_) => None,
        }
    }

    pub fn gems(&self) -> impl Iterator<Item = (Pos, &Gem)> {
        positions().filter_map(|p| Some((p, self.gem(p)?)))
    }

    pub fn is_at_rest(&self, p: Pos) -> bool {
        self.gem(p).is_some_and(|gem| gem.at_rest(p.row))
    }

    pub fn can_swap(&self, swap: Swap) -> bool {
        swap.from.adjacent(swap.to) && self.is_at_rest(swap.from) && self.is_at_rest(swap.to)
    }

    /// Whether every cell holds a gem at rest.
    pub fn is_settled(&self) -> bool {
        positions().all(|p| self.is_at_rest(p))
    }

    /// Swaps that would match right now, using only gems at rest.
    pub fn available_moves(&self) -> Vec<Swap> {
        moves_in(&self.colors_at_rest())
    }

    /// The id the next accepted swap will get.
    pub fn next_move_id(&self) -> MoveId {
        self.next_move
    }

    /// The colours that can match right now.
    fn colors_at_rest(&self) -> Colors {
        self.colors_where(|p| self.is_at_rest(p))
    }

    fn colors_where(&self, include: impl Fn(Pos) -> bool) -> Colors {
        let mut colors = [[None; SIZE]; SIZE];
        for (p, gem) in self.gems() {
            if include(p) {
                colors[p.row][p.col] = Some(gem.color);
            }
        }
        colors
    }

    /// Start a swap. Returns false, changing nothing, unless both gems are at rest.
    pub fn swap(&mut self, swap: Swap) -> bool {
        if !self.can_swap(swap) {
            return false;
        }
        let cause = Cause {
            move_id: self.next_move,
            depth: 0,
        };
        self.next_move += 1;
        self.active.push(ActiveMove {
            id: cause.move_id,
            points: 0,
        });
        self.begin_swap(swap, cause, false);
        true
    }

    fn begin_swap(&mut self, swap: Swap, cause: Cause, returning: bool) {
        for (p, with) in [(swap.from, swap.to), (swap.to, swap.from)] {
            if let Some(gem) = self.gem_mut(p) {
                gem.cause = Some(cause);
                gem.state = GemState::Swapping {
                    with,
                    ticks: 0,
                    returning,
                };
            }
        }
    }

    /// Advance by one tick. The order of the phases is part of the rules.
    pub fn step(&mut self) -> Vec<Event> {
        let mut events = Vec::new();
        self.tick += 1;
        self.advance_clears();
        let swapped = self.advance_swaps(&mut events);
        if self.hold > 0 {
            // Only gems that are falling already go on, to the cells they own.
            self.hold -= 1;
        } else {
            self.apply_gravity();
            self.spawn_gems();
        }
        self.move_falling_gems(&mut events);
        self.find_matches(&swapped, &mut events);
        self.finish_moves(&mut events);
        self.shuffle_if_stuck(&mut events);
        events
    }

    /// Turn gems that have finished clearing into holes.
    fn advance_clears(&mut self) {
        for cell in self.cells.iter_mut().flatten() {
            if let Cell::Gem(gem) = cell
                && let GemState::Clearing { ticks, cause } = &mut gem.state
            {
                *ticks += 1;
                if *ticks >= CLEAR_TICKS {
                    *cell = Cell::Empty(Some(Cause {
                        depth: cause.depth + 1,
                        ..*cause
                    }));
                }
            }
        }
    }

    /// Returns the cells whose swap completed on this tick.
    fn advance_swaps(&mut self, events: &mut Vec<Event>) -> Vec<Pos> {
        let mut done = Vec::new();
        for p in positions() {
            if let Some(gem) = self.gem_mut(p)
                && let GemState::Swapping {
                    with,
                    ticks,
                    returning,
                } = &mut gem.state
            {
                *ticks += 1;
                // Each pair is seen twice; handle it from its first cell.
                if *ticks >= SWAP_TICKS && (p.row, p.col) < (with.row, with.col) {
                    done.push((p, *with, *returning));
                }
            }
        }

        let mut landed = Vec::new();
        for (a, b, returning) in done {
            self.exchange(a, b);
            if !returning && self.is_swap_wasted(a, b) {
                if let Some(cause) = self.gem(a).and_then(|gem| gem.cause) {
                    self.begin_swap(Swap { from: a, to: b }, cause, true);
                }
                events.push(Event::SwapRejected);
            } else {
                landed.extend([a, b]);
            }
        }
        landed
    }

    /// Trade the contents of two cells, and put both gems at rest.
    fn exchange(&mut self, a: Pos, b: Pos) {
        let (cell_a, cell_b) = (self.cells[a.row][a.col], self.cells[b.row][b.col]);
        self.cells[a.row][a.col] = cell_b;
        self.cells[b.row][b.col] = cell_a;
        for p in [a, b] {
            if let Some(gem) = self.gem_mut(p) {
                gem.y = p.row as f32;
                gem.vy = 0.0;
                gem.state = GemState::Free;
            }
        }
    }

    /// Whether the gems that have just traded places must go back, as they made no match.
    /// Judged against the board as it is now, not as it was when the swap began.
    fn is_swap_wasted(&self, a: Pos, b: Pos) -> bool {
        // A swap interrupted by an explosion has nothing to go back to.
        if [a, b]
            .iter()
            .any(|&p| self.gem(p).is_some_and(Gem::is_doomed))
        {
            return false;
        }
        let colors = self.colors_at_rest();
        !makes_match(&colors, a) && !makes_match(&colors, b)
    }

    /// Reassign gems above holes to the cells they will land in.
    fn apply_gravity(&mut self) {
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
    fn spawn_gems(&mut self) {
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
        for _ in 0..RECOLOR_ATTEMPTS {
            let landed = self.colors_where(|p| self.gem(p).is_some_and(|gem| !gem.is_doomed()));
            if !moves_in(&landed).is_empty() {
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

    fn move_falling_gems(&mut self, events: &mut Vec<Event>) {
        let mut has_landed = false;
        for col in 0..SIZE {
            // The gem below, already moved this tick.
            let mut below: Option<(f32, f32)> = None;
            for row in (0..SIZE).rev() {
                let Some(gem) = self.gem_mut(Pos::new(row, col)) else {
                    continue;
                };
                let floor = row as f32;
                if gem.state == GemState::Free && !gem.is_held() && gem.y < floor {
                    gem.vy = (gem.vy + GRAVITY * DT).min(MAX_FALL);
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

    /// Clear the matches among the gems at rest, and set off the special gems that were hit.
    /// `swapped` are the cells whose swap completed on this tick.
    fn find_matches(&mut self, swapped: &[Pos], events: &mut Vec<Event>) {
        let mut going_off = self.burn_fuses(events);
        // Special gems created on this tick, which are safe from its explosions.
        let mut created = Vec::new();
        let mut matched_cells = Vec::new();
        for (color, cells) in match_groups(&self.colors_at_rest()) {
            // Matches only form when a gem comes to rest, and those always carry a cause,
            // except for the opening drop, which is dealt without matches.
            let Some(cause) = self.strongest_cause(&cells) else {
                continue;
            };
            going_off.extend(cells.iter().filter_map(|&at| {
                let kind = self.gem(at)?.special?;
                Some(Detonation { at, kind, cause })
            }));
            let matched = self.clear_match(color, cells, cause, swapped);
            if matched.special.is_some_and(SpecialKind::is_created) {
                created.push(matched.origin);
            }
            matched_cells.extend_from_slice(&matched.cells);
            events.push(Event::Matched(matched));
        }
        for detonation in going_off {
            if detonation.kind == SpecialKind::Lightning {
                self.hold = STRIKE_TICKS;
                self.delay_clears(&detonation, &matched_cells);
            }
            let explosion = self.explode(detonation, &created);
            events.push(Event::Exploded(explosion));
        }
        self.release_resting_gems();
    }

    /// Have a lightning gem, and the gems matched with it that are in its row or column, wait
    /// for the lightning like the others it hits.
    fn delay_clears(&mut self, detonation: &Detonation, matched: &[Pos]) {
        let &Detonation { at, kind, cause } = detonation;
        let y = self.gem(at).map_or(at.row as f32, |gem| gem.y);
        for p in positions() {
            let is_center = p == at;
            let Some(gem) = self.gem_mut(p) else { continue };
            // Other special gems in the match go off by themselves.
            let is_included = is_center
                || matched.contains(&p)
                    && gem.special.is_none()
                    && kind.reaches(gem.y - y, p.col.abs_diff(at.col));
            // Those that started on this tick. A gem made anew is not clearing.
            if is_included && matches!(gem.state, GemState::Clearing { ticks: 0, .. }) {
                gem.state = GemState::Free;
                gem.strike(p.col, y, at.col, cause);
                if let Some(fuse) = &mut gem.fuse {
                    fuse.spent = true;
                }
            }
        }
    }

    fn strongest_cause(&self, cells: &[Pos]) -> Option<Cause> {
        cells
            .iter()
            .filter_map(|&p| self.gem(p)?.cause)
            .fold(None, |best, cause| Cause::strongest(best, Some(cause)))
    }

    /// Score a match and start clearing its gems, except one that becomes a special gem.
    fn clear_match(
        &mut self,
        color: usize,
        cells: Vec<Pos>,
        cause: Cause,
        swapped: &[Pos],
    ) -> Match {
        let special = classify(&cells);
        let points = points_for(cells.len(), cause.depth);
        let origin = cells
            .iter()
            .copied()
            .find(|p| swapped.contains(p))
            .or_else(|| crossing(&cells))
            .unwrap_or(cells[cells.len() / 2]);
        for &p in &cells {
            let Some(gem) = self.gem_mut(p) else { continue };
            if p == origin && special.is_some_and(SpecialKind::is_created) {
                // If it was a special gem already, it goes off and is made anew.
                gem.special = special;
            } else {
                gem.state = GemState::Clearing { ticks: 0, cause };
            }
        }
        self.award(points, cause);
        Match {
            cells,
            color,
            origin,
            special,
            cause,
            points,
        }
    }

    /// Gems that came to rest without matching have left their chain.
    fn release_resting_gems(&mut self) {
        for p in positions() {
            if self.is_at_rest(p)
                && let Some(gem) = self.gem_mut(p)
            {
                gem.cause = None;
            }
        }
    }

    /// Add points to the score and to the move that earned them.
    fn award(&mut self, points: u32, cause: Cause) {
        self.score += points;
        if let Some(m) = self.active.iter_mut().find(|m| m.id == cause.move_id) {
            m.points += points;
        }
    }

    /// Clear the gems whose fuse has run out. Returns the special gems among them, and reports
    /// the others if lightning struck them.
    fn burn_fuses(&mut self, events: &mut Vec<Event>) -> Vec<Detonation> {
        let mut going_off = Vec::new();
        for p in positions() {
            if let Some(gem) = self.gem_mut(p)
                && let Some(fuse) = &mut gem.fuse
            {
                if fuse.ticks > 0 {
                    fuse.ticks -= 1;
                    continue;
                }
                // A swap ends first.
                if gem.state != GemState::Free {
                    continue;
                }
                let Fuse {
                    cause,
                    struck,
                    spent,
                    ..
                } = *fuse;
                gem.fuse = None;
                gem.state = GemState::Clearing { ticks: 0, cause };
                if let Some(kind) = gem.special
                    && !spent
                {
                    going_off.push(Detonation { at: p, kind, cause });
                } else if struck {
                    events.push(Event::Struck(gem.blasted(p.col)));
                }
            }
        }
        going_off
    }

    /// Destroy the gems within reach of a special gem, except those in `spared`. They are hit
    /// where they are drawn, so a gem falling past is caught, and one that has yet to arrive
    /// is not. Lightning settles at once what it hits, but destroys it later.
    fn explode(&mut self, detonation: Detonation, spared: &[Pos]) -> Explosion {
        let Detonation {
            at: center,
            kind,
            cause,
        } = detonation;
        let y = self.gem(center).map_or(center.row as f32, |gem| gem.y);
        let is_strike = kind == SpecialKind::Lightning;
        let mut gems = Vec::new();
        let mut hits = 0;
        for p in positions() {
            if p == center || spared.contains(&p) {
                continue;
            }
            let Some(gem) = self.gem_mut(p) else { continue };
            // Gems above the top edge are out of sight, and out of reach.
            if gem.is_doomed()
                || gem.y < -0.5
                || !kind.reaches(gem.y - y, p.col.abs_diff(center.col))
            {
                continue;
            }
            hits += 1;
            let is_special = gem.special.is_some();
            if is_strike {
                gem.strike(p.col, y, center.col, cause);
                continue;
            }
            if is_special || gem.state != GemState::Free {
                let ticks = if is_special { FUSE_TICKS } else { 0 };
                gem.fuse = Some(Fuse {
                    ticks,
                    cause,
                    struck: false,
                    spent: false,
                });
            } else {
                gem.state = GemState::Clearing { ticks: 0, cause };
            }
            if !is_special {
                gems.push(gem.blasted(p.col));
            }
        }
        let points = BLAST_POINTS * hits * (cause.depth + 1);
        self.award(points, cause);
        Explosion {
            kind,
            y,
            col: center.col,
            gems,
            cause,
            points,
        }
    }

    /// Report the moves that no gem or hole on the board belongs to any more.
    fn finish_moves(&mut self, events: &mut Vec<Event>) {
        if self.active.is_empty() {
            return;
        }
        let running: Vec<MoveId> = self
            .cells
            .iter()
            .flatten()
            .filter_map(Cell::cause)
            .map(|cause| cause.move_id)
            .collect();
        self.active.retain(|m| {
            let is_running = running.contains(&m.id);
            if !is_running {
                events.push(Event::MoveFinished {
                    move_id: m.id,
                    points: m.points,
                });
            }
            is_running
        });
    }

    /// Recolour the board if it has come to rest without a move left.
    fn shuffle_if_stuck(&mut self, events: &mut Vec<Event>) {
        if !self.is_settled() || !self.available_moves().is_empty() {
            return;
        }
        let colors = self.fresh_colors();
        for p in positions() {
            if let Some(gem) = self.gem_mut(p) {
                gem.color = colors[p.row][p.col];
            }
        }
        events.push(Event::Shuffled);
    }
}

impl SpecialKind {
    /// Whether a match that earns this gem leaves one behind.
    fn is_created(self) -> bool {
        self != Self::Hypercube
    }

    /// Whether this gem, going off, destroys one that is `down` rows below it (above if
    /// negative) and `across` columns to the side.
    fn reaches(self, down: f32, across: usize) -> bool {
        match self {
            Self::Flame => across <= 1 && down.abs() < BLAST_REACH,
            // Of a column of gems falling past, exactly one is level with it.
            Self::Lightning => across == 0 || (-0.5..0.5).contains(&down),
            Self::Hypercube => false,
        }
    }
}

/// How many cells it is from a lightning gem to the edge of the board farthest from it.
pub fn strike_reach(y: f32, col: usize) -> usize {
    let last = SIZE - 1;
    let row = (y.round().max(0.0) as usize).min(last);
    row.max(last - row).max(col).max(last - col)
}

/// When lightning that goes `reach` cells destroys a gem that is `away` cells from its start.
fn strike_delay(away: f32, reach: usize) -> u32 {
    STRIKE_DELAY + (away / reach as f32 * STRIKE_SPREAD as f32).round() as u32
}

/// 50, 100, 250, 400... for 3, 4, 5, 6... gems, multiplied by the position in the chain.
fn points_for(gems: usize, depth: u32) -> u32 {
    let base = match gems {
        0..=3 => 50,
        4 => 100,
        n => 250 + 150 * (n as u32 - 5),
    };
    base * (depth + 1)
}

/// The level reached with `score`. Each level takes 1500 points more than the last.
pub fn level_for(score: u32) -> u32 {
    (1..).find(|n| score < 750 * n * (n + 1)).unwrap_or(1)
}
