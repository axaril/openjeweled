//! The result of a game: its score, what it has seen, and the best scores of its kind. The last two are
//! sections below headings, of which a click unfolds one and folds the other.
//!
//! There is one dialog for each [`Page`], and only that for what is unfolded is on screen. All of them have
//! their top at the same height, so a heading stays under the pointer when its section folds.

use super::{
    NUMBER_BELOW, Places, When, panel,
    places::{DIALOG_ROW, Dialog, Grid, WIDE_DIALOG},
    status::{Field, ScoreText, StatusLabel, with_commas},
    widgets::{ACCENT, INK, MUTED, NUMBER, number, set_text, spawn_heading, spawn_rows, text},
};
use crate::{
    Frame,
    game::{Action, Game, Leaderboard, PLACES, Section},
    sim::{SpecialKind, Variant},
    window::layout::{Orientation, at, z},
};
use bevy::{prelude::*, sprite::Anchor};

/// The room for the score between the heading and the first button, before scaling.
const SCORE: f32 = 84.0;
/// The height of a line of a section, and the room above and below them all, before scaling.
const LINE: f32 = 40.0;
const MARGIN: f32 = 12.0;
/// The size of the text there, before scaling.
const TEXT: f32 = 22.0;
/// What is unfolded.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Folded,
    /// Which statistics there are depends on the way to play.
    Statistics(Variant),
    Leaderboard,
}

impl Page {
    const ALL: [Self; 5] = [
        Self::Folded,
        Self::Statistics(Variant::Classic),
        Self::Statistics(Variant::Blitz),
        Self::Statistics(Variant::Alchemy),
        Self::Leaderboard,
    ];

    pub fn of(game: &Game) -> Self {
        match game.unfolded() {
            None => Self::Folded,
            Some(Section::Statistics) => Self::Statistics(game.variant()),
            Some(Section::Leaderboard) => Self::Leaderboard,
        }
    }

    /// How many of the buttons are above what is unfolded.
    fn rows_above(self) -> usize {
        match self {
            // Nothing is, so any split does.
            Self::Folded | Self::Statistics(_) => 1,
            Self::Leaderboard => 2,
        }
    }

    /// The buttons, the headings included.
    fn rows(self, has_replay: bool) -> Vec<(&'static str, &'static str, Action)> {
        let mark = |is_open| if is_open { "-" } else { "+" };
        let statistics = mark(matches!(self, Self::Statistics(_)));
        let leaderboard = mark(self == Self::Leaderboard);
        let mut rows = vec![
            (
                "STATISTICS",
                statistics,
                Action::Unfold(Section::Statistics),
            ),
            (
                "LEADERBOARD",
                leaderboard,
                Action::Unfold(Section::Leaderboard),
            ),
        ];
        if has_replay {
            rows.push(("WATCH BEST MOVE", "R", Action::Replay));
        }
        rows.extend([
            ("PLAY AGAIN", "Enter", Action::NewGame),
            ("MAIN MENU", "Esc", Action::MainMenu),
        ]);
        rows
    }

    /// The height of what is unfolded, before scaling.
    fn height(self) -> f32 {
        let lines = match self {
            Self::Folded => return 0.0,
            Self::Statistics(variant) => statistics(variant).len(),
            Self::Leaderboard => PLACES,
        };
        lines as f32 * LINE + 2.0 * MARGIN
    }
}

/// Whether this is what the result of the game looks like, be it on screen or not.
pub(super) fn is_current(page: Page, has_replay: bool, game: &Game) -> bool {
    page == Page::of(game) && has_replay == game.has_best_replay()
}

/// The lines of the statistics.
fn statistics(variant: Variant) -> Vec<(&'static str, Field)> {
    let detonated = Field::Detonated;
    let mut lines = vec![
        ("FLAME GEMS DETONATED", detonated(SpecialKind::Flame)),
        (
            "LIGHTNING GEMS DETONATED",
            detonated(SpecialKind::Lightning),
        ),
        ("HYPERCUBES DETONATED", detonated(SpecialKind::Hypercube)),
        ("SUPERNOVAS DETONATED", detonated(SpecialKind::Supernova)),
        ("BEST MOVE", Field::BestMove),
    ];
    match variant {
        Variant::Classic => lines.push(("BEST LEVEL", Field::Level)),
        Variant::Blitz => {}
        Variant::Alchemy => lines.push(("BEST MULTIPLIER", Field::BestMultiplier)),
    }
    lines
}

/// Where everything is on one page.
struct Layout {
    /// With all the buttons as if nothing were unfolded.
    dialog: Dialog,
    /// The buttons above and below what is unfolded.
    above: Grid,
    below: Grid,
    /// The top left corner of what is unfolded, and its width.
    content: Vec2,
    width: f32,
}

impl Places {
    fn result(&self, page: Page, has_replay: bool) -> Layout {
        let rows = page.rows(has_replay).len();
        let mut dialog = self.dialog(WIDE_DIALOG, rows);
        let tallest = Page::ALL.into_iter().map(Page::height).fold(0.0, f32::max);
        let score = SCORE * self.scale;
        // The tallest page is in the middle.
        let up = (score + tallest * self.scale) / 2.0;
        let height = page.height() * self.scale;
        dialog.area.min.y -= up;
        dialog.area.max.y += score + height - up;
        dialog.heading.y -= up;
        dialog.buttons.first.y += score - up;

        let Grid { first, size, .. } = dialog.buttons;
        let pitch = Vec2::Y * DIALOG_ROW * self.scale;
        let count = page.rows_above();
        let part = |first, per_column| Grid {
            first,
            size,
            per_column,
            gap: Vec2::ZERO,
            scale: self.scale,
        };
        let next = first + count as f32 * pitch;
        Layout {
            above: part(first, count),
            below: part(next + Vec2::Y * height, rows - count),
            content: next - size / 2.0,
            width: size.x,
            dialog,
        }
    }

