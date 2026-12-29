//! Special gems going off: what they hit, when it is destroyed, and what that scores.

use super::leaps;
use crate::sim::{
    Blasted, CUBE_CHARGE, Cause, EVERY_COLOR, Ending, Event, Explosion, Gem, GemState, Leap, Pos,
    SIZE, Sim, SpecialKind, Swap, TICK_HZ,
    board::{
        Board,
        gem::{BURN_TICKS, CLEAR_TICKS, Fuse},
    },
    positions,
    scoring::explosion_points,
};

// These times are those of Bejeweled 3, in seconds. It counts in hundredths, see [`ticks`].

/// How long a special gem caught in an explosion waits before it goes off too. Until then nothing
/// starts to fall.
const FUSE: f32 = 0.15;
/// How long a new special gem is safe from the explosions of flame gems.
const PROTECTION: f32 = 0.25;
/// How much later each gem that a lightning gem destroys breaks than the one before it, going outwards.
pub const STRIKE_STEP: f32 = 0.11;
/// How long they charge before that. The lightning gem itself breaks right after, before all others.
pub const STRIKE_CHARGE: f32 = 0.68;
/// When its effect is over, besides a [`STRIKE_STEP`] for each cell to the farthest edge.
const STRIKE_END: f32 = 1.10;
/// Any lightning gems beyond the second wait until the one before has gone on for this long, times
/// how many are ahead of it, less one.
const STORM_GAP: f32 = 0.25;
/// How far the explosion of a flame gem reaches from its centre, in cells: 3 x 3.
const BLAST_REACH: f32 = 1.5;

/// A lightning gem or a supernova gem that has gone off, and when that began and will be over.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(in crate::sim) struct Storm {
    started: u64,
    ends: u64,
}

/// A special gem that is to go off on this tick. The gem itself may already have been made
/// anew as another kind.
#[derive(Clone, Copy)]
pub(in crate::sim) struct Detonation {
    pub(in crate::sim) at: Pos,
    pub(in crate::sim) kind: SpecialKind,
    /// For a hypercube, that of the gems to destroy, or [`EVERY_COLOR`].
    pub(in crate::sim) color: usize,
    pub(in crate::sim) cause: Cause,
    /// See [`Fuse::partner`].
    pub(in crate::sim) partner: Option<u32>,
    /// Whether it is no flame gem, but a match made during blazing speed that explodes like one.
    pub(in crate::sim) is_blaze: bool,
}

impl Detonation {
    /// Whether it destroys a gem that is in column `col`. `y` is where it goes off, in rows.
    fn hits(&self, y: f32, gem: &Gem, col: usize) -> bool {
        let (down, across) = (gem.y - y, col.abs_diff(self.at.col));
        match self.kind {
            SpecialKind::Flame => self.burns(y, gem, col),
            // Of a column of gems falling past, exactly one is level with it.
            SpecialKind::Lightning => across == 0 || (-0.5..0.5).contains(&down),
            SpecialKind::Hypercube => {
                self.color == EVERY_COLOR || !gem.is_hypercube() && gem.color == self.color
            }
            // The same for three rows and columns.
            SpecialKind::Supernova => across <= 1 || (-1.5..1.5).contains(&down),
        }
    }

    /// Whether that gem is within reach of a flame gem that goes off here.
    fn burns(&self, y: f32, gem: &Gem, col: usize) -> bool {
        col.abs_diff(self.at.col) <= 1 && (gem.y - y).abs() < BLAST_REACH
    }
}

impl Sim {
    /// Destroy the gems within reach of a special gem, except those in `spared`. They are hit
    /// where they are drawn, so a gem falling past is caught, and one that has yet to arrive
    /// is not. A lightning gem or a hypercube settles at once what it hits, but destroys it later.
    /// A hypercube strikes one after another, from the bottom right to the left and row by row up.
    pub(in crate::sim) fn explode(&mut self, detonation: &Detonation, spared: &[Pos]) -> Explosion {
        let &Detonation {
            at: center,
            kind,
            color,
            cause,
            partner,
            is_blaze,
        } = detonation;
        let y = self.height_at(center);
        let mut gems = Vec::new();
        // Those to be destroyed later, and their cells.
        let mut targets = Vec::new();
        let mut struck = Vec::new();
        let mut swapped = None;
        let mut hits = Vec::new();
        // Those of them that are not special.
        let mut ordinary = 0;
        // Those of these that are as close as a flame gem reaches.
        let mut burnt = 0;
        // Hypercubes that go along with one that destroys the whole board.
        let mut spent = 0;
        let now = self.tick;
        let mut has_lit = false;
        for p in positions() {
            if p == center || spared.contains(&p) {
                continue;
            }
            let Some(gem) = self.gem_mut(p) else { continue };
            // Gems above the top edge are out of sight, and out of reach.
            if gem.is_doomed() || gem.y < -0.5 || !detonation.hits(y, gem, p.col) {
                continue;
            }
            if kind == SpecialKind::Flame && now < gem.protected_until {
                continue;
            }
            hits.push(p);
            let is_special = gem.special.is_some();
            ordinary += u32::from(!is_special);
            burnt += u32::from(!is_special && detonation.burns(y, gem, p.col));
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
                    spent += 1;
                }
                continue;
            }
            if is_special || gem.state != GemState::Free {
                has_lit |= is_special;
                // A fuse of 0 burns out on the next tick.
                let wait = if is_special { ticks(FUSE) - 1 } else { 0 };
                gem.fuse = Some(Fuse::new(wait, cause));
            } else {
                gem.state = GemState::clearing(cause);
            }
            if !is_special {
                gems.push(gem.blasted(p.col));
            }
        }
        if has_lit {
            self.hold = self.hold.max(ticks(FUSE));
        }
        if kind == SpecialKind::Hypercube {
            struck.reverse();
            targets.reverse();
            self.plan_leaps(detonation, y, &struck, &targets);
        }
        let points = self.award(explosion_points(kind, is_blaze, ordinary, burnt), cause);
        if !is_blaze {
            self.stats.add_detonations(kind, 1 + spent);
        }
        self.tally(cause, |tally| {
            tally.add_detonation(kind);
            tally.gems += hits.len() as u32;
        });
        self.credit_to(&hits, cause.move_id);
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
}

