//! The result of a game: its score, what it has seen, and the best scores of its kind. The last two are
//! the sections of an [`Accordion`].

use super::{
    Places,
    kit::{
        ACCENT, INK, MUTED, NOTE, Notes, Painter, Row,
        accordion::{Accordion, Member, Piece, Uncovered, Unfolds},
        panel, set_text, with_commas,
    },
    places::{Dialog, WIDE_DIALOG},
    shown::When,
    status::{Field, StatusLabel, spawn_score_number},
};
use crate::{
    Frame,
    game::{Action, Game, Leaderboard, PLACES, Section},
    sim::{SpecialKind, Variant},
    window::layout::Orientation,
};
use bevy::prelude::*;

/// The room for the score between the heading and the first button, before scaling.
const SCORE: f32 = 84.0;
/// The height of a line of a section, and the room above and below them all, before scaling.
const LINE: f32 = 40.0;
const MARGIN: f32 = 12.0;

/// From the top.
const SECTIONS: [Section; 2] = [Section::Statistics, Section::Leaderboard];

/// The height of a section that is unfolded, before scaling.
fn height(section: Section, variant: Variant) -> f32 {
    let lines = match section {
        Section::Statistics => statistics(variant).len(),
        Section::Leaderboard => PLACES,
    };
    lines as f32 * LINE + 2.0 * MARGIN
}

/// Have the accordion unfold this, for a game of this kind.
fn set_up(accordion: &mut Accordion, unfolded: Option<Section>, variant: Variant) {
    for (i, section) in SECTIONS.into_iter().enumerate() {
        accordion.set_height(i, height(section, variant));
    }
    accordion.open(SECTIONS.into_iter().position(|it| unfolded == Some(it)));
}

/// All buttons. The first are the headings of [`SECTIONS`].
fn rows(has_replay: bool) -> Vec<Row> {
    let mut rows = vec![
        Row::new("STATISTICS", Action::Unfold(Section::Statistics)),
        Row::new("LEADERBOARD", Action::Unfold(Section::Leaderboard)),
    ];
    if has_replay {
        rows.push(Row::new("WATCH BEST MOVE", Action::Replay).note("R"));
    }
    rows.extend([
        Row::new("PLAY AGAIN", Action::NewGame).note("Enter"),
        Row::new("MAIN MENU", Action::MainMenu).note("Esc"),
    ]);
    rows
}

/// What the button in this place belongs to.
fn piece_of_row(i: usize) -> Piece {
    if i < SECTIONS.len() {
        Piece::Head(i)
    } else {
        Piece::Foot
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
    ];
    if variant != Variant::Poker {
        lines.push(("BEST MOVE", Field::BestMove));
    }
    match variant {
        Variant::Classic => lines.push(("BEST LEVEL", Field::Level)),
        Variant::Poker => lines.extend([
            ("HANDS PLAYED", Field::Hands),
            ("BEST HAND", Field::BestHand),
            ("SKULLS BUSTED", Field::Busted),
            ("COINS FLIPPED", Field::Flips),
        ]),
        Variant::Blitz => {}
        Variant::Alchemy => lines.push(("BEST MULTIPLIER", Field::BestMultiplier)),
    }
    lines
}

impl Places {
    /// Where everything is with both sections folded.
    fn result(&self, has_replay: bool) -> Dialog {
        self.dialog(WIDE_DIALOG, rows(has_replay).len())
            .with_room(SCORE * self.scale)
    }

    /// How the sections are once this is unfolded.
    // Only the demo needs it, and the tests, as those below.
    #[cfg_attr(any(not(debug_assertions), target_arch = "wasm32"), allow(dead_code))]
    fn unfolded(&self, unfolded: Option<Section>, variant: Variant) -> Accordion {
        let mut accordion = Accordion::new(SECTIONS.len(), self.scale);
        set_up(&mut accordion, unfolded, variant);
        accordion.settle();
        accordion
    }

    /// The panel of the result, with this unfolded.
    #[cfg(test)]
    pub(super) fn result_area(
        &self,
        has_replay: bool,
        unfolded: Option<Section>,
        variant: Variant,
    ) -> Rect {
        let room = self.unfolded(unfolded, variant).room();
        self.result(has_replay).with_room(room).area
    }

    /// The middle of a button of the result, with this unfolded.
    #[cfg_attr(any(not(debug_assertions), target_arch = "wasm32"), allow(dead_code))]
    pub fn result_button(
        &self,
        has_replay: bool,
        unfolded: Option<Section>,
        variant: Variant,
        action: Action,
    ) -> Option<Vec2> {
        let i = Row::find(&rows(has_replay), action)?;
        let down = self.unfolded(unfolded, variant).down(piece_of_row(i));
        Some(self.result(has_replay).buttons.middle(i) + Vec2::Y * down)
    }
}

/// A text of the leaderboard in this place, from 0, and its colour unless it is that of this game.
#[derive(Component)]
struct Place {
    index: usize,
    usual: Color,
}

/// The score in such a place.
#[derive(Component)]
struct PlaceScore(usize);

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(
        Update,
        (
            unfold,
            (mark_headings, highlight_latest, show_scores).run_if(|game: Res<Game>| game.is_over()),
        )
            .before(Unfolds)
            .in_set(Frame::Draw),
    );
}

fn setup(mut commands: Commands) {
    for (on, places) in Places::all() {
        for has_replay in [false, true] {
            spawn(&mut commands, on, &places, has_replay);
        }
    }
}

