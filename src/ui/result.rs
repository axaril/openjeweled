//! The result of a game: its score, what it has seen, and the best scores of its kind. The last two are
//! sections below headings, of which a click unfolds one and folds the other.
//!
//! Everything is spawned where it is with both sections folded, and [`Unfolding`] says how far each [`Piece`]
//! is from there. The dialog grows up and down alike, so that it stays in the middle of the view.

use super::{
    NUMBER_BELOW, Places, When,
    intro::LONGEST_FRAME,
    panel::{self, Panel},
    places::{Dialog, WIDE_DIALOG},
    status::{Field, ScoreText, StatusLabel, with_commas},
    widgets::{
        ACCENT, Button, INK, MUTED, NUMBER, Note, number, rule, set_text, spawn_heading, spawn_row,
        text,
    },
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
/// How long a section takes to unfold and to fold, in seconds.
const UNFOLD: f32 = 0.3;

const SECTIONS: [Section; 2] = [Section::Statistics, Section::Leaderboard];

/// What moves as one while the sections unfold and fold.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Piece {
    /// Stays in the middle, but grows.
    Panel,
    /// All down to the heading of the statistics.
    Top,
    /// The heading of the leaderboard.
    Middle,
    /// The buttons below it.
    Bottom,
    /// The rule below an unfolded section. Without it, it would be on top of the one above.
    End(Section),
    /// The lines of a section, which its end uncovers.
    Lines(Section),
    /// The line of the statistics that only this way to play has.
    Only(Variant),
}

/// How high the sections are at this moment, before scaling.
#[derive(Resource, Clone, Copy, PartialEq, Default, Debug)]
pub(super) struct Unfolding {
    /// How far each of [`SECTIONS`] is unfolded, from 0 to 1, at a steady pace.
    progress: [f32; 2],
    heights: [f32; 2],
}

impl Unfolding {
    /// With this unfolded, and nothing on its way.
    fn at_rest(unfolded: Option<Section>, variant: Variant) -> Self {
        let mut unfolding = Self::default();
        unfolding.advance(unfolded, variant, 1.0);
        unfolding
    }

    /// Go on towards this being unfolded, by such a part of the whole way.
    fn advance(&mut self, unfolded: Option<Section>, variant: Variant, part: f32) {
        for (i, section) in SECTIONS.into_iter().enumerate() {
            let change = if unfolded == Some(section) {
                part
            } else {
                -part
            };
            let progress = (self.progress[i] + change).clamp(0.0, 1.0);
            self.progress[i] = progress;
            // The same both ways, so that one section makes room for the other evenly.
            let eased = progress * progress * (3.0 - 2.0 * progress);
            self.heights[i] = eased * height(section, variant);
        }
    }

    fn height(&self, section: Section) -> f32 {
        self.heights[section as usize]
    }

    /// How far down something is from its place, before scaling.
    fn shift(&self, piece: Piece) -> f32 {
        let above = self.height(Section::Statistics);
        let half = (above + self.height(Section::Leaderboard)) / 2.0;
        match piece {
            Piece::Panel => 0.0,
            Piece::Top | Piece::Lines(Section::Statistics) | Piece::Only(_) => -half,
            Piece::Middle
            | Piece::End(Section::Statistics)
            | Piece::Lines(Section::Leaderboard) => above - half,
            Piece::Bottom | Piece::End(Section::Leaderboard) => half,
        }
    }

    /// The same for anything on screen, in design space.
    pub(super) fn drop(&self, when: When, on: Orientation) -> f32 {
        match when {
            When::Result { piece, .. } => self.shift(piece) * Places::of(on).scale,
            _ => 0.0,
        }
    }

    /// Whether there is anything to see of a piece.
    pub(super) fn shows(&self, piece: Piece, variant: Variant) -> bool {
        match piece {
            Piece::Panel | Piece::Top | Piece::Middle | Piece::Bottom => true,
            Piece::End(section) | Piece::Lines(section) => self.height(section) > 0.0,
            Piece::Only(only) => only == variant && self.height(Section::Statistics) > 0.0,
        }
    }

