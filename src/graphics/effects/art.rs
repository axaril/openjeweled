//! What the effects are drawn with, all of it made when the game starts.

use super::specials::burst;
use super::specials::{
    blast::{self, BlastMaterial},
    chain::{self, ChainMaterial},
    charge::{self, ChargeMaterial},
    flare::{self, FlareMaterial},
    ignite::{self, IgniteMaterial},
    strike::{self, StrikeMaterial},
    sun::{self, SunMaterial},
    unfold::{self, UnfoldMaterial},
};
use crate::{
    graphics::{
        gem::{self, GEM_COLORS, GemMaterial, Shard},
        rehearsal,
    },
    sim::{COLORS, CUBE_CHARGE, GEM_CHARGE, SIZE, seconds},
};
use bevy::{prelude::*, sprite_render::Material2d};

/// How long the flash at a gem that a hypercube destroys lasts, in seconds, from when it breaks.
pub(super) const CHAIN_FLASH: f32 = 0.25;

/// How bright the lightning of a hypercube is, to one colour and to the whole board, which has a lot
/// more of it.
const CHAINS: f32 = 1.0;
const ALL_CHAINS: f32 = 0.75;

/// What an effect that a shader draws is made of.
pub(super) type Drawn<M> = (Handle<Mesh>, Handle<M>);

/// Draws an effect halfway through, before it is needed.
fn rehearse<M: Material2d>(commands: &mut Commands, (mesh, material): &Drawn<M>) {
    commands.spawn((
        rehearsal(mesh, material, burst::SCALE.x),
        burst::pack(0.5, 0),
    ));
}

#[derive(Resource)]
pub(super) struct EffectArt {
    /// By colour.
    pub(super) shards: [Vec<Shard>; COLORS],
    pub(super) blast: Drawn<BlastMaterial>,
    pub(super) ignite: Drawn<IgniteMaterial>,
    /// By colour.
    pub(super) charges: [Drawn<ChargeMaterial>; COLORS],
    pub(super) unfold: Drawn<UnfoldMaterial>,
    pub(super) flare: Drawn<FlareMaterial>,
    /// By colour, then by how many cells the lightning goes, see [`strike_reach`].
    pub(super) strikes: [[Drawn<StrikeMaterial>; SIZE]; COLORS],
    /// The same for supernova gems.
    pub(super) novas: [[Drawn<StrikeMaterial>; SIZE]; COLORS],
    pub(super) sun: Drawn<SunMaterial>,
    /// By the colour of the gems, and then the same, dimmer, for when they are all destroyed.
    pub(super) chains: [[Drawn<ChainMaterial>; COLORS + 1]; 2],
}

pub(super) fn load(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<GemMaterial>>,
    mut blasts: ResMut<Assets<BlastMaterial>>,
    mut ignitions: ResMut<Assets<IgniteMaterial>>,
    mut charges: ResMut<Assets<ChargeMaterial>>,
    mut unfoldings: ResMut<Assets<UnfoldMaterial>>,
    mut flares: ResMut<Assets<FlareMaterial>>,
    mut strikes: ResMut<Assets<StrikeMaterial>>,
    mut suns: ResMut<Assets<SunMaterial>>,
    mut chains: ResMut<Assets<ChainMaterial>>,
) {
    let mut strikes = |rows| {
        let strip = meshes.add(strike::quad(rows));
        GEM_COLORS.map(|color| {
            std::array::from_fn(|reach| {
                let material = StrikeMaterial::new(color, reach, rows);
                (strip.clone(), strikes.add(material))
            })
        })
    };
    let (strikes, novas) = (strikes(0), strikes(strike::NOVA_ROWS));
    let leap = meshes.add(chain::quad());
    let charge = meshes.add(charge::quad());
    let art = EffectArt {
        shards: gem::build_shards(&mut meshes, &mut materials),
        blast: (meshes.add(blast::quad()), blasts.add(BlastMaterial {})),
        ignite: (meshes.add(ignite::quad()), ignitions.add(IgniteMaterial {})),
        charges: GEM_COLORS.map(|color| (charge.clone(), charges.add(ChargeMaterial::new(color)))),
        unfold: (
            meshes.add(unfold::quad()),
            unfoldings.add(UnfoldMaterial {}),
        ),
        flare: (meshes.add(flare::quad()), flares.add(FlareMaterial {})),
        strikes,
        novas,
        sun: (meshes.add(sun::quad()), suns.add(SunMaterial::new())),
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
    };
    rehearse(&mut commands, &art.blast);
    rehearse(&mut commands, &art.ignite);
    rehearse(&mut commands, &art.charges[0]);
    rehearse(&mut commands, &art.unfold);
    rehearse(&mut commands, &art.flare);
    rehearse(&mut commands, &art.strikes[0][SIZE - 1]);
    rehearse(&mut commands, &art.sun);
    rehearse(&mut commands, &art.chains[0][0]);
    commands.insert_resource(art);
}
