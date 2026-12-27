//! Where everything in the interface is, in landscape and in portrait. Those of a single screen are in its
//! own file.

use super::kit::INSET;
use crate::window::layout::{
    BAR_ROOM, BOARD, BOARD_SIZE, FOOTER, HEADER, Orientation, PANEL_GAP, SIDEBAR, VIEW_CENTER,
};
use bevy::prelude::*;

/// Between the edge of a dialog and its text.
const PADDING: f32 = 44.0;

/// Between columns.
pub(super) const GAP: f32 = 48.0;

/// Between the strips around the board.
pub(super) const STRIP_GAP: f32 = 20.0;

/// Between the board and the bars along it.
const BAR_GAP: f32 = 16.0;

/// The widths of a dialog, and of one with longer text, before scaling.
pub(super) const DIALOG: f32 = 460.0;
pub(super) const WIDE_DIALOG: f32 = 560.0;

/// The height of a button in a dialog, before scaling.
const DIALOG_ROW: f32 = 72.0;

/// Where buttons are. They fill one column after another.
pub struct Grid {
    /// The middle of the first one.
    pub(super) first: Vec2,
    /// The size of each.
    pub(super) size: Vec2,
    pub(super) per_column: usize,
    /// Between them.
    pub(super) gap: Vec2,
    /// How much larger the text is than in landscape.
    pub(super) scale: f32,
}

impl Grid {
    /// The middle of a button.
    pub fn middle(&self, i: usize) -> Vec2 {
        let place = Vec2::new((i / self.per_column) as f32, (i % self.per_column) as f32);
        self.first + place * (self.size + self.gap)
    }

    pub(super) fn area(&self, i: usize) -> Rect {
        Rect::from_center_size(self.middle(i), self.size)
    }

    /// The middles of the edges above and below a button.
    pub(super) fn top(&self, i: usize) -> Vec2 {
        self.middle(i) - Vec2::Y * self.size.y / 2.0
    }

    pub(super) fn bottom(&self, i: usize) -> Vec2 {
        self.middle(i) + Vec2::Y * self.size.y / 2.0
    }

    /// For a single button.
    const fn single(middle: Vec2, size: Vec2, scale: f32) -> Self {
        Self {
            first: middle,
            size,
            per_column: 1,
            gap: Vec2::ZERO,
            scale,
        }
    }
}

/// A panel with a heading and one column of buttons.
pub struct Dialog {
    pub(super) area: Rect,
    /// The left end of the heading.
    pub(super) heading: Vec2,
    pub buttons: Grid,
}

impl Dialog {
    /// The same dialog with so much more room between its heading and its buttons, around the same middle.
    pub(super) fn with_room(mut self, room: f32) -> Self {
        let half = room / 2.0;
        self.area.min.y -= half;
        self.area.max.y += half;
        self.heading.y -= half;
        self.buttons.first.y += half;
        self
    }
}

/// The area of a strip with its top left corner at `min`.
const fn strip(min: Vec2, width: f32, height: f32) -> Rect {
    Rect {
        min,
        max: Vec2::new(min.x + width, min.y + height),
    }
}

/// The bars above and below the board, which are this high.
const fn bars(height: f32) -> [Rect; 2] {
    let above = Vec2::new(BOARD.x, BOARD.y - BAR_GAP - height);
    let below = Vec2::new(BOARD.x, BOARD.y + BOARD_SIZE + BAR_GAP);
    [
        strip(above, BOARD_SIZE, height),
        strip(below, BOARD_SIZE, height),
    ]
}

/// Where everything is in one orientation. Positions of text are those of its left end.
pub struct Places {
    /// How much larger things are than in landscape. In portrait the view is narrower, and mostly
    /// that of a phone, where they must be large enough for a finger.
    pub(super) scale: f32,
    /// The strip with the score.
    pub(super) score: Rect,
    /// The right ends of the counts of gems and of cascades, which come and go, and the size of their text.
    pub(super) counts: [Vec2; 2],
    pub(super) count_text: f32,
    /// The bars above and below the board, and the size of the text in them.
    pub(super) bars: [Rect; 2],
    pub(super) bar_text: f32,
    /// Hint and menu.
    pub buttons: Grid,
    /// The replay button. Below the board, so that it covers no gems.
    pub replay: Grid,
    /// The middle of the menu.
    pub(super) middle: Vec2,
    /// The button that opens the dialog of debug mode, which is described in `ui/debug.rs`.
    pub debug: Grid,
}

impl Places {
    /// For what has to be spawned once for each orientation.
    pub(super) fn all() -> impl Iterator<Item = (Orientation, Self)> {
        Orientation::ALL.into_iter().map(|on| (on, Self::of(on)))
    }

    pub const fn of(orientation: Orientation) -> Self {
        match orientation {
            Orientation::Landscape => Self::landscape(),
            Orientation::Portrait => Self::portrait(),
        }
    }

