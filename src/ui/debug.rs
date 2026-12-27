//! The dialog of debug mode, where one chooses what to prepare. To add something, add a row to a group,
//! or a group to a column: the dialog grows to fit.

use super::{
    Places, Shown, When, panel,
    places::{GAP, Grid},
    widgets::{MUTED, set_text, spawn_heading, spawn_rows, text},
};
use crate::{
    Frame,
    game::{Action, Game},
    sim::{Setup, SpecialKind},
    window::layout::{Orientation, at, z},
};
use bevy::{prelude::*, sprite::Anchor};

struct Group {
    title: &'static str,
    /// Each with its key, see `setup_for` in `game/controls.rs`.
    rows: &'static [(&'static str, &'static str, Action)],
}

/// What there is to choose from, in two columns.
const COLUMNS: [&[Group]; 2] = [
    &[
        Group {
            title: "MATCHES IN A LINE",
            rows: &[
                ("FOUR", "4", Action::Prepare(Setup::Line(4))),
                ("FIVE", "5", Action::Prepare(Setup::Line(5))),
                ("SIX", "6", Action::Prepare(Setup::Line(6))),
                ("SEVEN", "7", Action::Prepare(Setup::Line(7))),
                ("EIGHT", "8", Action::Prepare(Setup::Line(8))),
            ],
        },
        Group {
            title: "SPECIAL GEMS",
            rows: &[
                (
                    "FLAME",
                    "1",
                    Action::Prepare(Setup::Special(SpecialKind::Flame)),
                ),
                (
                    "LIGHTNING",
                    "2",
                    Action::Prepare(Setup::Special(SpecialKind::Lightning)),
                ),
                (
                    "HYPERCUBE",
                    "3",
                    Action::Prepare(Setup::Special(SpecialKind::Hypercube)),
                ),
                (
                    "SUPERNOVA",
                    "Shift+1",
                    Action::Prepare(Setup::Special(SpecialKind::Supernova)),
                ),
            ],
        },
    ],
    &[
        Group {
            title: "MATCHES IN L, T, +",
            rows: &[
                ("MULTI-THREE", "Shift+3", Action::Prepare(Setup::Multi(3))),
                ("MULTI-FOUR", "Shift+4", Action::Prepare(Setup::Multi(4))),
                ("MULTI-FIVE", "Shift+5", Action::Prepare(Setup::Multi(5))),
                ("MULTI-SIX", "Shift+6", Action::Prepare(Setup::Multi(6))),
                ("MULTI-SEVEN", "Shift+7", Action::Prepare(Setup::Multi(7))),
                ("MULTI-EIGHT", "Shift+8", Action::Prepare(Setup::Multi(8))),
            ],
        },
        Group {
            title: "SCENARIOS",
            rows: &[
                ("WAIT FOR FOURTH", "9", Action::Prepare(Setup::Waiting(4))),
                ("WAIT FOR FIFTH", "0", Action::Prepare(Setup::Waiting(5))),
                (
                    "WAIT FOR SIX",
                    "Shift+0",
                    Action::Prepare(Setup::Waiting(6)),
                ),
                ("NO MOVES", "Shift+9", Action::Prepare(Setup::Stuck)),
            ],
        },
    ],
];

/// The same in both orientations, so large enough for a phone.
const SCALE: f32 = 1.2;
const ROW: Vec2 = Vec2::new(432.0, 64.0);
const PADDING: f32 = 44.0;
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
            let is_it = |row: &(&str, &str, Action)| row.2 == Action::Prepare(setup);
            Some(grid.middle(group.rows.iter().position(is_it)?))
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
    for on in Orientation::ALL {
        spawn(&mut commands, When::Debug.on(on), &Places::of(on));
    }
}

fn spawn(commands: &mut Commands, shown: Shown, places: &Places) {
    commands.spawn((shown, panel::dialog(area(places))));
    let z = z::DIALOG + 2.0;
    for (group, grid) in groups(places.middle) {
        let left = grid.first - ROW / 2.0 - Vec2::Y * HEADING;
        spawn_heading(commands, shown, group.title, left, ROW.x, SCALE, z);
        spawn_rows(commands, shown, group.rows, &grid, z);
    }
    let close = close(places.middle);
    let row = [("CLOSE", "Esc", Action::ToggleDebug)];
    spawn_rows(commands, shown, &row, &close, z);
    let left = close.first - Vec2::X * (1.5 * ROW.x + GAP);
    commands.spawn((
        shown,
        QueueText,
        text("", 20.0 * SCALE, 0.02, MUTED),
        Anchor::CENTER_LEFT,
        at(left, z),
    ));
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
        for on in Orientation::ALL {
            for &setup in &setups {
                assert!(Places::of(on).debug_button(setup).is_some(), "{setup:?}");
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
