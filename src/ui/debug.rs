//! The dialog of debug mode, where one chooses what to prepare. To add something, add a row to a group,
//! or a group to a column: the dialog grows to fit.

use super::{
    Places,
    kit::{MUTED, Painter, Row, panel, set_text},
    places::{GAP, Grid},
    shown::When,
};
use crate::{
    Frame,
    game::{Action, Game},
    sim::{Setup, SpecialKind},
};
use bevy::prelude::*;

struct Group {
    title: &'static str,
    /// Each with its key, see `setup_for` in `game/controls.rs`.
    rows: &'static [Row],
}

/// What there is to choose from, in two columns.
const COLUMNS: [&[Group]; 2] = [
    &[
        Group {
            title: "MATCHES IN A LINE",
            rows: &[
                Row::new("FOUR", Action::Prepare(Setup::Line(4))).note("4"),
                Row::new("FIVE", Action::Prepare(Setup::Line(5))).note("5"),
                Row::new("SIX", Action::Prepare(Setup::Line(6))).note("6"),
                Row::new("SEVEN", Action::Prepare(Setup::Line(7))).note("7"),
                Row::new("EIGHT", Action::Prepare(Setup::Line(8))).note("8"),
            ],
        },
        Group {
            title: "SPECIAL GEMS",
            rows: &[
                Row::new("FLAME", Action::Prepare(Setup::Special(SpecialKind::Flame))).note("1"),
                Row::new(
                    "LIGHTNING",
                    Action::Prepare(Setup::Special(SpecialKind::Lightning)),
                )
                .note("2"),
                Row::new(
                    "HYPERCUBE",
                    Action::Prepare(Setup::Special(SpecialKind::Hypercube)),
                )
                .note("3"),
                Row::new(
                    "SUPERNOVA",
                    Action::Prepare(Setup::Special(SpecialKind::Supernova)),
                )
                .note("Shift+1"),
            ],
        },
    ],
    &[
        Group {
            title: "MATCHES IN L, T, +",
            rows: &[
                Row::new("MULTI-THREE", Action::Prepare(Setup::Multi(3))).note("Shift+3"),
                Row::new("MULTI-FOUR", Action::Prepare(Setup::Multi(4))).note("Shift+4"),
                Row::new("MULTI-FIVE", Action::Prepare(Setup::Multi(5))).note("Shift+5"),
                Row::new("MULTI-SIX", Action::Prepare(Setup::Multi(6))).note("Shift+6"),
                Row::new("MULTI-SEVEN", Action::Prepare(Setup::Multi(7))).note("Shift+7"),
                Row::new("MULTI-EIGHT", Action::Prepare(Setup::Multi(8))).note("Shift+8"),
            ],
        },
        Group {
            title: "SCENARIOS",
            rows: &[
                Row::new("WAIT FOR FOURTH", Action::Prepare(Setup::Waiting(4))).note("9"),
                Row::new("WAIT FOR FIFTH", Action::Prepare(Setup::Waiting(5))).note("0"),
                Row::new("WAIT FOR SIX", Action::Prepare(Setup::Waiting(6))).note("Shift+0"),
                Row::new("NO MOVES", Action::Prepare(Setup::Stuck)).note("Shift+9"),
            ],
        },
    ],
];

/// The same in both orientations, so large enough for a phone.
const SCALE: f32 = 1.2;
const ROW: Vec2 = Vec2::new(432.0, 64.0);
const PADDING: f32 = 44.0;
/// The size of the text at the bottom, before scaling.
const QUEUE: f32 = 20.0;
/// How far the rows of a group are below its heading.
const HEADING: f32 = 28.0;
/// Between the rows of a group and the next heading, or the button at the bottom.
const BELOW_GROUP: f32 = 54.0;

fn column_height(groups: &[Group]) -> f32 {
    groups
        .iter()
        .map(|group| HEADING + group.rows.len() as f32 * ROW.y + BELOW_GROUP)
        .sum()
}