    /// The panel of the result.
    #[cfg(test)]
    pub(super) fn result_area(&self, page: Page, has_replay: bool) -> Rect {
        self.result(page, has_replay).dialog.area
    }

    /// The middle of a button of the result.
    // Only the demo needs it.
    #[cfg_attr(any(not(debug_assertions), target_arch = "wasm32"), allow(dead_code))]
    pub fn result_button(&self, page: Page, has_replay: bool, action: Action) -> Option<Vec2> {
        let i = page
            .rows(has_replay)
            .iter()
            .position(|row| row.2 == action)?;
        let layout = self.result(page, has_replay);
        let count = page.rows_above();
        Some(if i < count {
            layout.above.middle(i)
        } else {
            layout.below.middle(i - count)
        })
    }
}

/// The score in a place of the leaderboard, from 0, or its number, which only takes its colour.
#[derive(Component)]
struct Place {
    index: usize,
    is_score: bool,
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(
        Update,
        show_leaderboard
            .run_if(|game: Res<Game>| game.is_over())
            .in_set(Frame::Draw),
    );
}

fn setup(mut commands: Commands) {
    for on in Orientation::ALL {
        let places = Places::of(on);
        for page in Page::ALL {
            for has_replay in [false, true] {
                spawn(&mut commands, on, page, has_replay, &places);
            }
        }
    }
}

fn spawn(commands: &mut Commands, on: Orientation, page: Page, has_replay: bool, places: &Places) {
    let shown = When::Result { page, has_replay }.on(on);
    let layout = places.result(page, has_replay);
    let (heading, scale) = (layout.dialog.heading, places.scale);
    let z = z::DIALOG + 2.0;
    commands.spawn((shown, panel::dialog(layout.dialog.area)));
    let width = layout.width;
    spawn_heading(commands, shown, "FINAL SCORE", heading, width, scale, z);
    let size = NUMBER * scale;
    commands.spawn((
        shown,
        ScoreText::new(size, width),
        number("0", size, at(heading + Vec2::Y * NUMBER_BELOW * scale, z)),
    ));

    let rows = page.rows(has_replay);
    let (above, below) = rows.split_at(page.rows_above());
    spawn_rows(commands, shown, above, &layout.above, z);
    spawn_rows(commands, shown, below, &layout.below, z);

    let line = |i: usize| {
        let y = (MARGIN + (i as f32 + 0.5) * LINE) * scale;
        let left = layout.content + Vec2::Y * y;
        (at(left, z), at(left + Vec2::X * width, z))
    };
    let size = TEXT * scale;
    match page {
        Page::Folded => {}
        Page::Statistics(variant) => {
            for (i, (name, field)) in statistics(variant).into_iter().enumerate() {
                let (left, right) = line(i);
                commands.spawn((
                    shown,
                    text(name, size, 0.02, MUTED),
                    Anchor::CENTER_LEFT,
                    left,
                ));
                commands.spawn((
                    shown,
                    StatusLabel::new(field),
                    text("", size, 0.02, INK),
                    Anchor::CENTER_RIGHT,
                    right,
                ));
            }
        }
        Page::Leaderboard => {
            for index in 0..PLACES {
                let (left, right) = line(index);
                let place = |is_score| Place { index, is_score };
                let name = (index + 1).to_string();
                commands.spawn((
                    shown,
                    place(false),
                    text(&name, size, 0.02, MUTED),
                    Anchor::CENTER_LEFT,
                    left,
                ));
                commands.spawn((
                    shown,
                    place(true),
                    text("", size, 0.02, INK),
                    Anchor::CENTER_RIGHT,
                    right,
                ));
            }
        }
    }
}

/// The scores of the same way to play. That of this game stands out.
fn show_leaderboard(
    game: Res<Game>,
    leaderboard: Res<Leaderboard>,
    mut places: Query<(&Place, &mut Text2d, &mut TextColor)>,
) {
    for (&Place { index, is_score }, mut text, mut color) in &mut places {
        let usual = if is_score { INK } else { MUTED };
        let is_latest = leaderboard.latest() == Some(index);
        color.set_if_neq(TextColor(if is_latest { ACCENT } else { usual }));
        if is_score {
            let score = leaderboard.score(game.variant(), index);
            set_text(&mut text, score.map_or("-".to_string(), with_commas));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folding_leaves_the_headings_above_in_place() {
        for on in Orientation::ALL {
            let places = Places::of(on);
            for has_replay in [false, true] {
                let middle =
                    |page, section| places.result_button(page, has_replay, Action::Unfold(section));
                for page in Page::ALL {
                    let folded = middle(Page::Folded, Section::Statistics);
                    assert_eq!(middle(page, Section::Statistics), folded);
                }
                assert_eq!(
                    middle(Page::Leaderboard, Section::Leaderboard),
                    middle(Page::Folded, Section::Leaderboard)
                );
            }
        }
    }

    #[test]
    fn every_page_fits_on_the_screen() {
        for on in Orientation::ALL {
            let places = Places::of(on);
            for page in Page::ALL {
                for has_replay in [false, true] {
                    let area = places.result_area(page, has_replay);
                    assert!(on.view().contains(area.min) && on.view().contains(area.max));
                    let button = |action| places.result_button(page, has_replay, action);
                    assert!(area.contains(button(Action::MainMenu).unwrap()));
                    assert_eq!(button(Action::Replay).is_some(), has_replay);
                }
            }
        }
    }
}
