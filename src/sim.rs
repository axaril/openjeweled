//! The game rules: a deterministic, fixed-timestep simulation with no engine types.
//!
//! The board is *live*. There is no global "resolving" phase: every gem is
//! independently idle, falling, swapping or clearing, and a swap only needs its own
//! two gems to be at rest.
//!
//! Everything that affects the outcome (including the RNG) lives in [`Sim`], so a clone
//! of it plus the swaps that followed reproduces the same game. Replays rely on this.

pub const SIZE: usize = 8;
pub const COLORS: usize = 7;
pub const TICK_HZ: f64 = 120.0;
const DT: f32 = 1.0 / TICK_HZ as f32;

const SWAP_TICKS: u32 = 24;
const CLEAR_TICKS: u32 = 30;
/// How long a flame gem caught in an explosion waits before it goes off too.
const FUSE_TICKS: u32 = 14;
/// How far an explosion reaches from its centre, in cells: 3 x 3.
const BLAST_REACH: f32 = 1.5;
/// Points for each gem an explosion destroys, multiplied by the position in the chain.
const BLAST_POINTS: u32 = 20;
/// Rows per second squared.
const GRAVITY: f32 = 38.0;
const MAX_FALL: f32 = 18.0;

/// Board coordinates. Row 0 is the top.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub struct Pos {
    pub row: usize,
    pub col: usize,
}

impl Pos {
    pub const fn new(row: usize, col: usize) -> Self {
        Self { row, col }
    }

    pub fn adjacent(self, other: Pos) -> bool {
        self.row.abs_diff(other.row) + self.col.abs_diff(other.col) == 1
    }

    pub fn offset(self, row: i32, col: i32) -> Option<Pos> {
        let r = self.row as i32 + row;
        let c = self.col as i32 + col;
        let range = 0..SIZE as i32;
        (range.contains(&r) && range.contains(&c)).then(|| Pos::new(r as usize, c as usize))
    }
}

/// A swap of two adjacent gems. The only input the simulation takes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Swap {
    /// The gem the player picked up.
    pub from: Pos,
    pub to: Pos,
}

pub type MoveId = u32;

/// A gem that an explosion has reached but not yet destroyed.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Fuse {
    ticks: u32,
    cause: Cause,
}

/// Which player move caused something, and how many matches deep in its chain it is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Cause {
    pub move_id: MoveId,
    pub depth: u32,
}

impl Cause {
    /// The deeper cause wins; the more recent move breaks ties.
    fn strongest(a: Option<Cause>, b: Option<Cause>) -> Option<Cause> {
        a.into_iter().chain(b).max_by_key(|c| (c.depth, c.move_id))
    }
}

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
    vy: f32,
    pub state: GemState,
    /// Only [`SpecialKind::Flame`] is ever created so far.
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

    /// Whether the gem is being destroyed, or is about to be.
    fn is_doomed(&self) -> bool {
        self.fuse.is_some() || matches!(self.state, GemState::Clearing { .. })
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

#[derive(Clone, Copy, PartialEq, Debug)]
enum Cell {
    /// A hole remembers what made it, so that gems falling into it join the chain.
    Empty(Option<Cause>),
    Gem(Gem),
}

/// The special gem a match has earned.
///
/// Every match is classified and reported in [`Event::Matched`], but only flame gems are
/// created. In the other matches all the gems clear as usual.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SpecialKind {
    /// Four in a line. When matched, destroys the gems around it.
    Flame,
    /// An L, T or + shape.
    Star,
    /// Five or more in a line.
    Hypercube,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Match {
    pub cells: Vec<Pos>,
    pub color: usize,
    /// The swapped gem if there is one, otherwise the middle of the match.
    /// This is where a special gem appears.
    pub origin: Pos,
    pub special: Option<SpecialKind>,
    pub cause: Cause,
    pub points: u32,
}

/// A gem destroyed by an explosion, where it was drawn at the time.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Blasted {
    pub y: f32,
    pub col: usize,
    pub color: usize,
}

