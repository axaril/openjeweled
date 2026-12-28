//! Spawns the effects, each made of what it is drawn with, how long it lasts and how it moves.

use super::{
    COMPLIMENTS, Compliment, Following, GOLDEN,
    art::{CHAIN_FLASH, Drawn, EffectArt},
    motion::{Bursting, Fading, Tumbling},
    screen::warp::Exploding,
    specials::{burst, chain, strike::StrikeMaterial, sun},
};
use crate::{
    game::Game,
    graphics::gem::{self, GEM_COLORS},
    sim::{
        Blasted, COLORS, CUBE_CHARGE, EVERY_COLOR, Explosion, Leap, Match, Pos, Rank, SpecialKind,
        seconds, strike_end, strike_reach,
    },
    window::layout::{BOARD, BOARD_SIZE, CELL, at, cell_center, pos_center, z},
};
use bevy::{ecs::system::SystemParam, prelude::*, sprite::Text2dShadow, sprite_render::Material2d};
use std::f32::consts::FRAC_PI_2;

/// Size of a shard, compared with the piece of the gem it is cut from.
const SHARD_SCALE: f32 = 0.3;

/// How long an explosion lasts, in seconds.
const BLAST_LIFE: f32 = 1.2;

/// How long the picture is bent around it, in seconds. Shorter, as the smoke lingers.
const BLAST_WARP_LIFE: f32 = 0.75;

/// Size of the warp for flame gem destroys.
const BLAST_SIZE: f32 = 1.2;

/// How long the making of a flame gem is shown, in seconds.
const IGNITE_LIFE: f32 = 0.8;

/// The same for a lightning gem.
const CHARGE_LIFE: f32 = 0.7;

/// How long the picture is bent around each gem that lightning destroys, in seconds.
const ZAP_LIFE: f32 = 0.6;

/// Size of the warp for lightning gem destroys.
const ZAP_SIZE: f32 = 1.0;

/// How many gems lightning can destroy at once before each of those warps is smaller. A supernova gem destroys
/// more, and together they would smear the picture.
const ZAP_CROWD: usize = 4;

/// How long the picture is bent around a supernova gem that is made or goes off, in seconds, and the size of
/// each of those warps.
const NOVA_WARP_LIFE: f32 = 0.9;
const NEW_NOVA_SIZE: f32 = 1.0;
const NOVA_SIZE: f32 = 2.4;

/// How long the light of a hypercube that is made is shown, in seconds.
const UNFOLD_LIFE: f32 = 0.8;

/// How long the picture is bent there, in seconds, and the size of that warp.
const FOLD_LIFE: f32 = 0.7;
const FOLD_SIZE: f32 = 0.8;

/// How long the ring and the flares around a hypercube that goes off last, in seconds: until it
/// breaks.
const FLARE_LIFE: f32 = seconds(CUBE_CHARGE);

/// The star in the opening of the main menu, see `ui/intro.rs`: how large it is, compared with the
/// effects of the board, how long its burst lasts, and the size and life of the warp around it.
const STAR_SIZE: f32 = 2.2;
const BURST_LIFE: f32 = 1.1;
const BURST_WARP_SIZE: f32 = 3.4;
const BURST_WARP_LIFE: f32 = 1.3;

/// The picture is bent away from the last tile when the whole board is gold: for how long, in seconds, and
/// how large that warp is.
const GILD_WARP_LIFE: f32 = 1.2;
const GILD_WARP_SIZE: f32 = 3.0;

/// Scatter that needs no RNG: `n` picks a well-spread value from 0 to 1.
fn spread(n: u32) -> f32 {
    (n as f32 * 0.618_034).fract()
}

/// Numbers the effects of a game, to vary them with [`spread`].
#[derive(Default)]
struct Counter(u32);

impl Counter {
    fn next(&mut self) -> u32 {
        self.0 = self.0.wrapping_add(1) % 10_000;
        self.0
    }
}

/// Where the effects are spawned, and what they are made of.
#[derive(SystemParam)]
pub(super) struct Stage<'w, 's> {
    commands: Commands<'w, 's>,
    art: Res<'w, EffectArt>,
    game: Res<'w, Game>,
    counter: Local<'s, Counter>,
}

