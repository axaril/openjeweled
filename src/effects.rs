//! Short-lived decoration: shards, score popups, compliments and explosions. This spawns
//! them in answer to [`SimEvent`]s; `motion` moves them and takes them away. `blast` draws
//! an explosion, and `warp` bends the picture around it. `ignite` draws the making of a flame
//! gem, `charge` that of a lightning gem, and `strike` a lightning gem going off. `chain`
//! and `flare` draw a hypercube going off.
//! `dim` darkens the rest meanwhile.
//! `tape` makes a replay look like an old video tape.

mod blast;
mod burst;
mod chain;
mod charge;
mod dim;
mod flare;
mod ignite;
mod motion;
mod strike;
mod tape;
mod warp;

use crate::{
    Frame, board,
    game::{Action, Game, SimEvent},
    gem::{self, GEM_COLORS, GemMaterial, Shard},
    layout::{BOARD, BOARD_SIZE, CELL, at, cell_center, pos_center, z},
    replay::AWESOME_POINTS,
    sim::{
        Blasted, COLORS, CUBE_CHARGE, EVERY_COLOR, Event, Explosion, GEM_CHARGE, Leap, Match, Pos,
        SIZE, SpecialKind, seconds, strike_end, strike_reach,
    },
};
use bevy::{ecs::system::SystemParam, prelude::*, sprite::Text2dShadow, sprite_render::Material2d};
use blast::BlastMaterial;
use chain::ChainMaterial;
use charge::ChargeMaterial;
use flare::FlareMaterial;
use ignite::IgniteMaterial;
use motion::{Bursting, Fading, Tumbling};
use std::f32::consts::FRAC_PI_2;
use strike::StrikeMaterial;
use warp::Exploding;

/// Points a move needs for each compliment, best first. `sound.rs` has a choir for each.
pub const COMPLIMENTS: [(u32, &str); 5] = [
    (1200, "Unbelievable!"),
    (900, "Extraordinary!"),
    (650, "Spectacular!"),
    (450, "Awesome!"),
    (AWESOME_POINTS, "Excellent!"),
];

/// The colour of what has to do with speed.
pub const FIERY: Color = Color::srgb(1.0, 0.62, 0.16);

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

/// The same where a hypercube is made.
const FOLD_LIFE: f32 = 0.7;
const FOLD_SIZE: f32 = 0.8;

/// How long the ring and the flares around a hypercube that goes off last, in seconds: until it
/// breaks.
const FLARE_LIFE: f32 = seconds(CUBE_CHARGE);

/// How long the flash at a gem that a hypercube destroys lasts, in seconds, from when it breaks.
const CHAIN_FLASH: f32 = 0.25;

/// How bright the lightning of a hypercube is, to one colour and to the whole board, which has a lot
/// more of it.
const CHAINS: f32 = 1.0;
const ALL_CHAINS: f32 = 0.75;

/// What an effect that a shader draws is made of.
type Drawn<M> = (Handle<Mesh>, Handle<M>);

#[derive(Resource)]
struct EffectArt {
    /// By colour.
    shards: [Vec<Shard>; COLORS],
    blast: Drawn<BlastMaterial>,
    ignite: Drawn<IgniteMaterial>,
    /// By colour.
    charges: [Drawn<ChargeMaterial>; COLORS],
    flare: Drawn<FlareMaterial>,
    /// By colour, then by how many cells the lightning goes, see [`strike_reach`].
    strikes: [[Drawn<StrikeMaterial>; SIZE]; COLORS],
    /// By the colour of the gems, and then the same, dimmer, for when they are all destroyed.
    chains: [[Drawn<ChainMaterial>; COLORS + 1]; 2],
}

pub fn plugin(app: &mut App) {
    app.add_plugins((
        burst::plugin,
        blast::plugin,
        ignite::plugin,
        charge::plugin,
        flare::plugin,
        strike::plugin,
        chain::plugin,
        warp::plugin,
        tape::plugin,
    ))
    .add_systems(Startup, (load, dim::setup))
    .add_systems(
        Update,
        (
            (
                spawn,
                clear,
                follow,
                motion::systems().run_if(|game: Res<Game>| !game.is_stopped()),
                warp::bend,
            )
                .chain(),
            tape::play,
            dim::dim,
        )
            .in_set(Frame::Draw),
    );
}