/// A flame gem going off.
#[derive(Clone, PartialEq, Debug)]
pub struct Explosion {
    /// The centre, in rows. Not a whole number if the gem was falling.
    pub y: f32,
    pub col: usize,
    /// Without the flame gem itself, or any flame gems it has set off.
    pub gems: Vec<Blasted>,
    pub cause: Cause,
    pub points: u32,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Event {
    Matched(Match),
    Exploded(Explosion),
    /// The swap made no match, and the gems are going back.
    SwapRejected,
    /// A move and all its cascades have finished.
    MoveFinished {
        move_id: MoveId,
        points: u32,
    },
    /// There were no moves left, so the board was recoloured.
    Shuffled,
}

#[derive(Clone, Copy, PartialEq, Debug)]
struct ActiveMove {
    id: MoveId,
    points: u32,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Sim {
    cells: [[Cell; SIZE]; SIZE],
    rng: Rng,
    next_gem: u32,
    next_move: MoveId,
    active: Vec<ActiveMove>,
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
        moves_in(&self.colors_where(|p| self.is_at_rest(p)))
    }

    /// The id the next accepted swap will get.
    pub fn next_move_id(&self) -> MoveId {
        self.next_move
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

    /// Advance by one tick.
    pub fn step(&mut self) -> Vec<Event> {
        let mut events = Vec::new();
        self.tick += 1;
        self.advance_clears();
        let swapped = self.advance_swaps(&mut events);
        self.apply_gravity();
        self.spawn_gems();
        self.move_falling_gems();
        self.find_matches(&swapped, &mut events);
        self.finish_moves(&mut events);
        if self.is_settled() && self.available_moves().is_empty() {
            let colors = self.fresh_colors();
            for p in positions() {
                if let Some(gem) = self.gem_mut(p) {
                    gem.color = colors[p.row][p.col];
                }
            }
            events.push(Event::Shuffled);
        }
        events
    }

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
            // A swap interrupted by an explosion has nothing to go back to.
            let hit = [a, b]
                .iter()
                .any(|&p| self.gem(p).is_some_and(Gem::is_doomed));
            if !returning && !hit {
                // Judged against the board as it is now, not as it was when the swap began.
                let colors = self.colors_where(|p| self.is_at_rest(p));
                if !makes_match(&colors, a) && !makes_match(&colors, b) {
                    if let Some(cause) = self.gem(a).and_then(|gem| gem.cause) {
                        self.begin_swap(Swap { from: a, to: b }, cause, true);
                    }
                    events.push(Event::SwapRejected);
                    continue;
                }
            }
            landed.extend([a, b]);
        }
        landed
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
                // A swapping or clearing gem holds up everything above it.
                if gem.state != GemState::Free {
                    continue;
                }
                let cause = Cause::strongest(gem.cause, hole);
                gem.cause = cause;
                self.cells[row][col] = Cell::Gem(gem);
                self.cells[above][col] = Cell::Empty(cause);
            }
        }
    }

    fn spawn_gems(&mut self) {
        let mut spawned = Vec::new();
        for col in 0..SIZE {
            let depth = (0..SIZE)
                .take_while(|&row| self.gem(Pos::new(row, col)).is_none())
                .count();
            if depth == 0 {
                continue;
            }
            let mut y = -1.0_f32;
            let mut vy = 0.0;
            if depth < SIZE
                && let Some(top) = self.gem(Pos::new(depth, col))
                && top.y - 1.0 < y
            {
                y = top.y - 1.0;
                vy = top.vy;
            }
            for row in (0..depth).rev() {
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
        if spawned.is_empty() {
            return;
        }
        // Prefer colours that leave a move on the board once everything lands.
        for _ in 0..20 {
            let landed = self.colors_where(|p| self.gem(p).is_some_and(|gem| !gem.is_doomed()));
            if !moves_in(&landed).is_empty() {
                break;
            }
            for &p in &spawned {
                let color = self.rng.color();
                if let Some(gem) = self.gem_mut(p) {
                    gem.color = color;
                }
            }
        }
    }

    fn move_falling_gems(&mut self) {
        for col in 0..SIZE {
            // The gem below, already moved this tick.
            let mut below: Option<(f32, f32)> = None;
            for row in (0..SIZE).rev() {
                let Some(gem) = self.gem_mut(Pos::new(row, col)) else {
                    continue;
                };
                let floor = row as f32;
                if gem.state == GemState::Free && gem.y < floor {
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
                    }
                }
                below = Some((gem.y, gem.vy));
            }
        }
    }

    fn find_matches(&mut self, swapped: &[Pos], events: &mut Vec<Event>) {
        // Flame gems going off on this tick, and those just created, which are safe from them.
        let mut going_off = self.burn_fuses();
        let mut created = Vec::new();
        let colors = self.colors_where(|p| self.is_at_rest(p));
        for (color, cells) in match_groups(&colors) {
            let cause = cells
                .iter()
                .filter_map(|&p| self.gem(p)?.cause)
                .fold(None, |best, c| Cause::strongest(best, Some(c)));
            // Matches only form when a gem comes to rest, and those always carry a cause,
            // except for the opening drop, which is dealt without matches.
            let Some(cause) = cause else { continue };
            let special = classify(&cells);
            let points = points_for(cells.len(), cause.depth);
            let origin = cells
                .iter()
                .copied()
                .find(|p| swapped.contains(p))
                .unwrap_or(cells[cells.len() / 2]);
            for &p in &cells {
                if let Some(gem) = self.gem_mut(p) {
                    if gem.is_flame() {
                        going_off.push((p, cause));
                    }
                    if p == origin && special == Some(SpecialKind::Flame) {
                        // If it was a flame gem already, it goes off and is made anew.
                        gem.special = special;
                        created.push(p);
                    } else {
                        gem.state = GemState::Clearing { ticks: 0, cause };
                    }
                }
            }
            self.award(points, cause);
            events.push(Event::Matched(Match {
                cells,
                color,
                origin,
                special,
                cause,
                points,
            }));
        }
        for (p, cause) in going_off {
            let explosion = self.explode(p, cause, &created);
            events.push(Event::Exploded(explosion));
        }
        // Gems that came to rest without matching have left their chain.
        for p in positions() {
            if self.is_at_rest(p)
                && let Some(gem) = self.gem_mut(p)
            {
                gem.cause = None;
            }
        }
    }

    fn award(&mut self, points: u32, cause: Cause) {
        self.score += points;
        if let Some(m) = self.active.iter_mut().find(|m| m.id == cause.move_id) {
            m.points += points;
        }
    }

    /// Clear the gems whose fuse has run out. Returns the flame gems among them.
    fn burn_fuses(&mut self) -> Vec<(Pos, Cause)> {
        let mut going_off = Vec::new();
        for p in positions() {
            if let Some(gem) = self.gem_mut(p)
                && gem.state == GemState::Free
                && let Some(fuse) = &mut gem.fuse
            {
                if fuse.ticks > 0 {
                    fuse.ticks -= 1;
                    continue;
                }
                let cause = fuse.cause;
                gem.fuse = None;
                gem.state = GemState::Clearing { ticks: 0, cause };
                if gem.is_flame() {
                    going_off.push((p, cause));
                }
            }
        }
        going_off
    }

    /// Destroy the gems around `center`, except those in `spared`. They are hit where they
    /// are drawn, so a gem falling past is caught, and one that has yet to arrive is not.
    fn explode(&mut self, center: Pos, cause: Cause, spared: &[Pos]) -> Explosion {
        let y = self.gem(center).map_or(center.row as f32, |gem| gem.y);
        let mut gems = Vec::new();
        let mut hits = 0;
        for p in positions() {
            if p == center || p.col.abs_diff(center.col) > 1 || spared.contains(&p) {
                continue;
            }
            let Some(gem) = self.gem_mut(p) else { continue };
            // Gems above the top edge are out of sight, and out of reach.
            if gem.is_doomed() || gem.y < -0.5 || (gem.y - y).abs() >= BLAST_REACH {
                continue;
            }
            hits += 1;
            if gem.is_flame() || gem.state != GemState::Free {
                let ticks = if gem.is_flame() { FUSE_TICKS } else { 0 };
                gem.fuse = Some(Fuse { ticks, cause });
            } else {
                gem.state = GemState::Clearing { ticks: 0, cause };
            }
            if !gem.is_flame() {
                gems.push(Blasted {
                    y: gem.y,
                    col: p.col,
                    color: gem.color,
                });
            }
        }
        let points = BLAST_POINTS * hits * (cause.depth + 1);
        self.award(points, cause);
        Explosion {
            y,
            col: center.col,
            gems,
            cause,
            points,
        }
    }

    fn finish_moves(&mut self, events: &mut Vec<Event>) {
        if self.active.is_empty() {
            return;
        }
        let mut live: Vec<MoveId> = Vec::new();
        for cell in self.cells.iter().flatten() {
            let cause = match cell {
                Cell::Empty(cause) => *cause,
                Cell::Gem(Gem {
                    fuse: Some(fuse), ..
                }) => Some(fuse.cause),
                Cell::Gem(gem) => match gem.state {
                    GemState::Clearing { cause, .. } => Some(cause),
                    _ => gem.cause,
                },
            };
            live.extend(cause.map(|c| c.move_id));
        }
        self.active.retain(|m| {
            let running = live.contains(&m.id);
            if !running {
                events.push(Event::MoveFinished {
                    move_id: m.id,
                    points: m.points,
                });
            }
            running
        });
    }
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

pub fn positions() -> impl Iterator<Item = Pos> {
    (0..SIZE).flat_map(|row| (0..SIZE).map(move |col| Pos::new(row, col)))
}

type Colors = [[Option<usize>; SIZE]; SIZE];

/// How far the same colour extends from `p` in a direction, not counting `p`.
fn reach(colors: &Colors, p: Pos, row: i32, col: i32) -> usize {
    let color = colors[p.row][p.col];
    let mut n = 0;
    let mut at = p;
    while let Some(next) = at.offset(row, col)
        && color.is_some()
        && colors[next.row][next.col] == color
    {
        at = next;
        n += 1;
    }
    n
}

fn makes_match(colors: &Colors, p: Pos) -> bool {
    reach(colors, p, 0, -1) + reach(colors, p, 0, 1) >= 2
        || reach(colors, p, -1, 0) + reach(colors, p, 1, 0) >= 2
}

fn moves_in(colors: &Colors) -> Vec<Swap> {
    let mut moves = Vec::new();
    let mut colors = *colors;
    for a in positions() {
        for (row, col) in [(0, 1), (1, 0)] {
            let Some(b) = a.offset(row, col) else {
                continue;
            };
            let (ca, cb) = (colors[a.row][a.col], colors[b.row][b.col]);
            if ca.is_none() || cb.is_none() || ca == cb {
                continue;
            }
            colors[a.row][a.col] = cb;
            colors[b.row][b.col] = ca;
            // `from` is the gem that completes the match.
            if makes_match(&colors, b) {
                moves.push(Swap { from: a, to: b });
            } else if makes_match(&colors, a) {
                moves.push(Swap { from: b, to: a });
            }
            colors[a.row][a.col] = ca;
            colors[b.row][b.col] = cb;
        }
    }
    moves
}

/// Lines of three or more, merged into one group wherever they share a gem.
fn match_groups(colors: &Colors) -> Vec<(usize, Vec<Pos>)> {
    let mut groups: Vec<(usize, Vec<Pos>)> = Vec::new();
    for (row, col) in [(0, 1), (1, 0)] {
        for start in positions() {
            let Some(color) = colors[start.row][start.col] else {
                continue;
            };
            let len = 1 + reach(colors, start, row, col);
            if reach(colors, start, -row, -col) > 0 || len < 3 {
                continue;
            }
            let mut merged: Vec<Pos> = (0..len as i32)
                .filter_map(|i| start.offset(row * i, col * i))
                .collect();
            groups.retain(|(_, cells)| {
                let touches = cells.iter().any(|p| merged.contains(p));
                if touches {
                    for &p in cells {
                        if !merged.contains(&p) {
                            merged.push(p);
                        }
                    }
                }
                !touches
            });
            merged.sort_by_key(|p| (p.row, p.col));
            groups.push((color, merged));
        }
    }
    groups
}

fn classify(cells: &[Pos]) -> Option<SpecialKind> {
    let mut mask: Colors = [[None; SIZE]; SIZE];
    for p in cells {
        mask[p.row][p.col] = Some(0);
    }
    let longest = |row, col| {
        cells
            .iter()
            .map(|&p| 1 + reach(&mask, p, row, col))
            .max()
            .unwrap_or(0)
    };
    let (across, down) = (longest(0, 1), longest(1, 0));
    if across.max(down) >= 5 {
        Some(SpecialKind::Hypercube)
    } else if across.min(down) >= 3 {
        Some(SpecialKind::Star)
    } else if across.max(down) == 4 {
        Some(SpecialKind::Flame)
    } else {
        None
    }
}

/// SplitMix64. Small, and identical on every platform.
#[derive(Clone, PartialEq, Debug)]
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn color(&mut self) -> usize {
        (self.next() % COLORS as u64) as usize
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Build a settled board from rows of colour digits.
    fn board(rows: [&str; SIZE]) -> Sim {
        let mut sim = Sim::new(1);
        for p in positions() {
            let color = rows[p.row].as_bytes()[p.col] - b'0';
            let gem = sim.gem_mut(p).unwrap();
            gem.color = color as usize;
            gem.y = p.row as f32;
        }
        sim
    }

    /// No matches; swapping (7,2) with (6,2) makes 0 0 0 along the bottom.
    const PLAIN: [&str; SIZE] = [
        "12345612", "34561234", "56123456", "12345612", "34561234", "56123456", "12045612",
        "00561234",
    ];

    pub fn settle(sim: &mut Sim) -> Vec<Event> {
        let mut events = Vec::new();
        for _ in 0..20_000 {
            events.extend(sim.step());
            if sim.is_settled() && sim.active.is_empty() {
                return events;
            }
        }
        panic!("board never settled");
    }

    fn matches(events: &[Event]) -> Vec<&Match> {
        events
            .iter()
            .filter_map(|e| match e {
                Event::Matched(m) => Some(m),
                _ => None,
            })
            .collect()
    }

    fn swap(a: (usize, usize), b: (usize, usize)) -> Swap {
        Swap {
            from: Pos::new(a.0, a.1),
            to: Pos::new(b.0, b.1),
        }
    }

    #[test]
    fn new_boards_settle_without_matching() {
        for seed in 0..50 {
            let mut sim = Sim::new(seed);
            assert!(settle(&mut sim).is_empty());
            assert_eq!(sim.score, 0);
            assert!(!sim.available_moves().is_empty());
        }
    }

    #[test]
    fn matching_swap_clears_and_refills() {
        let mut sim = board(PLAIN);
        assert!(sim.swap(swap((6, 2), (7, 2))));
        let events = settle(&mut sim);
        let first = matches(&events)[0];
        assert_eq!(
            first.cells,
            [(7, 0), (7, 1), (7, 2)].map(|(r, c)| Pos::new(r, c))
        );
        assert_eq!(first.origin, Pos::new(7, 2));
        assert_eq!((first.points, first.special), (50, None));
        assert_eq!(sim.gems().count(), SIZE * SIZE);
    }

    #[test]
    fn swap_without_a_match_goes_back() {
        let mut sim = board(PLAIN);
        let before = sim.colors_where(|_| true);
        assert!(sim.swap(swap((0, 0), (0, 1))));
        let events = settle(&mut sim);
        assert!(events.contains(&Event::SwapRejected));
        assert_eq!(sim.colors_where(|_| true), before);
        assert_eq!(sim.score, 0);
    }

    #[test]
    fn rejects_distant_and_moving_gems() {
        let mut sim = board(PLAIN);
        assert!(!sim.swap(swap((0, 0), (0, 2))));
        assert!(!sim.swap(swap((0, 0), (1, 1))));
        assert!(sim.swap(swap((0, 0), (0, 1))));
        assert!(!sim.swap(swap((0, 1), (0, 2))), "already swapping");
    }

    #[test]
    fn can_swap_while_other_gems_fall() {
        let mut sim = board(PLAIN);
        assert!(sim.swap(swap((6, 2), (7, 2))));
        while sim.gem(Pos::new(0, 0)).is_some_and(|gem| gem.y >= 0.0) {
            sim.step();
        }
        assert!(!sim.is_settled());
        assert!(!sim.can_swap(swap((0, 0), (0, 1))), "these are falling");
        assert!(sim.swap(swap((0, 6), (0, 7))), "these are not");
    }

    /// Swapping (5,2) with (6,2) makes a row of four 0s.
    const FOUR: [&str; SIZE] = [
        "12345612", "34561234", "56123456", "12345612", "34561234", "56023456", "00405612",
        "34561234",
    ];

    fn explosions(events: &[Event]) -> Vec<&Explosion> {
        events
            .iter()
            .filter_map(|e| match e {
                Event::Exploded(e) => Some(e),
                _ => None,
            })
            .collect()
    }

    fn make_flame(sim: &mut Sim, row: usize, col: usize) {
        sim.gem_mut(Pos::new(row, col)).unwrap().special = Some(SpecialKind::Flame);
    }

    /// Step until something explodes.
    fn step_to_explosion(sim: &mut Sim) -> Vec<Event> {
        for _ in 0..200 {
            let events = sim.step();
            if !explosions(&events).is_empty() {
                return events;
            }
        }
        panic!("nothing exploded");
    }

    fn is_clearing(sim: &Sim, row: usize, col: usize) -> bool {
        sim.gem(Pos::new(row, col))
            .is_some_and(|gem| matches!(gem.state, GemState::Clearing { .. }))
    }

    #[test]
    fn four_in_a_row_leaves_a_flame_gem_where_the_swap_was() {
        let mut sim = board(FOUR);
        let id = sim.gem(Pos::new(5, 2)).unwrap().id;
        assert!(sim.swap(swap((5, 2), (6, 2))));
        for _ in 0..SWAP_TICKS + CLEAR_TICKS / 2 {
            sim.step();
        }
        let flame = sim.gem(Pos::new(6, 2)).unwrap();
        assert_eq!((flame.id, flame.color), (id, 0));
        assert!(flame.is_flame() && sim.is_at_rest(Pos::new(6, 2)));
        assert!([0, 1, 3].iter().all(|&col| is_clearing(&sim, 6, col)));
        assert_eq!(sim.gems().filter(|(_, gem)| gem.is_flame()).count(), 1);
        assert_eq!(sim.score, 100);
    }

    #[test]
    fn a_matched_flame_gem_destroys_the_3x3_around_it() {
        let mut sim = board(PLAIN);
        make_flame(&mut sim, 6, 2);
        assert!(sim.swap(swap((6, 2), (7, 2))));
        let events = step_to_explosion(&mut sim);
        let blast = explosions(&events)[0];
        assert_eq!((blast.y, blast.col), (7.0, 2));
        for p in positions() {
            let near = p.row >= 6 && (1..=3).contains(&p.col);
            let matched = p.row == 7 && p.col <= 2;
            assert_eq!(is_clearing(&sim, p.row, p.col), near || matched, "{p:?}");
        }
        // (7,1) went with the match, which leaves four.
        assert_eq!((blast.gems.len(), blast.points), (4, 80));
        assert_eq!(sim.score, 50 + 80);
        settle(&mut sim);
    }

    #[test]
    fn an_explosion_sets_off_other_flame_gems_after_a_moment() {
        let mut sim = board(PLAIN);
        make_flame(&mut sim, 6, 2);
        make_flame(&mut sim, 6, 3);
        assert!(sim.swap(swap((6, 2), (7, 2))));
        step_to_explosion(&mut sim);
        assert!(!is_clearing(&sim, 6, 3) && !is_clearing(&sim, 5, 4));
        let events = step_to_explosion(&mut sim);
        assert_eq!(
            (explosions(&events)[0].y, explosions(&events)[0].col),
            (6.0, 3)
        );
        assert!(is_clearing(&sim, 6, 3) && is_clearing(&sim, 5, 4));
        settle(&mut sim);
    }

    #[test]
    fn a_flame_gem_in_a_match_of_four_explodes_and_leaves_a_new_one() {
        // The flame gem is either the one swapped in, or another in the row.
        for flame in [(5, 2), (6, 1)] {
            let mut sim = board(FOUR);
            make_flame(&mut sim, flame.0, flame.1);
            assert!(sim.swap(swap((5, 2), (6, 2))));
            let events = step_to_explosion(&mut sim);
            assert_eq!(explosions(&events).len(), 1);
            let gem = sim.gem(Pos::new(6, 2)).unwrap();
            assert!(gem.is_flame() && gem.state == GemState::Free);
            assert!(is_clearing(&sim, 7, 1) && is_clearing(&sim, 5, 2));
        }
    }

    #[test]
    fn a_gem_hit_in_mid_swap_is_destroyed_when_the_swap_ends() {
        let mut sim = board(PLAIN);
        make_flame(&mut sim, 6, 2);
        assert!(sim.swap(swap((6, 2), (7, 2))));
        for _ in 0..SWAP_TICKS / 2 {
            sim.step();
        }
        // Makes no match. Only (6,3) is within reach.
        assert!(sim.swap(swap((6, 3), (6, 4))));
        let hit = sim.gem(Pos::new(6, 3)).unwrap().id;
        step_to_explosion(&mut sim);
        assert!(!is_clearing(&sim, 6, 3));
        for _ in 0..SWAP_TICKS / 2 {
            sim.step();
        }
        assert!(is_clearing(&sim, 6, 4) && !is_clearing(&sim, 6, 3));
        assert_eq!(sim.gem(Pos::new(6, 4)).unwrap().id, hit);
        settle(&mut sim);
    }

    #[test]
    fn classifies_special_matches() {
        let cells = |list: &[(usize, usize)]| {
            let list: Vec<Pos> = list.iter().map(|&(r, c)| Pos::new(r, c)).collect();
            classify(&list)
        };
        assert_eq!(cells(&[(0, 0), (0, 1), (0, 2)]), None);
        assert_eq!(
            cells(&[(0, 0), (0, 1), (0, 2), (0, 3)]),
            Some(SpecialKind::Flame)
        );
        assert_eq!(
            cells(&[(0, 0), (0, 1), (0, 2), (1, 0), (2, 0)]),
            Some(SpecialKind::Star)
        );
        assert_eq!(
            cells(&[(0, 0), (1, 0), (2, 0), (3, 0), (4, 0)]),
            Some(SpecialKind::Hypercube)
        );
    }

    #[test]
    fn crossing_lines_are_one_match() {
        let mut colors: Colors = [[None; SIZE]; SIZE];
        for (r, c) in [(2, 0), (2, 1), (2, 2), (0, 1), (1, 1)] {
            colors[r][c] = Some(3);
        }
        let groups = match_groups(&colors);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].1.len(), 5);
    }

    #[test]
    fn levels() {
        assert_eq!(level_for(0), 1);
        assert_eq!(level_for(1_499), 1);
        assert_eq!(level_for(1_500), 2);
        assert_eq!(level_for(22_490), 5);
        assert_eq!(level_for(22_500), 6);
    }

    /// Swap constantly, including mid-cascade, and check the board stays coherent.
    #[test]
    fn frantic_play_keeps_the_board_intact() {
        for seed in 0..10 {
            let mut sim = Sim::new(seed);
            let mut rng = Rng::new(seed);
            let (mut started, mut finished, mut mid_fall) = (0, 0, 0);
            let (mut exploded, mut points) = (0, 0);
            for tick in 0..20_000 {
                if tick % 17 == 0 {
                    let moves = sim.available_moves();
                    if !moves.is_empty() {
                        let settled = sim.is_settled();
                        let m = moves[rng.next() as usize % moves.len()];
                        assert!(sim.swap(m));
                        started += 1;
                        mid_fall += u32::from(!settled);
                    }
                }
                for event in sim.step() {
                    exploded += u32::from(matches!(event, Event::Exploded(_)));
                    if let Event::MoveFinished { points: p, .. } = event {
                        finished += 1;
                        points += p;
                    }
                }
                for col in 0..SIZE {
                    let mut last = f32::MIN;
                    for row in 0..SIZE {
                        if let Some(gem) = sim.gem(Pos::new(row, col)) {
                            assert!(gem.y <= row as f32);
                            assert!(gem.y - last > 0.999, "gems overlap");
                            last = gem.y;
                        }
                    }
                }
            }
            for event in settle(&mut sim) {
                if let Event::MoveFinished { points: p, .. } = event {
                    finished += 1;
                    points += p;
                }
            }
            assert!(started > 100 && mid_fall > 100 && exploded > 10);
            assert!(finished == started && sim.active.is_empty());
            assert_eq!(points, sim.score, "every point belongs to a move");
        }
    }
}