impl Stage<'_, '_> {
    /// Matched gems only shrink away or are pulled into the special gem they earn, see
    /// `graphics/board/pose.rs`. Shards are for explosions.
    /// `bonus` is the speed bonus it has earned, which is shown as part of its points.
    pub(super) fn show_match(&mut self, m: &Match, bonus: u32) {
        let center = |p: &Pos| pos_center(*p);
        for earned in &m.specials {
            match earned.kind {
                SpecialKind::Flame => self.ignite(earned.at),
                SpecialKind::Lightning => self.charge(earned.at, m.color),
                SpecialKind::Hypercube => self.unfold(earned.at),
                SpecialKind::Supernova => self.supercharge(earned.at, m.color),
            }
        }
        let middle = m.cells.iter().map(center).sum::<Vec2>() / m.cells.len() as f32;
        self.show_points(m.points + bonus, m.cause.depth, middle, GEM_COLORS[m.color]);
    }

    pub(super) fn show_explosion(&mut self, explosion: &Explosion) {
        for gem in &explosion.gems {
            let from = cell_center(gem.y, gem.col as f32);
            self.scatter_shards(gem.color, from);
        }
        let center = cell_center(explosion.y, explosion.col as f32);
        match explosion.kind {
            SpecialKind::Flame => self.explode(center),
            SpecialKind::Lightning => {
                let reach = strike_reach(explosion.y, explosion.col);
                self.strike(center, |art| &art.strikes[explosion.color][reach], reach);
            }
            SpecialKind::Hypercube => self.refract(center, explosion),
            SpecialKind::Supernova => {
                let reach = strike_reach(explosion.y, explosion.col);
                self.strike(center, |art| &art.novas[explosion.color][reach], reach);
                // In front of the lightning, but behind the shards.
                let place = at(center, z::SHARDS - 0.5);
                self.play(|art| &art.sun, place, sun::LIFE);
                self.warp(center, NOVA_WARP_LIFE, NOVA_SIZE);
            }
        }
        if explosion.points > 0 {
            // Lower, to keep clear of the points for the match.
            let below = center + Vec2::Y * CELL * 0.8;
            self.show_points(explosion.points, explosion.cause.depth, below, Color::WHITE);
        }
    }

    /// Show the compliment of this tier instead of the `earlier` ones.
    pub(super) fn show_compliment(
        &mut self,
        tier: usize,
        earlier: &Query<Entity, With<Compliment>>,
    ) {
        self.end_compliments(earlier);
        self.commands
            .spawn((announcement(COMPLIMENTS[tier], 1.8), Compliment));
    }

    /// The text at the end of a level takes the place of a compliment for the last move.
    pub(super) fn show_level_end(&mut self, compliments: &Query<Entity, With<Compliment>>) {
        self.end_compliments(compliments);
        self.announce("Level complete!", 2.0);
    }

    fn end_compliments(&mut self, compliments: &Query<Entity, With<Compliment>>) {
        for compliment in compliments {
            self.commands.entity(compliment).despawn();
        }
    }

    /// The gems of the main menu come together around a star.
    pub(super) fn gather(&mut self, center: Vec2) {
        let place = at(center, z::SHARDS).with_scale(Vec2::splat(STAR_SIZE).extend(1.0));
        self.play(|art| &art.flare, place, FLARE_LIFE);
    }

    /// The star bursts.
    pub(super) fn burst(&mut self, center: Vec2) {
        let place = at(center, z::SHARDS - 1.0).with_scale(Vec2::splat(STAR_SIZE).extend(1.0));
        self.play(|art| &art.ignite, place, BURST_LIFE);
        self.warp(center, BURST_WARP_LIFE, BURST_WARP_SIZE);
        for color in 0..COLORS {
            self.scatter_shards(color, center);
        }
    }

    /// The whole board is gold, the last of it from here.
    pub(super) fn show_gilding(&mut self, from: Pos) {
        self.warp(pos_center(from), GILD_WARP_LIFE, GILD_WARP_SIZE);
    }

    /// The multiplier has gone up. `reward` is the time that came with it, in ticks.
    pub(super) fn show_multiplier(&mut self, multiplier: u32, reward: u32) {
        let mut text = format!("Multiplier x{multiplier}");
        let mut life = 1.6;
        let left = seconds(reward).round() as u32;
        if left > 0 {
            life = 2.4;
            text += &format!("\n+{}:{:02}", left / 60, left % 60);
        }
        self.announce_above(&text, life);
    }

    /// A hand of poker is full.
    pub(super) fn show_hand(&mut self, rank: Rank, points: u32, has_skull: bool) {
        let text = if has_skull {
            format!("{}\nSkull!", rank.name())
        } else {
            format!("{}\n+{points}", rank.name())
        };
        self.announce_above(&text, 1.6);
    }