fn load(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<GemMaterial>>,
    mut blasts: ResMut<Assets<BlastMaterial>>,
    mut ignitions: ResMut<Assets<IgniteMaterial>>,
    mut charges: ResMut<Assets<ChargeMaterial>>,
    mut flares: ResMut<Assets<FlareMaterial>>,
    mut strikes: ResMut<Assets<StrikeMaterial>>,
    mut chains: ResMut<Assets<ChainMaterial>>,
) {
    let strip = meshes.add(strike::quad());
    let leap = meshes.add(chain::quad());
    let charge = meshes.add(charge::quad());
    commands.insert_resource(EffectArt {
        shards: gem::build_shards(&mut meshes, &mut materials),
        blast: (meshes.add(blast::quad()), blasts.add(BlastMaterial {})),
        ignite: (meshes.add(ignite::quad()), ignitions.add(IgniteMaterial {})),
        charges: GEM_COLORS.map(|color| (charge.clone(), charges.add(ChargeMaterial::new(color)))),
        flare: (meshes.add(flare::quad()), flares.add(FlareMaterial {})),
        strikes: GEM_COLORS.map(|color| {
            std::array::from_fn(|reach| {
                let material = StrikeMaterial::new(color, reach);
                (strip.clone(), strikes.add(material))
            })
        }),
        chains: [CHAINS, ALL_CHAINS].map(|brightness| {
            std::array::from_fn(|color| {
                // Another hypercube is white, and takes longer.
                let tint = GEM_COLORS.get(color).copied().unwrap_or(Color::WHITE);
                let ticks = if color < COLORS {
                    GEM_CHARGE
                } else {
                    CUBE_CHARGE
                };
                let material = ChainMaterial::new(tint, brightness, seconds(ticks), CHAIN_FLASH);
                (leap.clone(), chains.add(material))
            })
        }),
    });
}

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
struct Stage<'w, 's> {
    commands: Commands<'w, 's>,
    art: Res<'w, EffectArt>,
    game: Res<'w, Game>,
    counter: Local<'s, Counter>,
}

fn spawn(mut stage: Stage, mut events: MessageReader<SimEvent>) {
    for SimEvent(event) in events.read() {
        match event {
            Event::Matched(m) => stage.show_match(m),
            Event::Exploded(e) => stage.show_explosion(e),
            Event::Leapt(leap) => stage.leap(leap, false),
            Event::Struck(gem) => stage.zap(gem),
            Event::MoveFinished { points, .. } => stage.show_compliment(*points),
            Event::Shuffled => stage.announce("No more moves\nNew gems!", 2.5),
            Event::SpeedBonus { at, points, .. } => stage.show_bonus(*at, *points),
            Event::BlazingSpeed => stage.announce("Blazing Speed!", 1.8),
            Event::TimeUp => stage.announce("Time's up!", 1.8),
            Event::Landed | Event::SwapRejected | Event::GameOver => {}
        }
    }
}

impl Stage<'_, '_> {
    /// Matched gems only shrink away, in `draw_gems`. Shards are for explosions.
    fn show_match(&mut self, m: &Match) {
        let center = |p: &Pos| pos_center(*p);
        for earned in &m.specials {
            match earned.kind {
                SpecialKind::Flame => self.ignite(earned.at),
                SpecialKind::Lightning => self.charge(earned.at, m.color),
                SpecialKind::Hypercube => {
                    self.warp(center(&earned.at), FOLD_LIFE, FOLD_SIZE);
                }
            }
        }
        let middle = m.cells.iter().map(center).sum::<Vec2>() / m.cells.len() as f32;
        self.show_points(m.points, m.cause.depth, middle, GEM_COLORS[m.color]);
    }

    fn show_explosion(&mut self, explosion: &Explosion) {
        for gem in &explosion.gems {
            let from = cell_center(gem.y, gem.col as f32);
            self.scatter_shards(gem.color, from);
        }
        let center = cell_center(explosion.y, explosion.col as f32);
        match explosion.kind {
            SpecialKind::Flame => self.explode(center),
            SpecialKind::Lightning => {
                let reach = strike_reach(explosion.y, explosion.col);
                self.strike(center, explosion.color, reach);
            }
            SpecialKind::Hypercube => self.refract(center, explosion),
        }
        if explosion.points > 0 {
            // Lower, to keep clear of the points for the match.
            let below = center + Vec2::Y * CELL * 0.8;
            self.show_points(explosion.points, explosion.cause.depth, below, Color::WHITE);
        }
    }

