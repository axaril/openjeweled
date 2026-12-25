//! What is drawn around or in place of the special gems: fire, sparks and hypercubes.

use super::{GemArt, GemView};
use crate::{
    graphics::{
        gem::{
            self,
            aura::{self, Aura, Edge},
            flame::FlameMaterial,
            hypercube::{self, HypercubeMaterial},
            lightning::LightningMaterial,
        },
        rehearsal,
    },
    sim::Gem,
    window::layout::CELL,
};
use bevy::{ecs::system::SystemParam, mesh::MeshTag, prelude::*};

/// Draw one of each before any is needed, see [`Rehearsing`](crate::graphics::Rehearsing).
pub(super) fn rehearse(
    mut commands: Commands,
    art: Res<GemArt>,
    mut flames: ResMut<Assets<FlameMaterial>>,
    mut lightnings: ResMut<Assets<LightningMaterial>>,
    mut cubes: ResMut<Assets<HypercubeMaterial>>,
) {
    let (quad, size) = (&art.aura_quad, CELL / 2.0);
    let edge = Edge::new(&gem::silhouette(&art.corners[0], 0.0), art.top);
    let flame = flames.add(FlameMaterial::around(edge.clone(), 0));
    let lightning = lightnings.add(LightningMaterial::around(edge, 0));
    let pose = hypercube::Pose {
        turn: 0.0,
        alpha: 1.0,
        glow: 0.0,
        charge: 0.0,
        phase: 0.0,
    };
    let cube = cubes.add(HypercubeMaterial::new(&pose, art.top, 0.0));
    // The tag is the number of the gem.
    commands.spawn((rehearsal(quad, &flame, size), MeshTag::new(0)));
    commands.spawn((rehearsal(quad, &lightning, size), MeshTag::new(0)));
    commands.spawn(rehearsal(quad, &cube, size));
}

/// How many times faster a hypercube turns while it is selected, and while it goes off.
const EAGER: f32 = 2.2;
const FRENZY: f32 = 9.0;

/// What surrounds a special gem on screen.
pub(super) struct AuraView<M: Aura> {
    entity: Entity,
    material: Handle<M>,
    /// The colour and angle of the gem that it is shaped for.
    shape: (usize, f32),
}

/// A hypercube on screen.
pub(super) struct CubeView {
    entity: Entity,
    material: Handle<HypercubeMaterial>,
    /// See [`hypercube::Pose`].
    turn: f32,
    charge: f32,
}

impl CubeView {
    /// Turn a little further. `glow` is that of the [`GemView`].
    pub(super) fn advance(&mut self, gem: &Gem, glow: f32, dt: f32) {
        // It is made in a flash, which wears off. When it goes off, it lights up for good.
        let (target, rate) = if gem.is_spent() {
            (1.0, 5.0)
        } else {
            (0.0, 3.0)
        };
        self.charge += (target - self.charge) * (1.0 - (-dt * rate).exp());
        let speed = 1.0 + (EAGER - 1.0) * glow + (FRENZY - 1.0) * self.charge;
        self.turn += dt * speed;
    }
}

/// A gem as it is turned, and the entity that draws it.
pub(super) struct Turned<'a> {
    pub(super) entity: Entity,
    pub(super) gem: &'a Gem,
    pub(super) angle: f32,
}

/// What draws the auras of one kind.
#[derive(SystemParam)]
pub(super) struct Auras<'w, 's, M: Aura> {
    materials: ResMut<'w, Assets<M>>,
    placed: Query<'w, 's, &'static mut MeshMaterial2d<M>>,
}

impl<M: Aura> Auras<'_, '_, M> {
    /// Give the gem an aura if it is to have one, fitted to its edge, or else take it away.
    pub(super) fn surround(
        &mut self,
        commands: &mut Commands,
        art: &GemArt,
        turned: &Turned,
        aura: &mut Option<AuraView<M>>,
        wanted: bool,
    ) {
        if !wanted {
            if let Some(aura) = aura.take() {
                commands.entity(aura.entity).despawn();
            }
            return;
        }
        let shape = (turned.gem.color, turned.angle);
        if aura.as_ref().is_some_and(|aura| aura.shape == shape) {
            return;
        }
        let outline = gem::silhouette(&art.corners[turned.gem.color], turned.angle);
        let look = M::around(Edge::new(&outline, art.top), turned.gem.color);
        if let Some(aura) = aura {
            aura.shape = shape;
            if let Some(mut material) = self.materials.get_mut(&aura.material) {
                *material = look;
            }
        } else {
            let material = self.materials.add(look);
            let bundle = aura::bundle(turned.gem.id, &art.aura_quad, material.clone());
            *aura = Some(AuraView {
                entity: commands.spawn((bundle, ChildOf(turned.entity))).id(),
                material,
                shape,
            });
        }
    }

    /// Have Bevy look at the depth of an aura again.
    pub(super) fn requeue(&mut self, aura: &Option<AuraView<M>>) {
        if let Some(aura) = aura
            && let Ok(mut material) = self.placed.get_mut(aura.entity)
        {
            material.set_changed();
        }
    }
}

/// What draws the hypercubes.
#[derive(SystemParam)]
pub(super) struct Cubes<'w, 's> {
    materials: ResMut<'w, Assets<HypercubeMaterial>>,
    placed: Query<'w, 's, &'static mut MeshMaterial2d<HypercubeMaterial>>,
}

impl Cubes<'_, '_> {
    /// Draw a hypercube in place of the gem if it is one, as it is turned at this moment. `clock` is
    /// the time of the shaders.
    pub(super) fn replace(
        &mut self,
        commands: &mut Commands,
        art: &GemArt,
        turned: &Turned,
        view: &mut GemView,
        alpha: f32,
        clock: f32,
    ) {
        if !turned.gem.is_hypercube() {
            if let Some(cube) = view.cube.take() {
                commands.entity(cube.entity).despawn();
            }
            return;
        }
        let (turn, charge) = view
            .cube
            .as_ref()
            .map_or((0.0, 1.0), |c| (c.turn, c.charge));
        let pose = hypercube::Pose {
            turn,
            alpha: alpha * view.shine,
            glow: view.glow,
            charge,
            phase: gem::phase(turned.gem.id),
        };
        let look = HypercubeMaterial::new(&pose, art.top, clock);
        if let Some(cube) = &view.cube {
            if let Some(mut material) = self.materials.get_mut(&cube.material) {
                *material = look;
            }
        } else {
            let material = self.materials.add(look);
            let bundle = (
                Mesh2d(art.aura_quad.clone()),
                MeshMaterial2d(material.clone()),
                Transform::from_xyz(0.0, 0.0, HypercubeMaterial::DEPTH),
                ChildOf(turned.entity),
            );
            view.cube = Some(CubeView {
                entity: commands.spawn(bundle).id(),
                material,
                turn,
                charge,
            });
        }
    }

    /// Have Bevy look at the depth of a hypercube again.
    pub(super) fn requeue(&mut self, cube: &Option<CubeView>) {
        if let Some(cube) = cube
            && let Ok(mut material) = self.placed.get_mut(cube.entity)
        {
            material.set_changed();
        }
    }
}
