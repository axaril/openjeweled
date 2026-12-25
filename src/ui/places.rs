//! Where everything in the interface is, in landscape and in portrait.

use super::{MENU, RESULT};
use crate::layout::{
    BOARD, BOARD_SIZE, FOOTER, HEADER, Orientation, PANEL_GAP, SIDEBAR, VIEW_CENTER,
};
use bevy::prelude::*;

/// Between the edge of a panel and its text.
pub(super) const PADDING: f32 = 44.0;

/// Between columns.
pub(super) const GAP: f32 = 48.0;

/// The height of a button in a dialog, before scaling.
const DIALOG_ROW: f32 = 72.0;

/// The room for a number between the heading of a dialog and its buttons, before scaling.
const DIALOG_NUMBER: f32 = 84.0;

/// Where buttons are. They fill one column after another.
pub struct Grid {
    /// The middle of the first one.
    pub(super) first: Vec2,
    /// The size of each.
    pub(super) size: Vec2,
    pub(super) per_column: usize,
    /// How much larger the text is than in landscape.
    pub(super) scale: f32,
}

impl Grid {
    /// The middle of a button.
    pub fn middle(&self, i: usize) -> Vec2 {
        let place = Vec2::new((i / self.per_column) as f32, (i % self.per_column) as f32);
        self.first + place * (self.size + Vec2::X * GAP)
    }
}

/// A panel with a heading and one column of buttons.
pub struct Dialog {
    pub(super) area: Rect,
    /// The left end of the heading.
    pub(super) heading: Vec2,
    pub buttons: Grid,
}

/// Where everything is in one orientation. Positions of text are those of its left end.
pub struct Places {
    /// How much larger things are than in landscape. In portrait the view is narrower, and mostly
    /// that of a phone, where they must be large enough for a finger.
    pub(super) scale: f32,
    /// The panel at the top, with the title, the score and the level or the clock.
    pub(super) status: Rect,
    /// The panel at the bottom, with the buttons.
    pub(super) controls: Rect,
    pub(super) title: Vec2,
    pub(super) score: Vec2,
    pub(super) score_width: f32,
    /// The level, or the clock if there is a time limit.
    pub(super) level: Vec2,
    pub(super) level_width: f32,
    /// Hint and menu.
    pub buttons: Grid,
    /// The replay button. Below the board, so that it covers no gems.
    pub replay: Vec2,
    /// The middle of the menu.
    pub(super) middle: Vec2,
    /// The button that opens the dialog of debug mode, which is described in `ui/debug.rs`.
    pub debug: Grid,
}

impl Places {
    pub const fn of(orientation: Orientation) -> Self {
        match orientation {
            Orientation::Landscape => Self::landscape(),
            Orientation::Portrait => Self::portrait(),
        }
    }

    const fn landscape() -> Self {
        const RIGHT: f32 = BOARD.x - PANEL_GAP;
        const LEFT: f32 = RIGHT - SIDEBAR + PADDING;
        const WIDTH: f32 = SIDEBAR - 2.0 * PADDING;
        const MIDDLE: f32 = RIGHT - SIDEBAR / 2.0;
        /// The top of the buttons. Release builds have no DEBUG.
        const BUTTONS: f32 = if cfg!(debug_assertions) { 784.0 } else { 884.0 };
        Self {
            scale: 1.0,
            status: Rect {
                min: Vec2::new(RIGHT - SIDEBAR, BOARD.y),
                max: Vec2::new(RIGHT, 500.0),
            },
            controls: Rect {
                min: Vec2::new(RIGHT - SIDEBAR, BUTTONS - 42.0),
                max: Vec2::new(RIGHT, BOARD.y + BOARD_SIZE),
            },
            title: Vec2::new(LEFT, 122.0),
            score: Vec2::new(LEFT, 218.0),
            score_width: WIDTH,
            level: Vec2::new(LEFT, 368.0),
            level_width: WIDTH,
            buttons: Grid {
                first: Vec2::new(MIDDLE, 920.0),
                size: Vec2::new(WIDTH, 72.0),
                per_column: 2,
                scale: 1.0,
            },
            replay: Vec2::new(BOARD.x + BOARD_SIZE / 2.0, 1118.0),
            middle: VIEW_CENTER,
            debug: Grid {
                first: Vec2::new(MIDDLE, 820.0),
                size: Vec2::new(WIDTH, 72.0),
                per_column: 1,
                scale: 1.0,
            },
        }
    }

