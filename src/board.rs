//! Draws the gems and the markers on them.

use crate::{
    Frame,
    flame::{self, FlameMaterial},
    game::{Game, SimEvent},
    gem::{self, GemMaterial},
    layout::{BOARD, BOARD_SIZE, CELL, at, cell_center, z},
    sim::{GemState, Pos, SpecialKind, positions},
};
use bevy::{mesh::MeshTag, platform::collections::HashMap, prelude::*};
use std::f32::consts::TAU;

/// How fast the selected gem turns, in radians per second.
const SPIN: f32 = TAU / 2.0;

/// Tints for effects. Index with [`crate::sim::Gem::color`].
pub const GEM_COLORS: [Color; crate::sim::COLORS] = [
    Color::srgb(1.0, 0.25, 0.3),
    Color::srgb(1.0, 1.0, 1.0),
    Color::srgb(0.3, 1.0, 0.45),
    Color::srgb(1.0, 0.9, 0.25),
    Color::srgb(1.0, 0.4, 1.0),
    Color::srgb(1.0, 0.65, 0.25),
    Color::srgb(0.4, 0.75, 1.0),
];

#[derive(Resource)]
struct GemArt {
    /// By colour.
    looks: [(Handle<Mesh>, Handle<GemMaterial>); crate::sim::COLORS],
    /// By colour. See [`gem::corners`].
    corners: [Vec<Vec3>; crate::sim::COLORS],
    flame_quad: Handle<Mesh>,
    /// The flame gems, as last given to the gems' materials.
    fires: Vec<Vec4>,
    /// The world height of the top of the board.
    top: f32,
    entities: HashMap<u32, Entity>,
}

/// A gem on screen.
#[derive(Component, Default)]
struct GemView {
    /// How far it has turned, from 0 to a full turn. 0 faces the player.
    angle: f32,
    glow: f32,
    /// The fire, if it is a flame gem.
    fire: Option<Fire>,
    /// How brightly the fire shines on other gems. Rises to 1 once it is lit.
    firelight: f32,
}

struct Fire {
    entity: Entity,
    material: Handle<FlameMaterial>,
    /// The colour and angle of the gem that it is shaped for.
    shape: (usize, f32),
}