    const fn landscape() -> Self {
        const RIGHT: f32 = BOARD.x - PANEL_GAP;
        const LEFT: f32 = RIGHT - SIDEBAR;
        const MIDDLE: f32 = RIGHT - SIDEBAR / 2.0;
        /// The buttons end where the board does.
        const BUTTON: f32 = 64.0;
        const PITCH: f32 = BUTTON + STRIP_GAP;
        const LAST: f32 = BOARD.y + BOARD_SIZE - BUTTON / 2.0;
        Self {
            scale: 1.0,
            score: strip(Vec2::new(LEFT, BOARD.y), SIDEBAR, 138.0),
            // Below the score.
            counts: [
                Vec2::new(RIGHT - INSET, BOARD.y + 200.0),
                Vec2::new(RIGHT - INSET, BOARD.y + 268.0),
            ],
            count_text: 52.0,
            bars: bars(32.0),
            bar_text: 24.0,
            buttons: Grid {
                first: Vec2::new(MIDDLE, LAST - PITCH),
                size: Vec2::new(SIDEBAR, BUTTON),
                per_column: 2,
                gap: Vec2::new(0.0, STRIP_GAP),
                scale: 1.0,
            },
            replay: Grid::single(
                Vec2::new(BOARD.x + BOARD_SIZE / 2.0, 1156.0),
                Vec2::new(320.0, 44.0),
                0.9,
            ),
            middle: VIEW_CENTER,
            debug: Grid::single(
                Vec2::new(MIDDLE, LAST - 2.0 * PITCH),
                Vec2::new(SIDEBAR, BUTTON),
                1.0,
            ),
        }
    }

    const fn portrait() -> Self {
        const SCALE: f32 = 1.5;
        const LEFT: f32 = BOARD.x;
        const RIGHT: f32 = BOARD.x + BOARD_SIZE;
        const TOP: f32 = BOARD.y - BAR_ROOM - HEADER;
        const BOTTOM: f32 = BOARD.y + BOARD_SIZE + BAR_ROOM + FOOTER;
        const MIDDLE: f32 = BOARD.x + BOARD_SIZE / 2.0;
        const HALF: f32 = (BOARD_SIZE - STRIP_GAP) / 2.0;
        const DEBUG: f32 = 252.0;
        Self {
            scale: SCALE,
            score: strip(Vec2::new(LEFT, TOP), BOARD_SIZE, HEADER),
            // Between the heading of the score and the level, as there is no room elsewhere.
            counts: [
                Vec2::new(LEFT + 515.0, TOP + 34.0 * SCALE),
                Vec2::new(LEFT + 820.0, TOP + 34.0 * SCALE),
            ],
            count_text: 40.0,
            bars: bars(BAR_ROOM - 2.0 * BAR_GAP),
            bar_text: 38.0,
            buttons: Grid {
                first: Vec2::new(LEFT + HALF / 2.0, BOTTOM - FOOTER / 2.0),
                size: Vec2::new(HALF, FOOTER),
                per_column: 1,
                gap: Vec2::new(STRIP_GAP, 0.0),
                scale: SCALE,
            },
            replay: Grid::single(
                Vec2::new(MIDDLE, BOTTOM + 64.0),
                Vec2::new(480.0, 72.0),
                1.35,
            ),
            middle: Vec2::new(MIDDLE, BOARD.y + BOARD_SIZE / 2.0),
            // Beside the replay button.
            debug: Grid::single(
                Vec2::new(RIGHT - DEBUG / 2.0, BOTTOM + 64.0),
                Vec2::new(DEBUG, 72.0),
                1.1,
            ),
        }
    }

    /// The left end of the heading in the strip `area`, and the width of what is in it.
    pub(super) fn inside(&self, area: Rect) -> (Vec2, f32) {
        let inset = INSET * self.scale;
        let heading = area.min + Vec2::new(inset, 34.0 * self.scale);
        (heading, area.width() - 2.0 * inset)
    }

    /// A dialog of this width with room for so many buttons.
    pub(super) fn dialog(&self, width: f32, rows: usize) -> Dialog {
        let size = Vec2::new(width, 174.0 + DIALOG_ROW * rows as f32) * self.scale;
        let area = Rect::from_center_size(self.middle, size);
        let below_top = |x: f32, y: f32| Vec2::new(x, area.min.y + y * self.scale);
        Dialog {
            area,
            heading: below_top(area.min.x + PADDING * self.scale, 67.0),
            buttons: Grid {
                first: below_top(self.middle.x, 157.0),
                size: Vec2::new(size.x - 2.0 * PADDING * self.scale, DIALOG_ROW * self.scale),
                per_column: rows,
                gap: Vec2::ZERO,
                scale: self.scale,
            },
        }
    }
}
