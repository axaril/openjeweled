//! Where and how each gem is drawn, going by the state of the simulation.

use crate::{
    layout::{CELL, at, cell_center, z},
    sim::{COLORS, Ending, Gem, GemState, Move, Pos, SWELL, Sim, Twist},
};
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI};

/// How much nearer the gems of each colour are than those of the one before. Bevy sorts by depth, and
/// draws those that follow each other and look the same in one go, so this saves draw calls. All of
/// them together stay well below the depth of an aura.
const COLOR_DEPTH: f32 = 0.001;

/// Which look and cut a gem has. A hypercube may have no colour, but is not drawn as a gem.
pub(super) fn look(gem: &Gem) -> usize {
    gem.color.min(COLORS - 1)
}

/// Where and how a gem is drawn at this moment.
pub(super) struct Pose {
    /// Fractions are positions between cells.
    row: f32,
    col: f32,
    pub(super) depth: f32,
    pub(super) scale: f32,
    pub(super) alpha: f32,
}

impl Pose {
    /// `gem` is the one at `p` in `sim`.
    pub(super) fn of(sim: &Sim, p: Pos, gem: &Gem) -> Self {
        let mut pose = Self {
            row: gem.y,
            col: p.col as f32,
            depth: z::GEMS + COLOR_DEPTH * look(gem) as f32,
            scale: 1.0,
            alpha: 1.0,
        };
        let progress = gem.progress();
        match gem.state {
            GemState::Free => {}
            GemState::Swapping {
                play: Move::Twist(twist),
                ..
            } => {
                let t = progress * progress * (3.0 - 2.0 * progress);
                pose.twist(p, twist, t);
            }
            GemState::Swapping { play, .. } => {
                let with = play.target(p);
                let t = progress * progress * (3.0 - 2.0 * progress);
                pose.row = p.row as f32 + (with.row as f32 - p.row as f32) * t;
                pose.col += (with.col as f32 - pose.col) * t;
                // One gem passes in front of the other.
                let bulge = 0.12 * (t * PI).sin();
                if (p.row, p.col) < (with.row, with.col) {
                    pose.scale += bulge;
                    pose.depth += 1.0;
                } else {
                    pose.scale -= bulge;
                }
            }
            GemState::Clearing {
                ending: Ending::Burns,
                ..
            } => {
                // Whole until the fire is over it.
                pose.scale = 1.0 + 0.1 * progress;
                pose.alpha = 1.0 - progress.powi(4);
            }
            GemState::Clearing {
                ending: Ending::Joins(id),
                ..
            } if let Some((at, special)) = sim.gems().find(|(_, gem)| gem.id == id) => {
                // Slow at first, then faster and faster. The special gem may itself be moving.
                let target = Self::of(sim, at, special);
                let t = progress * progress;
                pose.row += (target.row - pose.row) * t;
                pose.col += (target.col - pose.col) * t;
                // Over the gems it passes, but behind the special gem, where it disappears.
                pose.depth += 1.0;
                pose.scale = 1.0 - 0.5 * t;
                pose.alpha = 1.0 - progress.powi(6);
            }
            GemState::Clearing { .. } => {
                // Swell briefly, then vanish.
                pose.scale = if progress < SWELL {
                    1.0 + progress * 0.6
                } else {
                    1.15 * (1.0 - (progress - SWELL) / (1.0 - SWELL))
                };
                pose.alpha = 1.0 - progress * progress;
            }
        }
        if gem.special.is_some() {
            // Its fire or lightning reaches over its neighbours.
            pose.depth += 2.0;
        }
        pose
    }

    /// Take the gem at `p` this much of the way through a twist, from 0 to 1.
    pub(super) fn twist(&mut self, p: Pos, twist: Twist, amount: f32) {
        // As rows go down, a positive angle is clockwise.
        let direction = if twist.clockwise { 1.0 } else { -1.0 };
        let turn = Vec2::from_angle(direction * amount * FRAC_PI_2);
        let place = |p: Pos| Vec2::new(p.col as f32, p.row as f32);
        let middle = place(twist.corner) + 0.5;
        let turned = middle + turn.rotate(place(p) - middle);
        (self.row, self.col) = (turned.y, turned.x);
        // The corners pass in front of the gems around the block.
        self.depth += 1.0;
    }

    pub(super) fn transform(&self) -> Transform {
        let center = cell_center(self.row, self.col);
        let size = self.scale * CELL / 2.0;
        at(center, self.depth).with_scale(Vec3::new(size, size, 1.0))
    }
}
