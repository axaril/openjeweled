//! Draws the gems and the markers on them.

use crate::{
    Frame,
    game::{Game, SimEvent},
    layout::{BOARD, BOARD_SIZE, CELL, at, cell_center, z},
    sim::{GemState, Pos, positions},
};
use bevy::{platform::collections::HashMap, prelude::*};

/// Where each colour sits in `gems_shadowed.png`, which holds the flat 2D gems.
/// Index with [`crate::sim::Gem::color`].
const SHEET: &str = "gems/special/sheets/gems_shadowed.png";

/// Tints for effects, in the same order as the sheet.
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
struct GemSprites {
    sheet: Handle<Image>,
    entities: HashMap<u32, Entity>,
}

#[derive(Component)]
struct GemSprite;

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

fn setup(mut commands: Commands, assets: Res<AssetServer>) {
    commands.insert_resource(GemSprites {
        sheet: assets.load(SHEET),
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
    mut gems: ResMut<GemSprites>,
    mut sprites: Query<(&mut Sprite, &mut Transform), With<GemSprite>>,
) {
    let mut unused = std::mem::take(&mut gems.entities);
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
        if let Some(hint) = &game.hint
            && (hint.swap.from == p || hint.swap.to == p)
        {
            scale += 0.07 * (time.elapsed_secs() * 9.0).sin();
        }

        // Cut off whatever is above the top of the board.
        let hidden = (-row).clamp(0.0, 1.0);
        let left = gem.color as f32 * CELL;
        let rect = Rect::new(left, hidden * CELL, left + CELL, CELL);
        let center = cell_center(row + hidden / 2.0, col);
        let sprite = Sprite {
            image: gems.sheet.clone(),
            color: Color::WHITE.with_alpha(if hidden < 1.0 { alpha } else { 0.0 }),
            // Never zero, or the sprite would fall back to the size of the image.
            rect: Some(if hidden < 1.0 {
                rect
            } else {
                Rect::new(left, 0.0, left + CELL, CELL)
            }),
            ..default()
        };
        let transform = at(center.x, center.y, depth).with_scale(Vec3::new(scale, scale, 1.0));

        let entity = match unused.remove(&gem.id) {
            Some(entity) => {
                if let Ok((mut old_sprite, mut old_transform)) = sprites.get_mut(entity) {
                    old_sprite.set_if_neq(sprite);
                    old_transform.set_if_neq(transform);
                }
                entity
            }
            None => commands.spawn((GemSprite, sprite, transform)).id(),
        };
        gems.entities.insert(gem.id, entity);
    }
    for entity in unused.into_values() {
        commands.entity(entity).despawn();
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

/// Special gems are not in the prototype. Matches that earn one are only logged; when
/// they are added, `origin` is where the gem should appear.
fn log_specials(mut events: MessageReader<SimEvent>) {
    for SimEvent(event) in events.read() {
        if let crate::sim::Event::Matched(m) = event
            && let Some(kind) = m.special
        {
            debug!("{kind:?} earned at {:?} (gem colour {})", m.origin, m.color);
        }
    }
}