    const fn portrait() -> Self {
        const SCALE: f32 = 1.5;
        const LEFT: f32 = BOARD.x + PADDING;
        const WIDTH: f32 = BOARD_SIZE - 2.0 * PADDING;
        const TOP: f32 = BOARD.y - PANEL_GAP - HEADER;
        const BOTTOM: f32 = BOARD.y + BOARD_SIZE + PANEL_GAP + FOOTER;
        const MIDDLE: f32 = BOARD.x + BOARD_SIZE / 2.0;
        /// Has room for millions.
        const SCORE: f32 = 592.0;
        const HALF: f32 = (WIDTH - GAP) / 2.0;
        const LEVEL: f32 = WIDTH - SCORE - GAP;
        Self {
            scale: SCALE,
            status: Rect {
                min: Vec2::new(BOARD.x, TOP),
                max: Vec2::new(BOARD.x + BOARD_SIZE, TOP + HEADER),
            },
            controls: Rect {
                min: Vec2::new(BOARD.x, BOTTOM - FOOTER),
                max: Vec2::new(BOARD.x + BOARD_SIZE, BOTTOM),
            },
            title: Vec2::new(LEFT, TOP + 62.0),
            score: Vec2::new(LEFT, TOP + 138.0),
            score_width: SCORE,
            level: Vec2::new(LEFT + SCORE + GAP, TOP + 138.0),
            level_width: LEVEL,
            buttons: Grid {
                first: Vec2::new(LEFT + HALF / 2.0, BOTTOM - FOOTER / 2.0),
                size: Vec2::new(HALF, 72.0 * SCALE),
                per_column: 1,
                scale: SCALE,
            },
            replay: Vec2::new(MIDDLE, BOTTOM + 64.0),
            middle: Vec2::new(MIDDLE, BOARD.y + BOARD_SIZE / 2.0),
            debug: Grid {
                // Beside the title.
                first: Vec2::new(LEFT + SCORE + GAP + LEVEL / 2.0, TOP + 62.0),
                size: Vec2::new(LEVEL, 76.0),
                per_column: 1,
                scale: 1.3,
            },
        }
    }

    /// The menu, which pauses the game.
    pub fn menu(&self) -> Dialog {
        self.dialog(self.middle, MENU.len())
    }

    /// The result of a game that is over. It has the score above its buttons.
    pub fn result(&self) -> Dialog {
        let mut dialog = self.dialog(self.middle, RESULT.len());
        let more = DIALOG_NUMBER * self.scale / 2.0;
        dialog.area.min.y -= more;
        dialog.area.max.y += more;
        dialog.heading.y -= more;
        dialog.buttons.first.y += more;
        dialog
    }

    /// The size of a dialog with room for so many buttons.
    pub(super) fn dialog_size(&self, rows: usize) -> Vec2 {
        Vec2::new(460.0, 174.0 + DIALOG_ROW * rows as f32) * self.scale
    }

    /// Such a dialog, around `middle`.
    pub(super) fn dialog(&self, middle: Vec2, rows: usize) -> Dialog {
        let area = Rect::from_center_size(middle, self.dialog_size(rows));
        self.dialog_in(area, PADDING * self.scale, rows)
    }

    /// Such a dialog, with this much room on both sides of its rows.
    pub(super) fn dialog_in(&self, area: Rect, padding: f32, rows: usize) -> Dialog {
        let below_top = |x: f32, y: f32| Vec2::new(x, area.min.y + y * self.scale);
        Dialog {
            area,
            heading: below_top(area.min.x + padding, 67.0),
            buttons: Grid {
                first: below_top(area.center().x, 157.0),
                size: Vec2::new(area.width() - 2.0 * padding, DIALOG_ROW * self.scale),
                per_column: rows,
                scale: self.scale,
            },
        }
    }
}
