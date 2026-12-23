//! Special gems going off: what they hit, when it is destroyed, and what that scores.

use super::{
    Cause, EVERY_COLOR, Event, Explosion, Gem, GemState, Pos, SIZE, Sim, SpecialKind, Swap,
    gem::{CLEAR_TICKS, Fuse},
    positions,
};

/// How long a special gem caught in an explosion waits before it goes off too.
const FUSE_TICKS: u32 = 14;
/// How long the lightning of a lightning gem plays before it destroys anything.
pub const STRIKE_DELAY: u32 = 90;
/// How long it then takes to destroy the gems, one after another from the gem outwards.
pub const STRIKE_SPREAD: u32 = 60;
/// The same for a hypercube. All in all it takes 1.5 seconds, see [`SpecialKind::strike_ticks`].
pub const CUBE_DELAY: u32 = 108;
pub const CUBE_SPREAD: u32 = 42;
/// How far the explosion of a flame gem reaches from its centre, in cells: 3 x 3.
const BLAST_REACH: f32 = 1.5;
/// Points for each gem an explosion destroys, multiplied by the position in the chain.
const BLAST_POINTS: u32 = 20;

/// A special gem that is to go off on this tick. The gem itself may already have been made
/// anew as another kind.
#[derive(Clone, Copy)]
pub(super) struct Detonation {
    pub(super) at: Pos,
    pub(super) kind: SpecialKind,
    /// For a hypercube, that of the gems to destroy, or [`EVERY_COLOR`].
    pub(super) color: usize,
    pub(super) cause: Cause,
    /// See [`Fuse::partner`].
    pub(super) partner: Option<u32>,
}

impl Detonation {
    /// Whether it destroys a gem that is in column `col`. `y` is where it goes off, in rows.
    fn hits(&self, y: f32, gem: &Gem, col: usize) -> bool {
        let (down, across) = (gem.y - y, col.abs_diff(self.at.col));
        match self.kind {
            SpecialKind::Flame => across <= 1 && down.abs() < BLAST_REACH,
            // Of a column of gems falling past, exactly one is level with it.
            SpecialKind::Lightning => across == 0 || (-0.5..0.5).contains(&down),
            SpecialKind::Hypercube => {
                self.color == EVERY_COLOR || !gem.is_hypercube() && gem.color == self.color
            }
        }
    }
}

impl Sim {
    /// If one of the gems to be swapped is a hypercube, have it go off on the next tick instead.
    /// Neither of them moves. Returns whether there is one. Of two, the one picked up goes off.
    pub(super) fn trigger_hypercube(&mut self, swap: Swap, cause: Cause) -> bool {
        let Swap { from, to } = swap;
        let is_cube = |p| self.gem(p).is_some_and(Gem::is_hypercube);
        let (at, other) = match (is_cube(from), is_cube(to)) {
            (false, false) => return false,
            (true, _) => (from, to),
            (false, true) => (to, from),
        };
        let color = match self.gem(other) {
            Some(gem) if !gem.is_hypercube() => gem.color,
            _ => EVERY_COLOR,
        };
        let partner = self.gem(other).map(|gem| gem.id);
        if let Some(cube) = self.gem_mut(at) {
            cube.color = color;
            cube.fuse = Some(Fuse {
                ticks: 0,
                cause,
                struck: false,
                spent: false,
                partner,
            });
        }
        true
    }