/// The size of the dialog.
fn size() -> Vec2 {
    let tallest = COLUMNS
        .into_iter()
        .map(column_height)
        .fold(0.0_f32, f32::max);
    Vec2::new(
        2.0 * ROW.x + GAP + 2.0 * PADDING,
        tallest + ROW.y + 2.0 * PADDING,
    )
}

pub(super) fn area(places: &Places) -> Rect {
    Rect::from_center_size(places.middle, size())
}

fn rows_at(top_left: Vec2, per_column: usize) -> Grid {
    Grid {
        first: top_left + ROW / 2.0,
        size: ROW,
        per_column,
        gap: Vec2::new(GAP, 0.0),
        scale: SCALE,
    }
}

/// Every group with the place of its rows, in a dialog around `middle`.
fn groups(middle: Vec2) -> Vec<(&'static Group, Grid)> {
    let mut placed = Vec::new();
    for (i, column) in COLUMNS.into_iter().enumerate() {
        let mut place = middle - size() / 2.0 + PADDING + Vec2::X * i as f32 * (ROW.x + GAP);
        for group in column {
            place.y += HEADING;
            placed.push((group, rows_at(place, group.rows.len())));
            place.y += group.rows.len() as f32 * ROW.y + BELOW_GROUP;
        }
    }
    placed
}

/// The place of the button that closes the dialog, at the bottom right.
fn close(middle: Vec2) -> Grid {
    rows_at(middle + size() / 2.0 - PADDING - ROW, 1)
}

impl Places {
    /// The middle of the button that prepares `setup`.
    // Only the demo needs it.
    #[cfg_attr(any(not(debug_assertions), target_arch = "wasm32"), allow(dead_code))]
    pub fn debug_button(&self, setup: Setup) -> Option<Vec2> {
        groups(self.middle).into_iter().find_map(|(group, grid)| {
            Some(grid.middle(Row::find(group.rows, Action::Prepare(setup))?))
        })
    }
}

/// Says how to queue several things, or how many there are.
#[derive(Component)]
struct QueueText;

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup)
        .add_systems(Update, count_queue.in_set(Frame::Draw));
}

fn setup(mut commands: Commands) {
    for (on, places) in Places::all() {
        let mut painter = Painter::on_dialog(&mut commands, When::Debug.on(on), SCALE);
        painter.panel(panel::dialog(area(&places)));
        for (group, grid) in groups(places.middle) {
            let left = grid.first - ROW / 2.0 - Vec2::Y * HEADING;
            painter.heading(group.title, left, ROW.x);
            painter.rows(group.rows, &grid);
        }
        let close = close(places.middle);
        let row = Row::new("CLOSE", Action::ToggleDebug).note("Esc");
        painter.rows(&[row], &close);
        let left = close.first - Vec2::X * (1.5 * ROW.x + GAP);
        painter.text_from(left, "", QUEUE, MUTED).insert(QueueText);
    }
}

fn count_queue(game: Res<Game>, mut texts: Query<&mut Text2d, With<QueueText>>) {
    for mut text in &mut texts {
        set_text(
            &mut text,
            match game.queued() {
                0 => "Shift+click to queue several".to_string(),
                n => format!("{n} queued"),
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_setup_has_a_button() {
        let kinds = [
            SpecialKind::Flame,
            SpecialKind::Lightning,
            SpecialKind::Hypercube,
            SpecialKind::Supernova,
        ];
        let setups: Vec<Setup> = (Setup::LINES.map(Setup::Line))
            .chain(Setup::MULTIS.map(Setup::Multi))
            .chain(Setup::WAITS.map(Setup::Waiting))
            .chain(kinds.map(Setup::Special))
            .chain([Setup::Stuck])
            .collect();
        for (_, places) in Places::all() {
            for &setup in &setups {
                assert!(places.debug_button(setup).is_some(), "{setup:?}");
            }
        }
        let buttons: usize = COLUMNS
            .into_iter()
            .flatten()
            .map(|group| group.rows.len())
            .sum();
        assert_eq!(buttons, setups.len());
    }
}
