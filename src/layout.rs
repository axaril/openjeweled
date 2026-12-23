//! Screen layout, in the 1920x1080 design space the art was drawn for.
//!
//! Positions are written as in an image editor: origin at the top left, y pointing down.
//! [`at`] converts them to Bevy's world space.

use crate::sim::{Pos, SIZE};
use bevy::{camera::ScalingMode, prelude::*};

pub const DESIGN: Vec2 = Vec2::new(1920.0, 1080.0);
/// The area that is always visible. Taller than the design space, for a margin and the replay
/// button.
const VIEW: Vec2 = Vec2::new(1920.0, 1200.0);
/// Middle of the view, level with the middle of the board.
pub const VIEW_CENTER: Vec2 = Vec2::new(960.0, 558.0);
pub const CELL: f32 = 128.0;
pub const BOARD_SIZE: f32 = CELL * SIZE as f32;
/// The width of the sidebar, to the left of the board.
pub const SIDEBAR: f32 = 440.0;
/// Top left corner of the board. With the sidebar it is in the middle of the view.
pub const BOARD: Vec2 = Vec2::new((DESIGN.x - BOARD_SIZE + SIDEBAR) / 2.0, 46.0);

/// Draw order, back to front.
pub mod z {
    pub const BACKGROUND: f32 = 0.0;
    pub const PANEL: f32 = 0.5;
    pub const TILES: f32 = 1.0;
    pub const GEMS: f32 = 10.0;
    pub const MARKERS: f32 = 15.0;
    pub const SHARDS: f32 = 20.0;
    pub const HUD: f32 = 40.0;
    pub const POPUPS: f32 = 50.0;
    pub const DIALOG: f32 = 100.0;
}

/// A transform for a point in design space.
pub fn at(p: Vec2, z: f32) -> Transform {
    Transform::from_xyz(p.x - DESIGN.x / 2.0, DESIGN.y / 2.0 - p.y, z)
}

/// Convert a world position to design space.
pub fn to_design(world: Vec2) -> Vec2 {
    Vec2::new(world.x + DESIGN.x / 2.0, DESIGN.y / 2.0 - world.y)
}

/// Centre of a cell. Fractions are positions between cells.
pub fn cell_center(row: f32, col: f32) -> Vec2 {
    BOARD + Vec2::new(col + 0.5, row + 0.5) * CELL
}

/// The same for a place on the board.
pub fn pos_center(p: Pos) -> Vec2 {
    cell_center(p.row as f32, p.col as f32)
}

/// For something that is only there at times.
pub fn visible_if(is_shown: bool) -> Visibility {
    if is_shown {
        Visibility::Visible
    } else {
        Visibility::Hidden
    }
}

pub fn plugin(app: &mut App) {
    app.insert_resource(ClearColor(Color::BLACK))
        .add_systems(Startup, setup);
}

fn setup(mut commands: Commands) {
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
        at(VIEW_CENTER, 0.0),
    ));
}
