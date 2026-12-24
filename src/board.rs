//! Draws the gems. `marker.rs` draws the markers on them.

use crate::{
    Frame,
    game::Game,
    gem::{
        self, GemMaterial, Lights,
        aura::{self, Aura, Edge},
        flame::FlameMaterial,
        hypercube::{self, HypercubeMaterial},
        lightning::LightningMaterial,
    },
    layout::{BOARD, CELL, at, cell_center, pos_center, visible_if, z},
    sim::{COLORS, Gem, GemState, Pos, SpecialKind, positions},
};
use bevy::{
    ecs::{query::QueryData, system::SystemParam},
    mesh::MeshTag,
    platform::collections::HashMap,
    prelude::*,
};
use std::f32::consts::{PI, TAU};

/// How fast the selected gem turns, in radians per second.
const SPIN: f32 = TAU / 2.0;
/// How many times faster a hypercube turns while it is selected, and while it goes off.
const EAGER: f32 = 2.2;
const FRENZY: f32 = 9.0;

/// How much nearer the gems of each colour are than those of the one before. Bevy sorts by depth, and
/// draws those that follow each other and look the same in one go, so this saves draw calls. All of
/// them together stay well below the depth of an aura.
const COLOR_DEPTH: f32 = 0.001;

/// What the gems are drawn with, and the entities that draw them.
#[derive(Resource)]
struct GemArt {
    /// By colour.
    looks: [(Handle<Mesh>, Handle<GemMaterial>); COLORS],
    /// By colour. See [`gem::corners`].
    corners: [Vec<Vec3>; COLORS],
    aura_quad: Handle<Mesh>,
    /// The special gems, as last given to the gems' materials.
    lights: Lights,
    /// The world height of the top of the board.
    top: f32,
    /// The [`GemView`] of each gem, by [`Gem::id`].
    entities: HashMap<u32, Entity>,
}

/// A gem on screen.
#[derive(Component, Default)]
struct GemView {
    /// How far it has turned, from 0 to a full turn. 0 faces the player.
    angle: f32,
    glow: f32,
    /// The fire, if it is a flame gem.
    fire: Option<AuraView<FlameMaterial>>,
    /// The sparks, if it is a lightning gem.
    sparks: Option<AuraView<LightningMaterial>>,
    /// The hypercube that is drawn in its place, if it is one.
    cube: Option<CubeView>,
    /// How brightly a special gem shines on others. Rises to 1 once it is made. A hypercube
    /// takes the place of the gem as this rises.
    shine: f32,
}

/// A hypercube on screen.
struct CubeView {
    entity: Entity,
    material: Handle<HypercubeMaterial>,
    /// See [`hypercube::Pose`].
    turn: f32,
    charge: f32,
}

/// What surrounds a special gem on screen.
struct AuraView<M: Aura> {
    entity: Entity,
    material: Handle<M>,
    /// The colour and angle of the gem that it is shaped for.
    shape: (usize, f32),
}

impl GemView {
    /// Turn, glow and shine a little further. `gem` is what it shows.
    fn advance(&mut self, gem: &Gem, selected: bool, dt: f32) {
        self.animate(selected, gem::NEUTRAL_TURNS[look(gem)], dt);
        self.shine = if gem.special.is_some() {
            (self.shine + dt * 3.0).min(1.0)
        } else {
            0.0
        };
        if let Some(cube) = &mut self.cube {
            // It is made in a flash, which wears off. When it goes off, it lights up for good.
            let (target, rate) = if gem.is_spent() {
                (1.0, 5.0)
            } else {
                (0.0, 3.0)
            };
            cube.charge += (target - cube.charge) * (1.0 - (-dt * rate).exp());
            let speed = 1.0 + (EAGER - 1.0) * self.glow + (FRENZY - 1.0) * cube.charge;
            cube.turn += dt * speed;
        }
    }

    /// How much of the gem itself is seen. A hypercube covers it.
    fn gem_alpha(&self) -> f32 {
        if self.cube.is_some() {
            1.0 - self.shine
        } else {
            1.0
        }
    }

    /// `neutral` is the turn after which this gem looks the same again.
    fn animate(&mut self, selected: bool, neutral: f32, dt: f32) {
        let target = if selected { 1.0 } else { 0.0 };
        self.glow += (target - self.glow) * (1.0 - (-dt * 10.0).exp());
        if selected {
            self.angle = (self.angle + SPIN * dt) % TAU;
        } else if self.angle != 0.0 {
            // Carry on to the next angle at which it looks as it did at the start, slowing
            // down at the end.
            let left = neutral - self.angle % neutral;
            let step = (left * 9.0).clamp(0.5, SPIN * 2.0) * dt;
            self.angle = if step >= left { 0.0 } else { self.angle + step };
        }
    }
}

/// Which look and cut a gem has. A hypercube may have no colour, but is not drawn as a gem.
fn look(gem: &Gem) -> usize {
    gem.color.min(COLORS - 1)
}