    /// Show golden text above the middle of the board, where there may be a compliment.
    pub(super) fn announce_above(&mut self, text: &str, life: f32) {
        self.commands.spawn((
            popup(text, 80.0, GOLDEN, 4.0),
            at(BOARD + BOARD_SIZE * Vec2::new(0.5, 0.25), z::POPUPS + 1.0),
            Fading::new(life).popping(),
        ));
    }

    /// Show text over the middle of the board. `life` is in seconds.
    pub(super) fn announce(&mut self, text: &str, life: f32) {
        self.commands.spawn(announcement(text, life));
    }

    /// Break the gem centred on `from`. The pieces start out in their places in the gem.
    fn scatter_shards(&mut self, color: usize, from: Vec2) {
        for (piece, shard) in self.art.shards[color % COLORS].iter().enumerate() {
            // A hypercube breaks into pieces of every colour.
            let shard = if color == EVERY_COLOR {
                let pieces = &self.art.shards[piece % COLORS];
                &pieces[piece % pieces.len()]
            } else {
                shard
            };
            let n = self.counter.next();
            let outwards = shard.offset.xy().to_angle();
            let angle = outwards + (spread(n) - 0.5) * 1.5;
            let speed = 120.0 + 260.0 * spread(n * 7 + 3);
            // Design space has y down.
            let place = shard.offset.xy() * Vec2::new(1.0, -1.0) * CELL / 2.0;
            let axis = Vec3::new(
                spread(n * 3) - 0.5,
                spread(n * 5 + 1) - 0.5,
                spread(n * 11) - 0.5,
            );
            self.commands.spawn((
                Mesh2d(shard.mesh.clone()),
                MeshMaterial2d(shard.material.clone()),
                gem::pack(0.0, 1.0, 0.0),
                at(from + place, z::SHARDS + shard.depth)
                    .with_scale(Vec3::splat(CELL / 2.0 * SHARD_SCALE)),
                Fading::new(0.7)
                    .moving(Vec2::from_angle(angle) * speed + Vec2::Y * 120.0)
                    .falling(900.0),
                Tumbling {
                    axis: Dir3::new(axis).unwrap_or(Dir3::X),
                    speed: 5.0 + 7.0 * spread(n * 13),
                    phase: spread(n * 17),
                },
            ));
        }
    }

    /// Shows nothing in poker, where matches have none.
    fn show_points(&mut self, points: u32, depth: u32, middle: Vec2, color: Color) {
        if points == 0 {
            return;
        }
        let size = 52.0 + 6.0 * depth.min(6) as f32;
        self.commands.spawn((
            popup(points.to_string(), size, color, 3.0),
            at(middle, z::POPUPS),
            Fading::new(1.1).moving(Vec2::Y * 55.0).popping(),
        ));
    }

    /// A flame gem is made.
    fn ignite(&mut self, p: Pos) {
        // In front of the gem, which it lights up.
        let place = at(pos_center(p), z::SHARDS + 1.0);
        let effect = self.play(|art| &art.ignite, place, IGNITE_LIFE);
        self.follow_gem(effect, p);
    }

    /// Have an effect go with the gem at `p`, which falls if the match has left holes below it.
    fn follow_gem(&mut self, effect: Entity, p: Pos) {
        let mut gems = self.game.visible_sim().gems();
        if let Some((_, gem)) = gems.find(|(at, _)| *at == p) {
            self.commands.entity(effect).insert(Following(gem.id));
        }
    }

    /// A flame gem goes off.
    fn explode(&mut self, center: Vec2) {
        // Behind the shards, which fly out of it.
        let place = at(center, z::SHARDS - 1.0);
        self.play(|art| &art.blast, place, BLAST_LIFE);
        self.warp(center, BLAST_WARP_LIFE, BLAST_SIZE);
    }

    /// A lightning gem is made.
    fn charge(&mut self, p: Pos, color: usize) {
        let place = at(pos_center(p), z::SHARDS + 1.0);
        let effect = self.play(|art| &art.charges[color], place, CHARGE_LIFE);
        self.follow_gem(effect, p);
    }

    /// A hypercube is made.
    fn unfold(&mut self, p: Pos) {
        let center = pos_center(p);
        self.warp(center, FOLD_LIFE, FOLD_SIZE);
        let place = at(center, z::SHARDS + 1.0);
        let effect = self.play(|art| &art.unfold, place, UNFOLD_LIFE);
        self.follow_gem(effect, p);
    }

    /// A supernova gem is made. It has the power of a flame gem and of a lightning gem.
    fn supercharge(&mut self, p: Pos, color: usize) {
        self.warp(pos_center(p), NOVA_WARP_LIFE, NEW_NOVA_SIZE);
        self.ignite(p);
        self.charge(p, color);
    }

