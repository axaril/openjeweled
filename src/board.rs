//! Draws the gems and the markers on them.

use crate::{
    Frame,
    game::{Game, SimEvent},
    gem::{
        self, GemMaterial, Lights,
        aura::{self, Aura, Edge},
        flame::FlameMaterial,
        lightning::LightningMaterial,
    },
    layout::{BOARD, CELL, at, cell_center, z},
    sim::{Event, Gem, GemState, Pos, SpecialKind, positions},
};
use bevy::{mesh::MeshTag, platform::collections::HashMap, prelude::*};
use std::f32::consts::{PI, TAU};

/// How fast the selected gem turns, in radians per second.
const SPIN: f32 = TAU / 2.0;

/// What the gems are drawn with, and the entities that draw them.
#[derive(Resource)]
struct GemArt {
    /// By colour.
    looks: [(Handle<Mesh>, Handle<GemMaterial>); crate::sim::COLORS],
    /// By colour. See [`gem::corners`].
    corners: [Vec<Vec3>; crate::sim::COLORS],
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
    /// How brightly a special gem shines on others. Rises to 1 once it is made.
    shine: f32,
}

/// What surrounds a special gem on screen.
struct AuraView<M: Aura> {
    entity: Entity,
    material: Handle<M>,
    /// The colour and angle of the gem that it is shaped for.
    shape: (usize, f32),
}

impl GemView {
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

/// Marks the selected gem.
#[derive(Component)]
struct Selector;

/// Points at the gem that the hint says to move.
#[derive(Component)]
struct HintArrow;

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
            depth: z::GEMS,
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
        at(center.x, center.y, self.depth).with_scale(Vec3::new(size, size, 1.0))
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(
        Update,
        (draw_gems, draw_markers, log_specials).in_set(Frame::Draw),
    );
}

fn setup(
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<GemMaterial>>,
) {
    let top = at(0.0, BOARD.y, 0.0).translation.y;
    commands.insert_resource(GemArt {
        looks: gem::build(&mut meshes, &mut materials, top),
        corners: gem::corners(),
        aura_quad: meshes.add(aura::quad()),
        lights: Lights::default(),
        top,
        entities: HashMap::default(),
    });
    for p in positions() {
        let alpha = if (p.row + p.col) % 2 == 0 { 0.62 } else { 0.74 };
        let center = cell_center(p.row as f32, p.col as f32);
        commands.spawn((
            Sprite::from_color(Color::srgba(0.05, 0.02, 0.12, alpha), Vec2::splat(CELL)),
            at(center.x, center.y, z::TILES),
        ));
    }
    commands.spawn((
        Selector,
        Sprite::from_image(assets.load("art/ui/selector.png")),
        at(0.0, 0.0, z::MARKERS),
        Visibility::Hidden,
    ));
    commands.spawn((
        HintArrow,
        Sprite {
            // The art points up.
            flip_y: true,
            ..Sprite::from_image(assets.load("art/ui/hintarrow.png"))
        },
        at(0.0, 0.0, z::MARKERS),
        Visibility::Hidden,
    ));
}

