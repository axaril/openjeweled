//! Screen layout, in the 1920x1080 design space the art was drawn for.
//!
//! Positions are written as in an image editor: origin at the top left, y pointing down.
//! [`at`] converts them to Bevy's world space.
//!
//! The board is always in the same place. In a tall window the camera shows another area around it,
//! and the interface is above and below the board instead of beside it: see [`Orientation`].

use crate::sim::{Pos, SIZE};
use bevy::{camera::ScalingMode, prelude::*};

pub const DESIGN: Vec2 = Vec2::new(1920.0, 1080.0);
/// The area that is always visible in landscape. Taller than the design space, for a margin,
/// the bars along the board and the replay button.
const VIEW: Vec2 = Vec2::new(1920.0, 1272.0);
/// Middle of that, level with the middle of the board.
pub const VIEW_CENTER: Vec2 = Vec2::new(960.0, 558.0);
pub const CELL: f32 = 128.0;
pub const BOARD_SIZE: f32 = CELL * SIZE as f32;
/// In landscape, the width of the interface to the left of the board.
pub const SIDEBAR: f32 = 440.0;
/// Between the panel of the board and those around it.
pub const PANEL_GAP: f32 = 40.0;
/// Top left corner of the board. With the panels beside it, it is in the middle of the view.
pub const BOARD: Vec2 = Vec2::new((DESIGN.x - BOARD_SIZE + SIDEBAR + PANEL_GAP) / 2.0, 46.0);

/// In portrait, the heights of what is above and below the board.
pub const HEADER: f32 = 200.0;
pub const FOOTER: f32 = 108.0;
/// In portrait, the room between those and the board, for the bars along it.
pub const BAR_ROOM: f32 = 84.0;
/// In portrait, the room above the panels, and below them for the replay button.
const MARGIN: f32 = 28.0;
const BELOW: f32 = 132.0;
/// In portrait, how much more room there is above the panels in poker, which has more to show.
pub const POKER_HEADROOM: f32 = 160.0;
/// In portrait, the least room at the sides. In points of the screen, unlike the rest, so that it is as small
/// on every phone.
const SIDE: f32 = 3.0;

/// Which of the two arrangements of the interface is on screen.
#[derive(Resource, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Orientation {
    /// The score and the buttons are to the left of the board, at the top and the bottom.
    #[default]
    Landscape,
    /// The score is above the board, and the buttons are below it.
    Portrait,
}

/// How much more room the game on screen needs above the board in portrait.
#[derive(Resource, Clone, Copy, PartialEq, Debug, Default)]
pub struct Headroom(pub f32);

impl Orientation {
    pub const ALL: [Self; 2] = [Self::Landscape, Self::Portrait];

    /// The one that shows the board larger in a window of this size.
    fn best_for(window: Vec2, headroom: f32) -> Self {
        let scale = |orientation: Self| (window / orientation.view(headroom).size()).min_element();
        if scale(Self::Portrait) > scale(Self::Landscape) {
            Self::Portrait
        } else {
            Self::Landscape
        }
    }

    /// [`Self::view`] with room at the sides, of `side` points in a window of this size.
    fn view_with_sides(self, window: Vec2, side: f32, headroom: f32) -> Rect {
        let view = self.view(headroom);
        match self {
            Self::Landscape => view,
            Self::Portrait => {
                let part = 1.0 - 2.0 * side / window.x.max(4.0 * side);
                Rect::from_center_size(view.center(), view.size() / Vec2::new(part, 1.0))
            }
        }
    }

    /// The area that is always visible, in design space, without the room at the sides.
    /// See [`Headroom`].
    pub fn view(self, headroom: f32) -> Rect {
        match self {
            Self::Landscape => Rect::from_center_size(VIEW_CENTER, VIEW),
            Self::Portrait => Rect::from_corners(
                BOARD - Vec2::new(0.0, BAR_ROOM + HEADER + headroom + MARGIN),
                BOARD + BOARD_SIZE + Vec2::new(0.0, BAR_ROOM + FOOTER + BELOW),
            ),
        }
    }
}

/// Draw order, back to front.
pub mod z {
    pub const BACKGROUND: f32 = 0.0;
    pub const PANEL: f32 = 0.5;
    pub const TILES: f32 = 1.0;
    pub const GEMS: f32 = 10.0;
    pub const MARKERS: f32 = 15.0;
    /// Between the board and the effects, see `graphics/effects/screen/dim.rs`.
    pub const DIM: f32 = 18.0;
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
        .init_resource::<Orientation>()
        .init_resource::<Headroom>()
        .add_systems(Startup, setup)
        .add_systems(PreUpdate, fit_window);
}

/// The camera that shows the game. There may be another for a moment, see `graphics/smoothing.rs`.
#[derive(Component)]
pub struct MainCamera;

fn setup(mut commands: Commands) {
    // `fit_window` points it at the right area.
    commands.spawn((
        MainCamera,
        Camera2d,
        Projection::Orthographic(OrthographicProjection::default_2d()),
    ));
}

/// How large a point of the screen is in the window. On the web, `index.html` enlarges the page on screens
/// with more than 2 pixels to a point.
fn page_scale(pixels_per_point: f32) -> f32 {
    if cfg!(target_arch = "wasm32") {
        (2.0 / pixels_per_point).min(1.0)
    } else {
        1.0
    }
}

/// Choose the orientation, and fit its view in the window. The background fills what is left.
fn fit_window(
    window: Single<&Window>,
    headroom: Res<Headroom>,
    mut orientation: ResMut<Orientation>,
    camera: Single<(&mut Projection, &mut Transform), With<MainCamera>>,
    mut shown: Local<Option<Rect>>,
) {
    let size = window.size();
    // A minimized window has no size.
    if size.min_element() <= 0.0 {
        return;
    }
    let best = Orientation::best_for(size, headroom.0);
    orientation.set_if_neq(best);
    let view = best.view_with_sides(size, SIDE * page_scale(window.scale_factor()), headroom.0);
    if *shown == Some(view) {
        return;
    }
    *shown = Some(view);
    let (mut projection, mut place) = camera.into_inner();
    *place = at(view.center(), 0.0);
    if let Projection::Orthographic(projection) = &mut *projection {
        projection.scaling_mode = ScalingMode::AutoMin {
            min_width: view.width(),
            min_height: view.height(),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_narrow_window_has_a_small_margin_at_the_sides() {
        for window in [Vec2::new(390.0, 844.0), Vec2::new(320.0, 568.0)] {
            assert_eq!(Orientation::best_for(window, 0.0), Orientation::Portrait);
            let view = Orientation::Portrait
                .view_with_sides(window, SIDE, 0.0)
                .size();
            // It is the width that decides the scale.
            let scale = window.x / view.x;
            assert!(scale < window.y / view.y, "{window}");
            let side = (window.x - BOARD_SIZE * scale) / 2.0;
            assert!((side - SIDE).abs() < 0.01, "{side}");
        }
    }

    #[test]
    fn the_orientation_follows_the_window() {
        for (width, height, expected) in [
            (1280.0, 720.0, Orientation::Landscape),
            (844.0, 390.0, Orientation::Landscape),
            (1024.0, 768.0, Orientation::Landscape),
            (390.0, 844.0, Orientation::Portrait),
            (768.0, 1024.0, Orientation::Portrait),
        ] {
            let window = Vec2::new(width, height);
            assert_eq!(Orientation::best_for(window, 0.0), expected, "{window}");
        }
    }
}
