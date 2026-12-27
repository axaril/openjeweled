//! Draws the gems. `pose` says where, and `specials` draws what is special about some of them.
//! `tiles` draws what is below them in alchemy blitz.
//! `marker` draws the markers on them.

mod marker;
mod pose;
mod specials;
mod tiles;

use crate::{
    Frame,
    game::Game,
    graphics::gem::{
        self, GemMaterial, Lights, aura, flame::FlameMaterial, lightning::LightningMaterial,
    },
    sim::{COLORS, Gem, SpecialKind, positions},
    window::layout::{BOARD, BOARD_SIZE, CELL, at, pos_center, visible_if, z},
};
use bevy::{ecs::query::QueryData, mesh::MeshTag, platform::collections::HashMap, prelude::*};
use pose::{Pose, look};
use specials::{AuraView, Auras, CubeView, Cubes, Turned};
use std::f32::consts::TAU;

/// How fast the selected gem turns, in radians per second.
const SPIN: f32 = TAU / 2.0;

/// The ground of the board during blazing speed, over the panel. Dark, so that the gems stand out.
const EMBER: Color = Color::srgba(0.30, 0.105, 0.01, 0.8);
/// How long the ground takes to heat up or cool down, in seconds.
const HEATING: f32 = 0.5;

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
            cube.advance(gem, self.glow, dt);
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

pub fn plugin(app: &mut App) {
    app.add_plugins((tiles::plugin, marker::plugin))
        .add_systems(
            Startup,
            ((load, specials::rehearse).chain(), spawn_tiles, spawn_heat),
        )
        .add_systems(Update, (show_tiles, heat_up, draw_gems).in_set(Frame::Draw));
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

/// The tint of the ground during blazing speed.
#[derive(Component)]
struct Heat;

fn spawn_heat(mut commands: Commands) {
    commands.spawn((
        Heat,
        Sprite::from_color(EMBER.with_alpha(0.0), Vec2::splat(BOARD_SIZE)),
        // Between the panel and the tiles.
        at(BOARD + BOARD_SIZE / 2.0, (z::PANEL + z::TILES) / 2.0),
        Visibility::Hidden,
    ));
}

fn heat_up(
    game: Res<Game>,
    time: Res<Time>,
    heat: Single<(&mut Sprite, &mut Visibility), With<Heat>>,
) {
    let (mut sprite, mut visibility) = heat.into_inner();
    let old = sprite.color.alpha();
    let new = if game.is_at_title() {
        0.0
    } else {
        let step = time.delta_secs() / HEATING * EMBER.alpha();
        let is_hot = game.visible_sim().is_blazing();
        (old + if is_hot { step } else { -step }).clamp(0.0, EMBER.alpha())
    };
    if new != old {
        sprite.color.set_alpha(new);
    }
    visibility.set_if_neq(visible_if(new > 0.0));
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
    let sim = game.visible_sim();
    let (p, gem) = sim.gems().find(|(_, gem)| gem.id == id)?;
    Some(Pose::of(sim, p, gem).transform().translation.xy())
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
    let sim = game.visible_sim();
    for (p, gem) in sim.gems().filter(|_| !game.is_at_title()) {
        let mut pose = Pose::of(sim, p, gem);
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
        Some(SpecialKind::Supernova) => &mut lights.novas,
    };
    let middle = pose.transform().translation.xy();
    kind.push(gem::light(gem.id, middle, shine * pose.alpha));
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