    fn show_compliment(&mut self, points: u32) {
        let earned = COMPLIMENTS.iter().find(|(least, _)| points >= *least);
        if let Some((_, compliment)) = earned {
            self.announce(compliment, 1.8);
        }
    }

    /// Show text over the middle of the board. `life` is in seconds.
    fn announce(&mut self, text: &str, life: f32) {
        self.commands.spawn((
            Text2d::new(text),
            TextFont {
                font_size: FontSize::Px(80.0),
                ..default()
            },
            TextLayout::justify(Justify::Center),
            Text2dShadow {
                offset: Vec2::new(4.0, -4.0),
                color: Color::BLACK,
            },
            at(BOARD + BOARD_SIZE / 2.0, z::POPUPS + 1.0),
            Fading::new(life).popping(),
        ));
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

    fn show_points(&mut self, points: u32, depth: u32, middle: Vec2, color: Color) {
        self.commands.spawn((
            Text2d::new(points.to_string()),
            TextFont {
                font_size: FontSize::Px(52.0 + 6.0 * depth.min(6) as f32),
                ..default()
            },
            TextColor(color),
            Text2dShadow {
                offset: Vec2::new(3.0, -3.0),
                color: Color::BLACK,
            },
            at(middle, z::POPUPS),
            Fading::new(1.1).moving(Vec2::Y * 55.0).popping(),
        ));
    }

    /// The speed bonus of a match, above its points.
    fn show_bonus(&mut self, p: Pos, points: u32) {
        let middle = pos_center(p) - Vec2::Y * CELL * 0.7;
        self.commands.spawn((
            Text2d::new(format!("+{points}")),
            TextFont {
                font_size: FontSize::Px(46.0),
                ..default()
            },
            TextColor(FIERY),
            Text2dShadow {
                offset: Vec2::new(3.0, -3.0),
                color: Color::BLACK,
            },
            at(middle, z::POPUPS + 0.5),
            Fading::new(1.0).moving(Vec2::Y * 70.0).popping(),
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

    /// A lightning gem goes off, along its row and its column. `reach` is how many cells it goes.
    fn strike(&mut self, center: Vec2, color: usize, reach: usize) {
        for angle in [0.0, FRAC_PI_2] {
            let place = at(center, z::SHARDS - 1.0).with_rotation(Quat::from_rotation_z(angle));
            self.play(|art| &art.strikes[color][reach], place, strike_end(reach));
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
    fn leap(&mut self, leap: &Leap, is_idle: bool) {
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
    /// the flash.
    fn zap(&mut self, gem: &Blasted) {
        let center = cell_center(gem.y, gem.col as f32);
        self.scatter_shards(gem.color, center);
        self.warp(center, ZAP_LIFE, ZAP_SIZE);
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
                place.with_scale(burst::SCALE),
                Fading::new(life),
                Bursting { seed },
            ))
            .id()
    }
}

/// Goes where the gem with this id goes. Stays where it is once the gem is gone.
#[derive(Component)]
struct Following(u32);

fn follow(game: Res<Game>, mut effects: Query<(&Following, &mut Transform)>) {
    for (Following(id), mut transform) in &mut effects {
        if let Some(middle) = board::middle_of(&game, *id) {
            transform.translation = middle.extend(transform.translation.z);
        }
    }
}

/// Take the effects away when another board is shown, where they would be out of place.
fn clear(
    mut commands: Commands,
    game: Res<Game>,
    mut actions: MessageReader<Action>,
    mut was_replaying: Local<bool>,
    effects: Query<Entity, With<Fading>>,
) {
    let is_new = actions
        .read()
        .any(|action| matches!(action, Action::Play(_) | Action::NewGame | Action::MainMenu));
    let is_replaying = game.is_replaying();
    if is_new || is_replaying != *was_replaying {
        for effect in &effects {
            commands.entity(effect).despawn();
        }
    }
    *was_replaying = is_replaying;
}