/// Give every gem on the board an entity that looks like it, and despawn the others.
fn draw_gems(
    mut commands: Commands,
    game: Res<Game>,
    time: Res<Time>,
    mut art: ResMut<GemArt>,
    mut views: Query<(
        &mut GemView,
        &mut Transform,
        &mut MeshTag,
        &mut Mesh2d,
        &mut MeshMaterial2d<GemMaterial>,
    )>,
    mut fires: Query<&mut MeshMaterial2d<FlameMaterial>>,
    mut sparks: Query<&mut MeshMaterial2d<LightningMaterial>>,
    mut fire_materials: ResMut<Assets<FlameMaterial>>,
    mut spark_materials: ResMut<Assets<LightningMaterial>>,
    mut gem_materials: ResMut<Assets<GemMaterial>>,
) {
    let dt = time.delta_secs();
    let mut unused = std::mem::take(&mut art.entities);
    let mut lights = Lights::default();
    for (p, gem) in game.visible_sim().gems() {
        let mut pose = Pose::of(p, gem);
        if let Some(hint) = &game.hint
            && (hint.swap.from == p || hint.swap.to == p)
        {
            pose.scale += 0.07 * (time.elapsed_secs() * 9.0).sin();
        }
        let transform = pose.transform();
        let (mesh, material) = &art.looks[gem.color];

        let Some(entity) = unused.remove(&gem.id) else {
            let view = (
                GemView::default(),
                Mesh2d(mesh.clone()),
                MeshMaterial2d(material.clone()),
                gem::pack(0.0, pose.alpha, 0.0),
                transform,
            );
            let entity = commands.spawn(view).id();
            art.entities.insert(gem.id, entity);
            continue;
        };
        if let Ok((mut view, mut old_transform, mut tag, mut old_mesh, mut old_material)) =
            views.get_mut(entity)
        {
            let is_selected = game.selected == Some(p);
            view.animate(is_selected, gem::NEUTRAL_TURNS[gem.color], dt);
            if gem.special.is_some() {
                view.shine = (view.shine + dt * 3.0).min(1.0);
            } else {
                view.shine = 0.0;
            }
            let middle = transform.translation.xy();
            let light = gem::light(gem.id, middle, view.shine * pose.alpha);
            if gem.is_flame() {
                lights.fires.push(light);
            } else if gem.is_lightning() {
                lights.storms.push(light);
            }
            // Not only when it is created: a replay shows the same gems earlier on.
            let view = &mut *view;
            let turned = Turned {
                entity,
                gem,
                angle: view.angle,
            };
            turned.surround(
                &mut commands,
                &art,
                &mut fire_materials,
                &mut view.fire,
                gem.is_flame(),
            );
            turned.surround(
                &mut commands,
                &art,
                &mut spark_materials,
                &mut view.sparks,
                gem.is_lightning(),
            );
            tag.set_if_neq(gem::pack(view.angle, pose.alpha, view.glow));
            if old_transform.translation.z != pose.depth {
                // Bevy only looks at the depth of a 2D mesh when it is queued,
                // which a change of material causes and a move does not.
                old_material.set_changed();
                requeue(&view.fire, &mut fires);
                requeue(&view.sparks, &mut sparks);
            }
            old_transform.set_if_neq(transform);
            // The colour changes when the board is shuffled.
            if old_mesh.0 != *mesh {
                old_mesh.0 = mesh.clone();
                old_material.0 = material.clone();
            }
        }
        art.entities.insert(gem.id, entity);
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

/// Have Bevy look at the depth of an aura again.
fn requeue<M: Aura>(aura: &Option<AuraView<M>>, materials: &mut Query<&mut MeshMaterial2d<M>>) {
    if let Some(aura) = aura
        && let Ok(mut material) = materials.get_mut(aura.entity)
    {
        material.set_changed();
    }
}

/// A gem as it is turned, and the entity that draws it.
struct Turned<'a> {
    entity: Entity,
    gem: &'a Gem,
    angle: f32,
}

impl Turned<'_> {
    /// Give the gem an aura if it is to have one, fitted to its edge, or else take it away.
    fn surround<M: Aura>(
        &self,
        commands: &mut Commands,
        art: &GemArt,
        materials: &mut Assets<M>,
        aura: &mut Option<AuraView<M>>,
        wanted: bool,
    ) {
        if !wanted {
            if let Some(aura) = aura.take() {
                commands.entity(aura.entity).despawn();
            }
            return;
        }
        let shape = (self.gem.color, self.angle);
        if aura.as_ref().is_some_and(|aura| aura.shape == shape) {
            return;
        }
        let outline = gem::silhouette(&art.corners[self.gem.color], self.angle);
        let look = M::around(Edge::new(&outline, art.top));
        if let Some(aura) = aura {
            aura.shape = shape;
            if let Some(mut material) = materials.get_mut(&aura.material) {
                *material = look;
            }
        } else {
            let material = materials.add(look);
            let bundle = aura::bundle(self.gem.id, &art.aura_quad, material.clone());
            *aura = Some(AuraView {
                entity: commands.spawn((bundle, ChildOf(self.entity))).id(),
                material,
                shape,
            });
        }
    }
}

fn draw_markers(
    game: Res<Game>,
    time: Res<Time>,
    mut selector: Single<(&mut Transform, &mut Visibility), (With<Selector>, Without<HintArrow>)>,
    mut arrow: Single<(&mut Transform, &mut Visibility), (With<HintArrow>, Without<Selector>)>,
) {
    let place = |marker: &mut (Mut<Transform>, Mut<Visibility>), cell: Option<Pos>, lift: f32| {
        *marker.1 = if cell.is_some() {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
        if let Some(p) = cell {
            let center = cell_center(p.row as f32, p.col as f32);
            *marker.0 = at(center.x, center.y - lift, z::MARKERS);
        }
    };
    place(&mut selector, game.selected, 0.0);
    let bob = 66.0 + 10.0 * (time.elapsed_secs() * 6.0).sin();
    place(
        &mut arrow,
        game.hint.as_ref().map(|hint| hint.swap.from),
        bob,
    );
}

/// Hypercubes do not exist yet. Matches that earn one are logged; when they are added,
/// `origin` is where the gem should appear.
fn log_specials(mut events: MessageReader<SimEvent>) {
    for SimEvent(event) in events.read() {
        if let Event::Matched(m) = event
            && let Some(kind) = m.special
            && kind == SpecialKind::Hypercube
        {
            debug!("{kind:?} earned at {:?} (gem colour {})", m.origin, m.color);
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