    /// How much is seen of a line, from 0 to 1. It fades in as the end of the section passes its text.
    fn opacity(&self, section: Section, index: usize) -> f32 {
        let below_text = (index + 1) as f32 * LINE;
        ((self.height(section) - below_text) / (2.0 * MARGIN)).clamp(0.0, 1.0)
    }
}

/// The height of a section that is unfolded, before scaling.
fn height(section: Section, variant: Variant) -> f32 {
    let lines = match section {
        Section::Statistics => statistics(variant).len(),
        Section::Leaderboard => PLACES,
    };
    lines as f32 * LINE + 2.0 * MARGIN
}

type Row = (&'static str, &'static str, Action);

/// The headings of the sections.
const HEADINGS: [Row; 2] = [
    ("STATISTICS", "", Action::Unfold(Section::Statistics)),
    ("LEADERBOARD", "", Action::Unfold(Section::Leaderboard)),
];

/// All buttons, the headings included.
fn rows(has_replay: bool) -> Vec<Row> {
    let mut rows = HEADINGS.to_vec();
    if has_replay {
        rows.push(("WATCH BEST MOVE", "R", Action::Replay));
    }
    rows.extend([
        ("PLAY AGAIN", "Enter", Action::NewGame),
        ("MAIN MENU", "Esc", Action::MainMenu),
    ]);
    rows
}