impl GemView {
    /// `neutral` is the turn after which this gem looks the same again.
    fn animate(&mut self, selected: bool, neutral: f32, dt: f32) {
        self.glow += (if selected { 1.0 } else { 0.0 } - self.glow) * (1.0 - (-dt * 10.0).exp());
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

#[derive(Component)]
struct Selector;

#[derive(Component)]
struct HintArrow;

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
        flame_quad: meshes.add(flame::quad()),
        fires: Vec::new(),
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
    let middle = BOARD.x + BOARD_SIZE / 2.0;
    commands.spawn((
        Sprite::from_image(assets.load("art/ui/in_game/top_frame.png")),
        at(middle, 40.0, z::FRAME),
    ));
    commands.spawn((
        Sprite::from_image(assets.load("art/ui/in_game/thin_bottom_frame.png")),
        at(middle, 1083.0, z::FRAME),
    ));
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
    mut fire_materials: ResMut<Assets<FlameMaterial>>,
    mut gem_materials: ResMut<Assets<GemMaterial>>,
) {
    let mut unused = std::mem::take(&mut art.entities);
    let mut lights = Vec::new();
    for (p, gem) in game.visible_sim().gems() {
        let progress = gem.progress();
        let mut row = gem.y;
        let mut col = p.col as f32;
        let mut depth = z::GEMS;
        let mut scale = 1.0;
        let mut alpha = 1.0;
        match gem.state {
            GemState::Free => {}
            GemState::Swapping { with, .. } => {
                let t = progress * progress * (3.0 - 2.0 * progress);
                row = p.row as f32 + (with.row as f32 - p.row as f32) * t;
                col += (with.col as f32 - col) * t;
                // One gem passes in front of the other.
                let front = (p.row, p.col) < (with.row, with.col);
                let bulge = 0.12 * (t * std::f32::consts::PI).sin();
                scale += if front { bulge } else { -bulge };
                depth += if front { 1.0 } else { 0.0 };
            }
            GemState::Clearing { .. } => {
                // Swell briefly, then vanish.
                scale = if progress < 0.25 {
                    1.0 + progress * 0.6
                } else {
                    1.15 * (1.0 - (progress - 0.25) / 0.75)
                };
                alpha = 1.0 - progress * progress;
            }
        }
        if gem.is_flame() {
            // Its fire reaches over its neighbours.
            depth += 2.0;
        }
        if let Some(hint) = &game.hint
            && (hint.swap.from == p || hint.swap.to == p)
        {
            scale += 0.07 * (time.elapsed_secs() * 9.0).sin();
        }

        let center = cell_center(row, col);
        let size = scale * CELL / 2.0;
        let transform = at(center.x, center.y, depth).with_scale(Vec3::new(size, size, 1.0));
        let (mesh, material) = &art.looks[gem.color];

        let entity = match unused.remove(&gem.id) {
            Some(entity) => {
                if let Ok((mut view, mut old_transform, mut tag, mut old_mesh, mut old_material)) =
                    views.get_mut(entity)
                {
                    view.animate(
                        game.selected == Some(p),
                        gem::NEUTRAL_TURNS[gem.color],
                        time.delta_secs(),
                    );
                    // Not only when it is created: a replay shows the same gems earlier on.
                    if gem.is_flame() {
                        view.firelight = (view.firelight + time.delta_secs() * 3.0).min(1.0);
                        let middle = transform.translation.xy();
                        lights.push(gem::fire(gem.id, middle, view.firelight * alpha));
                        let shape = (gem.color, view.angle);
                        if view.fire.as_ref().is_none_or(|fire| fire.shape != shape) {
                            let edge = gem::silhouette(&art.corners[gem.color], view.angle);
                            let look = FlameMaterial::new(&edge, art.top);
                            if let Some(fire) = &mut view.fire {
                                fire.shape = shape;
                                if let Some(mut material) = fire_materials.get_mut(&fire.material) {
                                    *material = look;
                                }
                            } else {
                                let material = fire_materials.add(look);
                                let fire = flame::bundle(gem.id, &art.flame_quad, material.clone());
                                view.fire = Some(Fire {
                                    entity: commands.spawn((fire, ChildOf(entity))).id(),
                                    material,
                                    shape,
                                });
                            }
                        }
                    } else if let Some(fire) = view.fire.take() {
                        commands.entity(fire.entity).despawn();
                        view.firelight = 0.0;
                    }
                    tag.set_if_neq(gem::pack(view.angle, alpha, view.glow));
                    if old_transform.translation.z != depth {
                        // Bevy only looks at the depth of a 2D mesh when it is queued,
                        // which a change of material causes and a move does not.
                        old_material.set_changed();
                        if let Some(fire) = &view.fire
                            && let Ok(mut material) = fires.get_mut(fire.entity)
                        {
                            material.set_changed();
                        }
                    }
                    old_transform.set_if_neq(transform);
                    // The colour changes when the board is shuffled.
                    if old_mesh.0 != *mesh {
                        old_mesh.0 = mesh.clone();
                        old_material.0 = material.clone();
                    }
                }
                entity
            }
            None => commands
                .spawn((
                    GemView::default(),
                    Mesh2d(mesh.clone()),
                    MeshMaterial2d(material.clone()),
                    gem::pack(0.0, alpha, 0.0),
                    transform,
                ))
                .id(),
        };
        art.entities.insert(gem.id, entity);
    }
    for entity in unused.into_values() {
        commands.entity(entity).despawn();
    }
    // The shader does the flickering, so this is only needed when a flame gem moves or fades.
    if art.fires != lights {
        for (_, material) in &art.looks {
            if let Some(mut material) = gem_materials.get_mut(material) {
                material.set_fires(&lights);
            }
        }
        art.fires = lights;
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
            // Above the frame, so that it shows over the top row.
            *marker.0 = at(center.x, center.y - lift, z::FRAME + 1.0);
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

/// Only flame gems exist so far. Matches that earn another special gem are logged; when
/// they are added, `origin` is where the gem should appear.
fn log_specials(mut events: MessageReader<SimEvent>) {
    for SimEvent(event) in events.read() {
        if let crate::sim::Event::Matched(m) = event
            && let Some(kind) = m.special
            && kind != SpecialKind::Flame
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