/// Where and how a gem is drawn at this moment.
struct Pose {
    /// Fractions are positions between cells.
    row: f32,
    col: f32,
    depth: f32,
    scale: f32,
    alpha: f32,
}

impl Pose {
    fn of(p: Pos, gem: &Gem) -> Self {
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
            GemState::Swapping { with, .. } => {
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
            GemState::Clearing { burns: true, .. } => {
                // Whole until the fire is over it.
                pose.scale = 1.0 + 0.1 * progress;
                pose.alpha = 1.0 - progress.powi(4);
            }
            GemState::Clearing { .. } => {
                // Swell briefly, then vanish.
                pose.scale = if progress < 0.25 {
                    1.0 + progress * 0.6
                } else {
                    1.15 * (1.0 - (progress - 0.25) / 0.75)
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

    fn transform(&self) -> Transform {
        let center = cell_center(self.row, self.col);
        let size = self.scale * CELL / 2.0;
        at(center, self.depth).with_scale(Vec3::new(size, size, 1.0))
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, (load, spawn_tiles))
        .add_systems(Update, (show_tiles, draw_gems).in_set(Frame::Draw));
}

fn load(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<GemMaterial>>,
) {
    let top = at(BOARD, 0.0).translation.y;
    commands.insert_resource(GemArt {
        looks: gem::build(&mut meshes, &mut materials, top),
        corners: gem::corners(),
        aura_quad: meshes.add(aura::quad()),
        lights: Lights::default(),
        top,
        entities: HashMap::default(),
    });
}

/// The ground of a cell.
#[derive(Component)]
struct Tile;

fn spawn_tiles(mut commands: Commands) {
    for p in positions() {
        // The panel behind the board is dark already, so only every other cell differs.
        if (p.row + p.col) % 2 == 1 {
            continue;
        }
        let center = pos_center(p);
        commands.spawn((
            Tile,
            Sprite::from_color(Color::srgba(1.0, 1.0, 1.0, 0.008), Vec2::splat(CELL)),
            at(center, z::TILES),
        ));
    }
}

/// There is no board in the main menu.
fn show_tiles(game: Res<Game>, mut tiles: Query<&mut Visibility, With<Tile>>) {
    for mut visibility in &mut tiles {
        visibility.set_if_neq(visible_if(!game.is_at_title()));
    }
}

/// The components that make up a gem on screen.
#[derive(QueryData)]
#[query_data(mutable)]
struct GemParts {
    view: &'static mut GemView,
    transform: &'static mut Transform,
    tag: &'static mut MeshTag,
    mesh: &'static mut Mesh2d,
    material: &'static mut MeshMaterial2d<GemMaterial>,
}

/// Where the gem with this id is drawn, if it is still there. For effects that go with it.
pub fn middle_of(game: &Game, id: u32) -> Option<Vec2> {
    let (p, gem) = game.visible_sim().gems().find(|(_, gem)| gem.id == id)?;
    Some(Pose::of(p, gem).transform().translation.xy())
}

/// Give every gem on the board an entity that looks like it, and despawn the others.
fn draw_gems(
    mut commands: Commands,
    game: Res<Game>,
    time: Res<Time>,
    mut art: ResMut<GemArt>,
    mut views: Query<GemParts>,
    mut fires: Auras<FlameMaterial>,
    mut sparks: Auras<LightningMaterial>,
    mut cubes: Cubes,
    mut gem_materials: ResMut<Assets<GemMaterial>>,
) {
    let mut unused = std::mem::take(&mut art.entities);
    let mut lights = Lights::default();
    let gems = game.visible_sim().gems();
    for (p, gem) in gems.filter(|_| !game.is_at_title()) {
        let mut pose = Pose::of(p, gem);
        if let Some(hint) = &game.hint
            && (hint.swap.from == p || hint.swap.to == p)
        {
            pose.scale += 0.07 * (time.elapsed_secs() * 9.0).sin();
        }
        let entity = match unused.remove(&gem.id) {
            Some(entity) => entity,
            None => spawn_gem(&mut commands, &art, gem, &pose),
        };
        art.entities.insert(gem.id, entity);
        // One that has just been spawned is not there yet, and needs no update.
        let Ok(mut parts) = views.get_mut(entity) else {
            continue;
        };

        let is_selected = game.selected == Some(p);
        parts.view.advance(gem, is_selected, time.delta_secs());
        // Not only when it is created: a replay shows the same gems earlier on.
        let view = &mut *parts.view;
        let turned = Turned {
            entity,
            gem,
            angle: view.angle,
        };
        fires.surround(&mut commands, &art, &turned, &mut view.fire, gem.is_flame());
        sparks.surround(
            &mut commands,
            &art,
            &turned,
            &mut view.sparks,
            gem.is_lightning(),
        );
        let clock = time.elapsed_secs_wrapped();
        cubes.replace(&mut commands, &art, &turned, view, pose.alpha, clock);
        if parts.transform.translation.z != pose.depth {
            // Bevy only looks at the depth of a 2D mesh when it is queued,
            // which a change of material causes and a move does not.
            parts.material.set_changed();
            fires.requeue(&parts.view.fire);
            sparks.requeue(&parts.view.sparks);
            cubes.requeue(&parts.view.cube);
        }
        parts.show(&art, gem, &pose);
        add_light(&mut lights, gem, &pose, parts.view.shine);
    }
    for entity in unused.into_values() {
        commands.entity(entity).despawn();
    }
    // The shader does the flickering, so this is only needed when a special gem moves or fades.
    if art.lights != lights {
        for (_, material) in &art.looks {
            if let Some(mut material) = gem_materials.get_mut(material) {
                material.set_lights(&lights);
            }
        }
        art.lights = lights;
    }
}

fn spawn_gem(commands: &mut Commands, art: &GemArt, gem: &Gem, pose: &Pose) -> Entity {
    let (mesh, material) = &art.looks[look(gem)];
    commands
        .spawn((
            GemView::default(),
            Mesh2d(mesh.clone()),
            MeshMaterial2d(material.clone()),
            gem::pack(0.0, pose.alpha, 0.0),
            pose.transform(),
        ))
        .id()
}

impl GemPartsItem<'_, '_> {
    /// Make it look like `gem`, touching only what has changed.
    fn show(&mut self, art: &GemArt, gem: &Gem, pose: &Pose) {
        let alpha = pose.alpha * self.view.gem_alpha();
        self.tag
            .set_if_neq(gem::pack(self.view.angle, alpha, self.view.glow));
        self.transform.set_if_neq(pose.transform());
        // The colour changes when the board is shuffled.
        let (mesh, material) = &art.looks[look(gem)];
        if self.mesh.0 != *mesh {
            self.mesh.0 = mesh.clone();
            self.material.0 = material.clone();
        }
    }
}

/// Have a special gem shine on the others.
fn add_light(lights: &mut Lights, gem: &Gem, pose: &Pose, shine: f32) {
    let kind = match gem.special {
        Some(SpecialKind::Flame) => &mut lights.fires,
        Some(SpecialKind::Lightning) => &mut lights.storms,
        Some(SpecialKind::Hypercube) | None => return,
    };
    let middle = pose.transform().translation.xy();
    kind.push(gem::light(gem.id, middle, shine * pose.alpha));
}

/// A gem as it is turned, and the entity that draws it.
struct Turned<'a> {
    entity: Entity,
    gem: &'a Gem,
    angle: f32,
}

/// What draws the auras of one kind.
#[derive(SystemParam)]
struct Auras<'w, 's, M: Aura> {
    materials: ResMut<'w, Assets<M>>,
    placed: Query<'w, 's, &'static mut MeshMaterial2d<M>>,
}

impl<M: Aura> Auras<'_, '_, M> {
    /// Give the gem an aura if it is to have one, fitted to its edge, or else take it away.
    fn surround(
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
    fn requeue(&mut self, aura: &Option<AuraView<M>>) {
        if let Some(aura) = aura
            && let Ok(mut material) = self.placed.get_mut(aura.entity)
        {
            material.set_changed();
        }
    }
}

/// What draws the hypercubes.
#[derive(SystemParam)]
struct Cubes<'w, 's> {
    materials: ResMut<'w, Assets<HypercubeMaterial>>,
    placed: Query<'w, 's, &'static mut MeshMaterial2d<HypercubeMaterial>>,
}

impl Cubes<'_, '_> {
    /// Draw a hypercube in place of the gem if it is one, as it is turned at this moment. `clock` is
    /// the time of the shaders.
    fn replace(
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
    fn requeue(&mut self, cube: &Option<CubeView>) {
        if let Some(cube) = cube
            && let Ok(mut material) = self.placed.get_mut(cube.entity)
        {
            material.set_changed();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_gem_turns_while_selected_then_carries_on_to_the_next_neutral_angle() {
        let dt = 1.0 / 60.0;
        for neutral in gem::NEUTRAL_TURNS {
            for held in [0.1, 0.9, 1.1, 1.9, 5.0] {
                let mut view = GemView::default();
                for _ in 0..(held / dt) as u32 {
                    view.animate(true, neutral, dt);
                }
                let to_go = neutral - view.angle % neutral;
                let mut turned = 0.0;
                for _ in 0..90 {
                    let before = view.angle;
                    view.animate(false, neutral, dt);
                    if view.angle == 0.0 {
                        break;
                    }
                    assert!(view.angle > before, "turned back");
                    turned += view.angle - before;
                }
                assert_eq!(view.angle, 0.0, "held for {held} s");
                assert!(turned <= to_go + 1e-3, "went past a neutral angle");
            }
        }
    }
}