fn spawn(commands: &mut Commands, on: Orientation, places: &Places, has_replay: bool) {
    let shown = |only| When::Result { has_replay, only }.on(on);
    let dialog = places.result(has_replay);
    let grid = &dialog.buttons;
    let width = grid.size.x;
    let mut painter = Painter::on_dialog(commands, shown(None), places.scale);
    let of = painter
        .panel(panel::dialog(dialog.area))
        .insert(Accordion::new(SECTIONS.len(), places.scale))
        .id();
    let member = |piece| Some(Member { of, piece });

    painter.member = member(Piece::Head(0));
    painter.heading("FINAL SCORE", dialog.heading, width);
    spawn_score_number(&mut painter, dialog.heading, width);
    painter.rule(grid.top(0), width);
    for (i, row) in rows(has_replay).into_iter().enumerate() {
        painter.member = member(piece_of_row(i));
        painter.row(row, grid, i);
    }

    for (i, section) in SECTIONS.into_iter().enumerate() {
        painter.member = member(Piece::End(i));
        painter.rule(grid.bottom(i), width);
        painter.member = member(Piece::Body(i));
        let lines = Lines {
            start: grid.bottom(i) - Vec2::X * width / 2.0,
            width,
        };
        match section {
            Section::Statistics => {
                // The lines that all have come first, and then those that only one has.
                let mut shared = statistics(Variant::Blitz);
                shared.retain(|&(name, _)| {
                    let has_it = |variant| statistics(variant).iter().any(|line| line.0 == name);
                    Variant::ALL.into_iter().all(has_it)
                });
                for (i, &(name, field)) in shared.iter().enumerate() {
                    lines.spawn(&mut painter, i, name, (), StatusLabel::new(field));
                }
                for variant in Variant::ALL {
                    painter.shown = shown(Some(variant));
                    let all = statistics(variant).into_iter().enumerate();
                    for (i, (name, field)) in all.skip(shared.len()) {
                        lines.spawn(&mut painter, i, name, (), StatusLabel::new(field));
                    }
                }
                painter.shown = shown(None);
            }
            Section::Leaderboard => {
                for index in 0..PLACES {
                    let name = (index + 1).to_string();
                    let place = |usual| Place { index, usual };
                    let score = (place(INK), PlaceScore(index));
                    lines.spawn(&mut painter, index, &name, place(MUTED), score);
                }
            }
        }
    }
}

/// Where the lines of a section are: its top left corner and its width.
struct Lines {
    start: Vec2,
    width: f32,
}

impl Lines {
    /// Spawn a name and a value that is still to be filled in, each with something to know it by.
    fn spawn(
        &self,
        painter: &mut Painter,
        i: usize,
        name: &str,
        on_name: impl Bundle,
        on_value: impl Bundle,
    ) {
        let left = self.start + Vec2::Y * (MARGIN + (i as f32 + 0.5) * LINE) * painter.scale();
        let uncovered = |color| Uncovered {
            from: (i + 1) as f32 * LINE,
            over: 2.0 * MARGIN,
            color,
        };
        painter
            .text_from(left, name, NOTE, MUTED)
            .insert((uncovered(MUTED), on_name));
        painter
            .text_to(left + Vec2::X * self.width, "", NOTE, INK)
            .insert((uncovered(INK), on_value));
    }
}

/// Follow what is to be unfolded. A new result begins with that at rest.
fn unfold(game: Res<Game>, mut accordions: Query<&mut Accordion>) {
    for mut accordion in &mut accordions {
        let mut next = accordion.clone();
        set_up(&mut next, game.unfolded(), game.variant());
        if !game.is_over() {
            next.settle();
        }
        accordion.set_if_neq(next);
    }
}

/// Beside each heading, show whether a click unfolds or folds the section.
fn mark_headings(game: Res<Game>, mut notes: Notes) {
    notes.show(|action| match action {
        Action::Unfold(section) if game.unfolded() == Some(section) => Some("-".to_string()),
        Action::Unfold(_) => Some("+".to_string()),
        _ => None,
    });
}

/// The scores of the same way to play.
fn show_scores(
    game: Res<Game>,
    leaderboard: Res<Leaderboard>,
    mut scores: Query<(&PlaceScore, &mut Text2d)>,
) {
    for (&PlaceScore(index), mut text) in &mut scores {
        let score = leaderboard.score(game.variant(), index);
        set_text(&mut text, score.map_or("-".to_string(), with_commas));
    }
}

/// The score of this game stands out.
fn highlight_latest(leaderboard: Res<Leaderboard>, mut texts: Query<(&Place, &mut Uncovered)>) {
    for (place, mut text) in &mut texts {
        let is_latest = leaderboard.latest() == Some(place.index);
        let color = if is_latest { ACCENT } else { place.usual };
        if text.color != color {
            text.color = color;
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
        for (on, places) in Places::all() {
            for (unfolded, variant) in
                (STATES.into_iter()).flat_map(|state| Variant::ALL.map(|variant| (state, variant)))
            {
                for has_replay in [false, true] {
                    let area = places.result_area(has_replay, unfolded, variant);
                    assert!((area.center() - places.middle).length() < 0.01);
                    assert!(on.view(0.0).contains(area.min) && on.view(0.0).contains(area.max));
                    let button =
                        |action| places.result_button(has_replay, unfolded, variant, action);
                    assert!(area.contains(button(Action::MainMenu).unwrap()));
                    assert_eq!(button(Action::Replay).is_some(), has_replay);
                }
            }
        }
    }
}