impl Board {
    /// If one of the gems to be swapped is a hypercube, have it go off on the next tick instead.
    /// Neither of them moves. Returns whether there is one. Of two, the one picked up goes off.
    pub(in crate::sim) fn trigger_hypercube(&mut self, swap: Swap, cause: Cause) -> bool {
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
        // Neither matched nor hit, so nothing else counts it.
        self.tally(cause, |tally| tally.gems += 1);
        true
    }

    /// Clear the gems whose fuse has run out. Returns the special gems among them, and reports
    /// the others if they were struck.
    pub(in crate::sim) fn burn_fuses(&mut self, events: &mut Vec<Event>) -> Vec<Detonation> {
        let now = self.tick;
        self.storms.retain(|storm| storm.ends > now);
        let mut going_off: Vec<Detonation> = Vec::new();
        for p in positions() {
            let starting = going_off.iter().filter(|other| other.kind.storms()).count();
            let must_wait = self.must_storm_wait(starting);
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
                if gem.special.is_some_and(SpecialKind::storms) && !fuse.spent && must_wait {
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
                gem.state = GemState::clearing(cause);
                if let Some(kind) = gem.special
                    && !spent
                {
                    going_off.push(Detonation {
                        at: p,
                        kind,
                        color: gem.color,
                        cause,
                        partner,
                        is_blaze: false,
                    });
                } else if struck {
                    events.push(Event::Struck(gem.blasted(p.col)));
                }
            }
        }
        going_off
    }

    /// Whether a lightning gem that is due has to wait for those that went off before. `starting`
    /// is how many others go off on this tick.
    fn must_storm_wait(&self, starting: usize) -> bool {
        let ahead = self.storms.len() + starting;
        let Some(last) = self.storms.last().filter(|_| starting == 0) else {
            return ahead >= 2;
        };
        ahead >= 2 && self.tick < last.started + u64::from(ticks(STORM_GAP * (ahead - 1) as f32))
    }

    /// Note that a lightning gem goes off. Returns how many ticks it takes until all is over.
    pub(in crate::sim) fn begin_storm(&mut self, at: Pos) -> u32 {
        let y = self.height_at(at);
        let length = ticks(strike_end(strike_reach(y, at.col)));
        self.storms.push(Storm {
            started: self.tick,
            ends: self.tick + u64::from(length),
        });
        length
    }

    /// Until when a special gem made on this tick is safe from flame gems.
    pub(in crate::sim) fn protected_until(&self) -> u64 {
        self.tick + u64::from(ticks(PROTECTION))
    }

    /// Have all that a flame gem destroys, itself and matched gems included, stay whole until the fire has
    /// covered it, and then be gone. Gems that wait for lightning stay.
    pub(in crate::sim) fn vanish(&mut self, detonation: &Detonation) {
        let at = detonation.at;
        let y = self.height_at(at);
        for p in positions() {
            if let Some(gem) = self.gem_mut(p)
                && detonation.hits(y, gem, p.col)
                && let GemState::Clearing { ticks, ending, .. } = &mut gem.state
            {
                // One that is on its way into a special gem already goes on.
                if *ticks == 0.0 || !matches!(ending, Ending::Joins(_)) {
                    *ending = Ending::Burns;
                }
                // Another explosion does not make it last longer.
                *ticks = ticks.max((CLEAR_TICKS - BURN_TICKS) as f32);
            }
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
    pub(in crate::sim) fn delay_clears(&mut self, detonation: &Detonation, matched: &[Pos]) {
        let &Detonation {
            at, kind, cause, ..
        } = detonation;
        let is_cube = kind == SpecialKind::Hypercube;
        let y = self.height_at(at);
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
            if is_included && matches!(gem.state, GemState::Clearing { ticks: 0.0, .. }) {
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
    pub(in crate::sim) fn strikes(self) -> bool {
        self != Self::Flame
    }

    /// Whether its lightning goes along rows and columns. Those that do wait for each other, see
    /// [`STORM_GAP`].
    pub(in crate::sim) fn storms(self) -> bool {
        matches!(self, Self::Lightning | Self::Supernova)
    }
}

/// How many cells it is from a lightning gem to the edge of the board farthest from it.
pub fn strike_reach(y: f32, col: usize) -> usize {
    let last = SIZE - 1;
    let row = (y.round().max(0.0) as usize).min(last);
    row.max(last - row).max(col).max(last - col)
}

/// When all is over and gems may fall again, for a lightning gem whose lightning goes `reach` cells. In
/// seconds after it goes off.
pub fn strike_end(reach: usize) -> f32 {
    STRIKE_STEP * reach as f32 + STRIKE_END
}

/// The nearest number of ticks to so many seconds.
pub(in crate::sim) fn ticks(seconds: f32) -> u32 {
    (seconds * TICK_HZ as f32).round() as u32
}

/// The fuse of a gem that a lightning gem destroys, or of that gem itself. Both places are a `y`
/// and a column.
fn delay_until_struck(from: (f32, usize), to: (f32, usize)) -> u32 {
    let away = (to.0 - from.0).abs().max(to.1.abs_diff(from.1) as f32);
    // A fuse of 0 burns out on the next tick.
    ticks(STRIKE_STEP * away + STRIKE_CHARGE) - 1
}