/// What the button in this place belongs to.
fn piece_of_row(i: usize) -> Piece {
    match i {
        0 => Piece::Top,
        1 => Piece::Middle,
        _ => Piece::Bottom,
    }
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

impl Places {
    /// Where everything is with both sections folded.
    fn result(&self, has_replay: bool) -> Dialog {
        let mut dialog = self.dialog(WIDE_DIALOG, rows(has_replay).len());
        let more = SCORE * self.scale / 2.0;
        dialog.area.min.y -= more;
        dialog.area.max.y += more;
        dialog.heading.y -= more;
        dialog.buttons.first.y += more;
        dialog
    }

    /// The panel of the result, with this unfolded.
    #[cfg(test)]
    pub(super) fn result_area(
        &self,
        has_replay: bool,
        unfolded: Option<Section>,
        variant: Variant,
    ) -> Rect {
        let mut area = self.result(has_replay).area;
        let more = Unfolding::at_rest(unfolded, variant).shift(Piece::Bottom) * self.scale;
        area.min.y -= more;
        area.max.y += more;
        area
    }

    /// The middle of a button of the result, with this unfolded.
    // Only the demo needs it.
    #[cfg_attr(any(not(debug_assertions), target_arch = "wasm32"), allow(dead_code))]
    pub fn result_button(
        &self,
        has_replay: bool,
        unfolded: Option<Section>,
        variant: Variant,
        action: Action,
    ) -> Option<Vec2> {
        let i = rows(has_replay).iter().position(|row| row.2 == action)?;
        let shift = Unfolding::at_rest(unfolded, variant).shift(piece_of_row(i));
        Some(self.result(has_replay).buttons.middle(i) + Vec2::Y * shift * self.scale)
    }
}

/// A text on a line of a section.
#[derive(Component)]
struct LineText {
    section: Section,
    index: usize,
    color: Color,
}

/// The score in a place of the leaderboard, from 0.
#[derive(Component)]
struct PlaceScore(usize);

pub fn plugin(app: &mut App) {
    app.init_resource::<Unfolding>()
        .add_systems(Startup, setup)
        .add_systems(
            Update,
            (show_leaderboard, mark_headings, uncover_lines.after(unfold))
                .run_if(|game: Res<Game>| game.is_over())
                .in_set(Frame::Draw),
        );
}

fn setup(mut commands: Commands) {
    for on in Orientation::ALL {
        for has_replay in [false, true] {
            spawn(&mut commands, on, has_replay);
        }
    }
}

fn spawn(commands: &mut Commands, on: Orientation, has_replay: bool) {
    let places = Places::of(on);
    let shown = |piece| When::Result { piece, has_replay }.on(on);
    let dialog = places.result(has_replay);
    let (heading, scale) = (dialog.heading, places.scale);
    let grid = &dialog.buttons;
    let (size, width) = (grid.size, grid.size.x);
    let z = z::DIALOG + 2.0;

    commands.spawn((shown(Piece::Panel), panel::dialog(dialog.area)));
    let top = shown(Piece::Top);
    spawn_heading(commands, top, "FINAL SCORE", heading, width, scale, z);
    let number_size = NUMBER * scale;
    let below = heading + Vec2::Y * NUMBER_BELOW * scale;
    commands.spawn((
        top,
        ScoreText::new(number_size, width),
        number("0", number_size, at(below, z)),
    ));

    let half = Vec2::Y * size.y / 2.0;
    commands.spawn((top, rule(grid.middle(0) - half, width, z)));
    for (i, row) in rows(has_replay).into_iter().enumerate() {
        spawn_row(commands, shown(piece_of_row(i)), row, grid, i, z);
    }

    // What shows the values, and what each of them is.
    let (mut values, mut scores) = (Vec::new(), Vec::new());
    for (i, section) in SECTIONS.into_iter().enumerate() {
        let start = grid.middle(i) + half;
        commands.spawn((shown(Piece::End(section)), rule(start, width, z)));
        let lines = Piece::Lines(section);
        let mut spawn_line = |piece, index: usize, name: &str| {
            let y = (MARGIN + (index as f32 + 0.5) * LINE) * scale;
            let left = start + Vec2::new(-width / 2.0, y);
            let line = |content, color| {
                let place = LineText {
                    section,
                    index,
                    color,
                };
                (
                    shown(piece),
                    place,
                    text(content, TEXT * scale, 0.02, color),
                )
            };
            commands.spawn((line(name, MUTED), Anchor::CENTER_LEFT, at(left, z)));
            let right = at(left + Vec2::X * width, z);
            commands
                .spawn((line("", INK), Anchor::CENTER_RIGHT, right))
                .id()
        };
        match section {
            Section::Statistics => {
                // Those that all have come first.
                let shared = statistics(Variant::Blitz);
                for variant in Variant::ALL {
                    let is_first = variant == Variant::ALL[0];
                    for (index, (name, field)) in statistics(variant).into_iter().enumerate() {
                        let piece = if index >= shared.len() {
                            Piece::Only(variant)
                        } else if is_first {
                            lines
                        } else {
                            continue;
                        };
                        let value = spawn_line(piece, index, name);
                        values.push((value, field));
                    }
                }
            }
            Section::Leaderboard => {
                for index in 0..PLACES {
                    let value = spawn_line(lines, index, &(index + 1).to_string());
                    scores.push((value, index));
                }
            }
        }
    }
    for (value, field) in values {
        commands.entity(value).insert(StatusLabel::new(field));
    }
    for (value, index) in scores {
        commands.entity(value).insert(PlaceScore(index));
    }
}

/// Move the sections on towards what is to be unfolded. A new result begins at rest.
pub(super) fn unfold(game: Res<Game>, time: Res<Time<Real>>, mut unfolding: ResMut<Unfolding>) {
    let part = if game.is_over() {
        time.delta_secs().min(LONGEST_FRAME) / UNFOLD
    } else {
        1.0
    };
    let mut next = *unfolding;
    next.advance(game.unfolded(), game.variant(), part);
    unfolding.set_if_neq(next);
}

/// Have the panel hold all that is unfolded.
pub(super) fn stretch(unfolding: Res<Unfolding>, mut panels: Query<(&super::Shown, &mut Panel)>) {
    for (shown, mut panel) in &mut panels {
        if let When::Result { .. } = shown.when {
            let more = 2.0 * unfolding.shift(Piece::Bottom) * Places::of(shown.on).scale;
            panel.stretch(more);
        }
    }
}

/// Lines show up as the section unfolds over them. That of this game stands out in the leaderboard.
fn uncover_lines(
    unfolding: Res<Unfolding>,
    leaderboard: Res<Leaderboard>,
    mut lines: Query<(&LineText, &mut TextColor)>,
) {
    for (line, mut color) in &mut lines {
        let is_latest =
            line.section == Section::Leaderboard && leaderboard.latest() == Some(line.index);
        let usual = if is_latest { ACCENT } else { line.color };
        let opacity = unfolding.opacity(line.section, line.index);
        color.set_if_neq(TextColor(usual.with_alpha(opacity)));
    }
}

/// The scores of the same way to play.
fn show_leaderboard(
    game: Res<Game>,
    leaderboard: Res<Leaderboard>,
    mut places: Query<(&PlaceScore, &mut Text2d)>,
) {
    for (&PlaceScore(index), mut text) in &mut places {
        let score = leaderboard.score(game.variant(), index);
        set_text(&mut text, score.map_or("-".to_string(), with_commas));
    }
}

/// Beside each heading, show whether a click unfolds or folds the section.
fn mark_headings(
    game: Res<Game>,
    buttons: Query<(&Button, &Children)>,
    mut notes: Query<&mut Text2d, With<Note>>,
) {
    for (button, children) in &buttons {
        let Action::Unfold(section) = button.action() else {
            continue;
        };
        let is_open = game.unfolded() == Some(section);
        for &child in children {
            if let Ok(mut note) = notes.get_mut(child) {
                set_text(&mut note, if is_open { "-" } else { "+" }.to_string());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STATES: [Option<Section>; 3] =
        [None, Some(Section::Statistics), Some(Section::Leaderboard)];

    #[test]
    fn the_result_is_in_the_middle_and_fits_on_the_screen() {
        for on in Orientation::ALL {
            let places = Places::of(on);
            for (unfolded, variant) in
                (STATES.into_iter()).flat_map(|state| Variant::ALL.map(|variant| (state, variant)))
            {
                for has_replay in [false, true] {
                    let area = places.result_area(has_replay, unfolded, variant);
                    assert!((area.center() - places.middle).length() < 0.01);
                    assert!(on.view().contains(area.min) && on.view().contains(area.max));
                    let button =
                        |action| places.result_button(has_replay, unfolded, variant, action);
                    assert!(area.contains(button(Action::MainMenu).unwrap()));
                    assert_eq!(button(Action::Replay).is_some(), has_replay);
                }
            }
        }
    }

    /// Also if the player changes their mind halfway.
    #[test]
    fn sections_unfold_smoothly_and_nothing_overlaps() {
        let variant = Variant::Classic;
        let mut unfolding = Unfolding::at_rest(None, variant);
        let part = 1.0 / 60.0 / UNFOLD;
        for (unfolded, frames) in [
            (Some(Section::Statistics), 30),
            (Some(Section::Leaderboard), 9),
            (Some(Section::Statistics), 5),
            (Some(Section::Leaderboard), 30),
            (None, 30),
        ] {
            for _ in 0..frames {
                let before = unfolding;
                unfolding.advance(unfolded, variant, part);
                for piece in [Piece::Top, Piece::Middle, Piece::Bottom] {
                    let moved = unfolding.shift(piece) - before.shift(piece);
                    assert!(moved.abs() < 60.0, "{piece:?} jumps by {moved}");
                }
                let gap = |above, below| unfolding.shift(below) - unfolding.shift(above);
                let statistics = unfolding.height(Section::Statistics);
                let leaderboard = unfolding.height(Section::Leaderboard);
                assert!((gap(Piece::Top, Piece::Middle) - statistics).abs() < 0.01);
                assert!((gap(Piece::Middle, Piece::Bottom) - leaderboard).abs() < 0.01);
            }
            if frames == 30 {
                assert_eq!(unfolding, Unfolding::at_rest(unfolded, variant));
            }
        }
    }

    #[test]
    fn a_line_is_seen_only_once_it_is_uncovered() {
        let variant = Variant::Alchemy;
        for section in SECTIONS {
            let count = ((height(section, variant) - 2.0 * MARGIN) / LINE) as usize;
            let open = Unfolding::at_rest(Some(section), variant);
            let folded = Unfolding::at_rest(None, variant);
            for index in 0..count {
                assert_eq!(open.opacity(section, index), 1.0);
                assert_eq!(folded.opacity(section, index), 0.0);
            }
        }
    }
}