    /// A lightning gem or a supernova gem goes off, along its row and its column. `reach` is how many cells
    /// it goes.
    fn strike(
        &mut self,
        center: Vec2,
        drawn: impl Fn(&EffectArt) -> &Drawn<StrikeMaterial>,
        reach: usize,
    ) {
        for angle in [0.0, FRAC_PI_2] {
            let place = at(center, z::SHARDS - 1.0).with_rotation(Quat::from_rotation_z(angle));
            self.play(&drawn, place, strike_end(reach));
        }
    }

    /// A hypercube goes off. An [`Event::Leapt`] follows for each gem that its lightning strikes.
    fn refract(&mut self, center: Vec2, explosion: &Explosion) {
        // In front of the hypercube and its lightning.
        let place = at(center, z::SHARDS + 1.0);
        self.play(|art| &art.flare, place, FLARE_LIFE);
        if let Some(to) = explosion.swapped {
            // Only for show: the gem is struck when it is its turn.
            let leap = Leap {
                from: (explosion.y, explosion.col),
                to,
                is_all: explosion.color == EVERY_COLOR,
            };
            self.leap(&leap, true);
        }
    }

    /// Lightning from a hypercube strikes a gem, which charges until it breaks. If it `is_idle`, the
    /// gem does not mind.
    pub(super) fn leap(&mut self, leap: &Leap, is_idle: bool) {
        let from = at(
            cell_center(leap.from.0, leap.from.1 as f32),
            z::SHARDS - 1.0,
        );
        let to = at(cell_center(leap.to.y, leap.to.col as f32), 0.0);
        let way = (to.translation - from.translation).xy();
        let (mesh, material) = &self.art.chains[usize::from(leap.is_all)][leap.to.color];
        let seed = chain::seed(self.counter.next(), is_idle);
        // Not `play`, as its length is its scale.
        self.commands.spawn((
            Mesh2d(mesh.clone()),
            MeshMaterial2d(material.clone()),
            burst::pack(0.0, seed),
            chain::place(from, way),
            Fading::new(seconds(leap.charge()) + CHAIN_FLASH),
            Bursting { seed },
        ));
    }

    /// Lightning or a hypercube destroys a gem, which breaks. `strike.wesl` or `chain.wesl` draws
    /// the flash. `struck` is how many are destroyed at the same moment.
    pub(super) fn zap(&mut self, gem: &Blasted, struck: usize) {
        let center = cell_center(gem.y, gem.col as f32);
        self.scatter_shards(gem.color, center);
        let share = ZAP_CROWD as f32 / struck.max(ZAP_CROWD) as f32;
        self.warp(center, ZAP_LIFE, ZAP_SIZE * share);
    }

    /// Bends the picture without drawing anything. `life` is in seconds.
    fn warp(&mut self, center: Vec2, life: f32, size: f32) {
        self.commands
            .spawn((at(center, z::SHARDS), Fading::new(life), Exploding { size }));
    }

    /// An effect that a shader plays once. `life` is in seconds. Returns its entity.
    fn play<M: Material2d>(
        &mut self,
        drawn: impl Fn(&EffectArt) -> &Drawn<M>,
        place: Transform,
        life: f32,
    ) -> Entity {
        let (mesh, material) = drawn(&self.art);
        let seed = self.counter.next() as u16;
        self.commands
            .spawn((
                Mesh2d(mesh.clone()),
                MeshMaterial2d(material.clone()),
                burst::pack(0.0, seed),
                place.with_scale(place.scale * burst::SCALE),
                Fading::new(life),
                Bursting { seed },
            ))
            .id()
    }
}

/// Text with a hard shadow, which is `shadow` to the right and below.
/// Text over the middle of the board.
fn announcement(text: &str, life: f32) -> impl Bundle + use<> {
    (
        popup(text.to_owned(), 80.0, Color::WHITE, 4.0),
        at(BOARD + BOARD_SIZE / 2.0, z::POPUPS + 1.0),
        Fading::new(life).popping(),
    )
}

fn popup(text: impl Into<String>, size: f32, color: Color, shadow: f32) -> impl Bundle {
    (
        Text2d::new(text),
        TextFont {
            font_size: FontSize::Px(size),
            ..default()
        },
        TextLayout::justify(Justify::Center),
        TextColor(color),
        Text2dShadow {
            offset: Vec2::new(shadow, -shadow),
            color: Color::BLACK,
        },
    )
}
