//! Special gems going off: what they hit, when it is destroyed, and what that scores.

use super::{
    Blasted, CUBE_CHARGE, Cause, EVERY_COLOR, Event, Explosion, Gem, GemState, Leap, Pos, SIZE,
    Sim, SpecialKind, Swap,
    gem::{CLEAR_TICKS, Fuse},
    leaps, positions,
};

/// How long a special gem caught in an explosion waits before it goes off too.
const FUSE_TICKS: u32 = 14;
/// How long the lightning of a lightning gem plays before it destroys anything.
pub const STRIKE_DELAY: u32 = 90;
/// How long it then takes to destroy the gems, one after another from the gem outwards.
pub const STRIKE_SPREAD: u32 = 60;
/// How long it takes in all, until the last gem it destroys has vanished. Until then nothing starts to
/// fall, so that everything falls at once.
pub const STRIKE_TICKS: u32 = STRIKE_DELAY + STRIKE_SPREAD + CLEAR_TICKS;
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
                partner,
                ..Fuse::new(0, cause)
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
                if let Some(leap) = fuse.leap
                    && fuse.ticks <= leap.charge()
                {
                    events.push(Event::Leapt(leap));
                    fuse.leap = None;
                }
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
    /// A hypercube strikes one after another, from the bottom right to the left and row by row up.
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
        // Those to be destroyed later, and their cells.
        let mut targets = Vec::new();
        let mut struck = Vec::new();
        let mut swapped = None;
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
                let target = gem.blasted(p.col);
                if partner == Some(gem.id) {
                    swapped = Some(target);
                }
                targets.push(target);
                struck.push(p);
                gem.strike(delay_until_struck((y, center.col), (gem.y, p.col)), cause);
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
                gem.fuse = Some(Fuse::new(ticks, cause));
            } else {
                gem.state = GemState::Clearing { ticks: 0, cause };
            }
            if !is_special {
                gems.push(gem.blasted(p.col));
            }
        }
        if kind == SpecialKind::Hypercube {
            struck.reverse();
            targets.reverse();
            self.plan_leaps(&detonation, y, &struck, &targets);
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
            swapped,
            cause,
            points,
        }
    }

    /// Set when the lightning of a hypercube, which goes off at `y`, strikes each of its targets,
    /// and hold up the board until the last is gone. `struck` are the cells of the targets.
    fn plan_leaps(&mut self, detonation: &Detonation, y: f32, struck: &[Pos], targets: &[Blasted]) {
        let charges: Vec<u32> = targets.iter().map(Blasted::charge).collect();
        let is_all = detonation.color == EVERY_COLOR;
        let is_swapped = detonation.partner.is_some();
        let strikes = leaps::plan(&charges, is_all, is_swapped, &mut self.rng);
        for (i, strike) in strikes.iter().enumerate() {
            let from = strike.from.map(|from| (targets[from].y, targets[from].col));
            let ticks = strike.at + charges[i];
            self.hold = self.hold.max(ticks + CLEAR_TICKS);
            if let Some(fuse) = self.gem_mut(struck[i]).and_then(|gem| gem.fuse.as_mut()) {
                fuse.ticks = ticks;
                fuse.leap = Some(Leap {
                    from: from.unwrap_or((y, detonation.at.col)),
                    to: targets[i],
                    is_all,
                });
            }
        }
    }

    /// Have a lightning gem or a hypercube, and the gems matched on this tick that it hits, wait
    /// for their turn like the others it hits. A hypercube only waits itself.
    pub(super) fn delay_clears(&mut self, detonation: &Detonation, matched: &[Pos]) {
        let &Detonation {
            at, kind, cause, ..
        } = detonation;
        let is_cube = kind == SpecialKind::Hypercube;
        let y = self.gem(at).map_or(at.row as f32, |gem| gem.y);
        for p in positions() {
            let is_center = p == at;
            let Some(gem) = self.gem_mut(p) else { continue };
            // Other special gems in the match go off by themselves.
            let is_included = is_center
                || !is_cube
                    && matched.contains(&p)
                    && gem.special.is_none()
                    && detonation.hits(y, gem, p.col);
            // Those that started on this tick. A gem made anew is not clearing.
            if is_included && matches!(gem.state, GemState::Clearing { ticks: 0, .. }) {
                gem.state = GemState::Free;
                let ticks = if is_cube {
                    CUBE_CHARGE
                } else {
                    delay_until_struck((y, at.col), (gem.y, p.col))
                };
                gem.strike(ticks, cause);
                if let Some(fuse) = &mut gem.fuse {
                    fuse.spent = true;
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
}

/// How many cells it is from a lightning gem to the edge of the board farthest from it.
pub fn strike_reach(y: f32, col: usize) -> usize {
    let last = SIZE - 1;
    let row = (y.round().max(0.0) as usize).min(last);
    row.max(last - row).max(col).max(last - col)
}

/// When a lightning gem destroys a gem. Both places are a `y` and a column.
fn delay_until_struck(from: (f32, usize), to: (f32, usize)) -> u32 {
    let away = (to.0 - from.0).abs().max(to.1.abs_diff(from.1) as f32);
    let part = away / strike_reach(from.0, from.1) as f32;
    STRIKE_DELAY + (part * STRIKE_SPREAD as f32).round() as u32
}
