//! Screen layout, in the 1920x1080 design space the art was drawn for.
//!
//! Positions are written as in an image editor: origin at the top left, y pointing down.
//! [`at`] converts them to Bevy's world space.

use crate::sim::SIZE;
use bevy::{camera::ScalingMode, prelude::*};

pub const DESIGN: Vec2 = Vec2::new(1920.0, 1080.0);
/// The area that is always visible. Taller than the design space, which cuts off the
/// lower button housing and the bottom frame, so that everything has a margin.
const VIEW: Vec2 = Vec2::new(1920.0, 1200.0);
/// Middle of the view, level with the middle of the artwork (y from 14 to 1102).
pub const VIEW_CENTER: Vec2 = Vec2::new(960.0, 558.0);
pub const CELL: f32 = 128.0;
pub const BOARD_SIZE: f32 = CELL * SIZE as f32;
/// Top left corner of the board.
pub const BOARD: Vec2 = Vec2::new(685.0, 46.0);

/// Draw order, back to front.
pub mod z {
    pub const BACKGROUND: f32 = 0.0;
    pub const TILES: f32 = 1.0;
    pub const GEMS: f32 = 10.0;
    pub const MARKERS: f32 = 15.0;
    pub const SHARDS: f32 = 20.0;
    pub const FRAME: f32 = 30.0;
    pub const HUD: f32 = 40.0;
    pub const POPUPS: f32 = 50.0;
    pub const DIALOG: f32 = 100.0;
}

/// A transform for a point in design space.
pub fn at(x: f32, y: f32, z: f32) -> Transform {
    Transform::from_xyz(x - DESIGN.x / 2.0, DESIGN.y / 2.0 - y, z)
}

/// Convert a world position to design space.
pub fn to_design(world: Vec2) -> Vec2 {
    Vec2::new(world.x + DESIGN.x / 2.0, DESIGN.y / 2.0 - world.y)
}

/// Centre of a cell. Fractions are positions between cells.
pub fn cell_center(row: f32, col: f32) -> Vec2 {
    BOARD + Vec2::new(col + 0.5, row + 0.5) * CELL
}

#[derive(Component)]
struct Background;

pub fn plugin(app: &mut App) {
    app.insert_resource(ClearColor(Color::BLACK))
        .add_systems(Startup, setup)
        .add_systems(Update, cover_window);
}

fn setup(mut commands: Commands, assets: Res<AssetServer>) {
    commands.spawn((
        Camera2d,
        Projection::Orthographic(OrthographicProjection {
            // Fit the view in any window; the background fills what is left.
            scaling_mode: ScalingMode::AutoMin {
                min_width: VIEW.x,
                min_height: VIEW.y,
            },
            ..OrthographicProjection::default_2d()
        }),
        at(VIEW_CENTER.x, VIEW_CENTER.y, 0.0),
    ));
    commands.spawn((
        Background,
        Sprite::from_image(assets.load("art/complete_backgrounds/snowy_cliffs_castle.png")),
        at(VIEW_CENTER.x, VIEW_CENTER.y, z::BACKGROUND),
    ));
}

fn cover_window(
    projection: Single<&Projection, Changed<Projection>>,
    mut background: Single<&mut Transform, With<Background>>,
) {
    if let Projection::Orthographic(projection) = *projection {
        let view = projection.area.size();
        let image = Vec2::new(1920.0, 1200.0);
        let scale = (view / image).max_element().max(1.0);
        background.scale = Vec3::new(scale, scale, 1.0);
    }
}
