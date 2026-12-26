//! Where everything in the interface is, in landscape and in portrait.

use super::{
    MENU, RESULT,
    widgets::{INSET, NUMBER},
};
use crate::window::layout::{
    BOARD, BOARD_SIZE, FOOTER, HEADER, Orientation, PANEL_GAP, SIDEBAR, VIEW_CENTER,
};
use bevy::prelude::*;

/// Between the edge of a dialog and its text.
const PADDING: f32 = 44.0;

/// Between columns.
pub(super) const GAP: f32 = 48.0;

/// Between the strips around the board. More than their shadows reach.
pub(super) const STRIP_GAP: f32 = 20.0;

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

/// Where everything is in one orientation. Positions of text are those of its left end.
pub struct Places {
    /// How much larger things are than in landscape. In portrait the view is narrower, and mostly
    /// that of a phone, where they must be large enough for a finger.
    pub(super) scale: f32,
    /// The strip with the score.
    pub(super) score: Rect,
    /// The size of its digits, as long as they fit.
    pub(super) score_size: f32,
    /// The strip with the level, or the clock if there is a time limit.
    pub(super) level: Rect,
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
        const SCORE_END: f32 = BOARD.y + 154.0;
        const LEVEL: f32 = SCORE_END + STRIP_GAP;
        /// The buttons end where the board does.
        const BUTTON: f32 = 64.0;
        const PITCH: f32 = BUTTON + STRIP_GAP;
        const LAST: f32 = BOARD.y + BOARD_SIZE - BUTTON / 2.0;
        Self {
            scale: 1.0,
            score: Rect {
                min: Vec2::new(LEFT, BOARD.y),
                max: Vec2::new(RIGHT, SCORE_END),
            },
            score_size: 80.0,
            level: Rect {
                min: Vec2::new(LEFT, LEVEL),
                max: Vec2::new(RIGHT, LEVEL + 140.0),
            },
            buttons: Grid {
                first: Vec2::new(MIDDLE, LAST - PITCH),
                size: Vec2::new(SIDEBAR, BUTTON),
                per_column: 2,
                gap: Vec2::new(0.0, STRIP_GAP),
                scale: 1.0,
            },
            replay: Grid::single(
                Vec2::new(BOARD.x + BOARD_SIZE / 2.0, 1134.0),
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
        const TOP: f32 = BOARD.y - PANEL_GAP - HEADER;
        const BOTTOM: f32 = BOARD.y + BOARD_SIZE + PANEL_GAP + FOOTER;
        const MIDDLE: f32 = BOARD.x + BOARD_SIZE / 2.0;
        /// Has room for millions.
        const SCORE_END: f32 = LEFT + 680.0;
        const HALF: f32 = (BOARD_SIZE - STRIP_GAP) / 2.0;
        const DEBUG: f32 = 252.0;
        Self {
            scale: SCALE,
            score: Rect {
                min: Vec2::new(LEFT, TOP),
                max: Vec2::new(SCORE_END, TOP + HEADER),
            },
            score_size: NUMBER * SCALE,
            level: Rect {
                min: Vec2::new(SCORE_END + STRIP_GAP, TOP),
                max: Vec2::new(RIGHT, TOP + HEADER),
            },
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

    /// A dialog with room for so many buttons, around `middle`.
    fn dialog(&self, middle: Vec2, rows: usize) -> Dialog {
        let size = Vec2::new(460.0, 174.0 + DIALOG_ROW * rows as f32) * self.scale;
        let area = Rect::from_center_size(middle, size);
        let below_top = |x: f32, y: f32| Vec2::new(x, area.min.y + y * self.scale);
        Dialog {
            area,
            heading: below_top(area.min.x + PADDING * self.scale, 67.0),
            buttons: Grid {
                first: below_top(middle.x, 157.0),
                size: Vec2::new(size.x - 2.0 * PADDING * self.scale, DIALOG_ROW * self.scale),
                per_column: rows,
                gap: Vec2::ZERO,
                scale: self.scale,
            },
        }
    }
}