    /// Clear the gems whose fuse has run out. Returns the special gems among them, and reports
    /// the others if they were struck.
    pub(super) fn burn_fuses(&mut self, events: &mut Vec<Event>) -> Vec<Detonation> {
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
                    partner,
                    ..
                } = *fuse;
                gem.fuse = None;
                gem.state = GemState::Clearing { ticks: 0, cause };
                if let Some(kind) = gem.special
                    && !spent
                {
                    going_off.push(Detonation {
                        at: p,
                        kind,
                        color: gem.color,
                        cause,
                        partner,
                    });
                } else if struck {
                    events.push(Event::Struck(gem.blasted(p.col)));
                }
            }
        }
        going_off
    }

    /// Destroy the gems within reach of a special gem, except those in `spared`. They are hit
    /// where they are drawn, so a gem falling past is caught, and one that has yet to arrive
    /// is not. A lightning gem or a hypercube settles at once what it hits, but destroys it later.
    pub(super) fn explode(&mut self, detonation: Detonation, spared: &[Pos]) -> Explosion {
        let Detonation {
            at: center,
            kind,
            color,
            cause,
            partner,
        } = detonation;
        let y = self.gem(center).map_or(center.row as f32, |gem| gem.y);
        let mut gems = Vec::new();
        let mut targets = Vec::new();
        let mut first = None;
        let mut hits = 0;
        for p in positions() {
            if p == center || spared.contains(&p) {
                continue;
            }
            let Some(gem) = self.gem_mut(p) else { continue };
            // Gems above the top edge are out of sight, and out of reach.
            if gem.is_doomed() || gem.y < -0.5 || !detonation.hits(y, gem, p.col) {
                continue;
            }
            hits += 1;
            let is_special = gem.special.is_some();
            if gem.is_hypercube() {
                // It goes on to destroy the colour of what set it off.
                gem.color = color;
            }
            if kind.strikes() {
                if partner == Some(gem.id) {
                    first = Some(targets.len());
                }
                targets.push(gem.blasted(p.col));
                gem.strike(
                    delay_until_struck(kind, color, (y, center.col), (gem.y, p.col)),
                    cause,
                );
                if color == EVERY_COLOR
                    && gem.is_hypercube()
                    && let Some(fuse) = &mut gem.fuse
                {
                    // There will be nothing left for it to destroy.
                    fuse.spent = true;
                }
                continue;
            }
            if is_special || gem.state != GemState::Free {
                let ticks = if is_special { FUSE_TICKS } else { 0 };
                gem.fuse = Some(Fuse {
                    ticks,
                    cause,
                    struck: false,
                    spent: false,
                    partner: None,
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
            color,
            y,
            col: center.col,
            gems,
            targets,
            first,
            cause,
            points,
        }
    }

    /// Have a lightning gem or a hypercube, and the gems matched on this tick that it hits, wait
    /// for their turn like the others it hits.
    pub(super) fn delay_clears(&mut self, detonation: &Detonation, matched: &[Pos]) {
        let &Detonation {
            at,
            kind,
            color,
            cause,
            ..
        } = detonation;
        let y = self.gem(at).map_or(at.row as f32, |gem| gem.y);
        for p in positions() {
            let is_center = p == at;
            let Some(gem) = self.gem_mut(p) else { continue };
            // Other special gems in the match go off by themselves.
            let is_included = is_center
                || matched.contains(&p) && gem.special.is_none() && detonation.hits(y, gem, p.col);
            // Those that started on this tick. A gem made anew is not clearing.
            if is_included && matches!(gem.state, GemState::Clearing { ticks: 0, .. }) {
                gem.state = GemState::Free;
                gem.strike(
                    delay_until_struck(kind, color, (y, at.col), (gem.y, p.col)),
                    cause,
                );
                if let Some(fuse) = &mut gem.fuse {
                    fuse.spent = true;
                    if is_center && kind == SpecialKind::Hypercube {
                        // Its light has to come from somewhere until the end.
                        fuse.ticks = CUBE_DELAY + CUBE_SPREAD;
                    }
                }
            }
        }
    }
}

impl SpecialKind {
    /// Whether this gem, going off, destroys others one after another, while nothing falls.
    pub(super) fn strikes(self) -> bool {
        self != Self::Flame
    }

    /// How long it plays before it destroys anything, and how long it then takes to destroy all, if it
    /// [strikes](Self::strikes).
    fn strike_timing(self) -> (u32, u32) {
        match self {
            Self::Hypercube => (CUBE_DELAY, CUBE_SPREAD),
            _ => (STRIKE_DELAY, STRIKE_SPREAD),
        }
    }

    /// How long it takes to go off, until the last gem it destroys has vanished. Until then nothing
    /// starts to fall, so that everything falls at once.
    pub(super) fn strike_ticks(self) -> u32 {
        let (delay, spread) = self.strike_timing();
        delay + spread + CLEAR_TICKS
    }
}

/// How many cells it is from a lightning gem to the edge of the board farthest from it.
pub fn strike_reach(y: f32, col: usize) -> usize {
    let last = SIZE - 1;
    let row = (y.round().max(0.0) as usize).min(last);
    row.max(last - row).max(col).max(last - col)
}

/// The place of a gem if the board is read like a page, but from the bottom up: row by row, each from
/// left to right. It goes from 0 to [`LAST_IN_ORDER`].
pub fn reading_order(y: f32, col: usize) -> usize {
    let last = SIZE - 1;
    (last - (y.round().max(0.0) as usize).min(last)) * SIZE + col
}

pub const LAST_IN_ORDER: usize = SIZE * SIZE - 1;

/// When a special gem of this kind, that destroys this colour, destroys a gem. Both places are a `y`
/// and a column. It goes outwards, but the whole board goes in [`reading_order`].
pub fn delay_until_struck(
    kind: SpecialKind,
    color: usize,
    from: (f32, usize),
    to: (f32, usize),
) -> u32 {
    let part = if kind == SpecialKind::Hypercube && color == EVERY_COLOR {
        reading_order(to.0, to.1) as f32 / LAST_IN_ORDER as f32
    } else {
        let away = (to.0 - from.0).abs().max(to.1.abs_diff(from.1) as f32);
        away / strike_reach(from.0, from.1) as f32
    };
    let (delay, spread) = kind.strike_timing();
    delay + (part * spread as f32).round() as u32
}
