//! The score, with room for a badge such as the level, the buttons that are always there, and the numbers that
//! follow the game.

use super::{
    Places,
    kit::{
        ACCENT, Filling, INK, LETTER, LINE, NUMBER, NUMBER_BELOW, NUMBER_SPACING, Painter, Row,
        filling, fitting_size, panel, set_text, text, with_commas,
    },
    shown::When,
};
use crate::{
    Frame,
    game::{Action, Game},
    window::layout::z,
};
use bevy::prelude::*;
use std::f32::consts::FRAC_PI_4;

/// The square of a [`Badge`]: its colour, and before scaling, the room around it and the
/// size of its number. Three characters fit, of which a cross is one.
const BADGE: Color = Color::srgba(0.906, 0.898, 0.894, 0.04);
const BADGE_MARGIN: f32 = 16.0;
pub const BADGE_NUMBER: f32 = 52.0;
/// The size of each bar of the cross, relative to that of the number.
const CROSS: Vec2 = Vec2::new(0.5, 0.08);

/// The buttons that are always there.
const BUTTONS: [Row; 2] = [
    Row::new("HINT", Action::Hint).note("Ctrl"),
    Row::new("MENU", Action::OpenMenu).note("Esc"),
];

/// A bar of the cross before the multiplier, as the font has none. With the width of a digit.
#[derive(Component)]
struct Cross(f32);

/// The line that shows how far the hint has recharged.
#[derive(Component)]
struct HintCharge;

#[derive(Component)]
struct ScoreText {
    /// Counts up to the score.
    shown: f32,
    /// The size of the digits, which get smaller if they would be wider than `width`.
    size: f32,
    width: f32,
}

impl ScoreText {
    fn new(size: f32, width: f32) -> Self {
        Self {
            shown: 0.0,
            size,
            width,
        }
    }
}

/// A number of the game that is shown somewhere, and how it is written. Those that only one way to play has are in
/// its file in `modes`.
#[derive(Clone, Copy)]
pub struct Field {
    /// None in a game without it, where it is hidden.
    value: fn(&Game) -> Option<u32>,
    format: fn(u32) -> String,
}

impl Field {
    pub const fn new(value: fn(&Game) -> Option<u32>, format: fn(u32) -> String) -> Self {
        Self { value, format }
    }

    /// What it is written as at this value.
    #[cfg(test)]
    pub fn at(self, value: u32) -> String {
        (self.format)(value)
    }
}

/// The most points that a move has scored.
pub const BEST_MOVE: Field = Field::new(|game| Some(game.stats().best_move), with_commas);

/// What all points are multiplied by. Without the cross, which the font does not have.
pub const MULTIPLIER: Field = Field::new(
    |game| game.visible_sim().multiplier(),
    |multiplier| multiplier.to_string(),
);

/// What is in the lighter square at the end of the strip with the score.
pub struct Badge {
    pub field: Field,
    pub color: Color,
    /// Whether there is a cross before it, as it multiplies.
    pub has_cross: bool,
}

/// Each layout keeps its own last value so new labels always get initialized.
#[derive(Component)]
pub struct StatusLabel {
    field: Field,
    shown: Option<u32>,
}

impl StatusLabel {
    pub fn new(field: Field) -> Self {
        Self { field, shown: None }
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(
        Update,
        (
            show_hint_charge,
            update_score,
            (update_labels, place_crosses).chain(),
        )
            .in_set(Frame::Draw),
    );
}

fn setup(mut commands: Commands) {
    for (on, places) in Places::all() {
        let mut painter = Painter::new(&mut commands, When::InGame.on(on), places.scale);
        // Not for players: it is left out of release builds.
        if cfg!(debug_assertions) {
            let row = Row::new("DEBUG", Action::ToggleDebug).note("G");
            painter.strips(&[row], &places.debug);
        }
        painter.strips(&BUTTONS, &places.buttons);
        // Along the bottom of its strip.
        let mut line = places.buttons.area(0);
        line.min.y = line.max.y - 2.0 * LINE;
        painter
            .spawn_placed(filling(line, z::HUD + 0.5))
            .insert(HintCharge);
    }
}

/// The score, for a way to play that has it in the usual place.
pub fn spawn_score(painter: &mut Painter, places: &Places, badge: Option<Badge>) {
    let area = places.score;
    let (left, mut width) = places.inside(area);
    painter.panel(panel::strip(area));
    if let Some(badge) = badge {
        width -= spawn_badge(painter, area, &badge);
    }
    painter.label("SCORE", left);
    spawn_score_number(painter, left, width);
}

/// The score itself, below a heading that begins at `heading`. It gets smaller if it would be wider than `width`.
pub fn spawn_score_number(painter: &mut Painter, heading: Vec2, width: f32) {
    let below = heading + Vec2::Y * NUMBER_BELOW * painter.scale();
    let score = ScoreText::new(NUMBER * painter.scale(), width);
    painter.text_from(below, "0", NUMBER, INK).insert(score);
}

/// A badge at the right end of the strip `area`. Returns how much of its width that takes.
pub fn spawn_badge(painter: &mut Painter, area: Rect, badge: &Badge) -> f32 {
    let (middle, taken) = spawn_badge_square(painter, area);
    spawn_badge_number(painter, badge, middle, BADGE_NUMBER * painter.scale());
    taken
}

/// The square of a badge without a number in it. Returns its middle, and how much of the width it takes.
pub fn spawn_badge_square(painter: &mut Painter, area: Rect) -> (Vec2, f32) {
    let margin = BADGE_MARGIN * painter.scale();
    let side = area.height() - 2.0 * margin;
    let middle = Vec2::new(area.max.x - margin - side / 2.0, area.center().y);
    painter.spawn(middle, Sprite::from_color(BADGE, Vec2::splat(side)));
    (middle, side + margin)
}

fn spawn_badge_number(painter: &mut Painter, badge: &Badge, mut middle: Vec2, size: f32) {
    let &Badge {
        field,
        color,
        has_cross,
    } = badge;
    let digit = size * (LETTER + NUMBER_SPACING);
    if has_cross {
        // The middle is that of the cross and the digits together.
        middle.x += digit / 2.0;
    }
    let number = (
        StatusLabel::new(field),
        text("", size, NUMBER_SPACING, color),
    );
    let mut label = painter.spawn_above(0.5, middle, number);
    if has_cross {
        for turn in [FRAC_PI_4, -FRAC_PI_4] {
            label.with_child((
                Cross(digit),
                Sprite::from_color(color, CROSS * size),
                Transform::from_rotation(Quat::from_rotation_z(turn)),
            ));
        }
    }
}

/// Each cross is right before the first digit, however many there are.
fn place_crosses(
    labels: Query<(&Text2d, &Children), (With<StatusLabel>, Changed<Text2d>)>,
    mut crosses: Query<(&Cross, &mut Transform)>,
) {
    for (text, children) in &labels {
        for &child in children {
            if let Ok((Cross(digit), mut place)) = crosses.get_mut(child) {
                place.translation.x = -digit * (text.len() + 1) as f32 / 2.0;
            }
        }
    }
}

fn show_hint_charge(game: Res<Game>, mut lines: Query<(&Filling, &mut Sprite), With<HintCharge>>) {
    let charge = game.hint_charge();
    // Gone once it is full.
    let part = if charge < 1.0 { charge } else { 0.0 };
    for (line, mut sprite) in &mut lines {
        line.fill(&mut sprite, part, ACCENT);
    }
}

fn update_score(
    game: Res<Game>,
    time: Res<Time>,
    mut was_replaying: Local<bool>,
    mut scores: Query<(&mut Text2d, &mut TextFont, &mut ScoreText)>,
) {
    let target = game.score() as f32;
    // Nothing is scored by going to a replay or back, so that is not counted up.
    let is_cut = std::mem::replace(&mut *was_replaying, game.is_replaying()) != game.is_replaying();
    for (mut text, mut font, mut score) in &mut scores {
        if score.shown == target {
            continue;
        }
        // Count up to the new score, but drop to zero at once for a new game.
        let step = (target - score.shown) * (time.delta_secs() * 8.0).min(1.0);
        score.shown = if is_cut || target - score.shown < 1.0 {
            target
        } else {
            score.shown + step.max(0.5)
        };
        let content = with_commas(score.shown as u32);
        let size = FontSize::Px(fitting_size(content.len(), score.size, score.width));
        if font.font_size != size {
            font.font_size = size;
        }
        set_text(&mut text, content);
    }
}

fn update_labels(game: Res<Game>, mut labels: Query<(&mut StatusLabel, &mut Text2d)>) {
    for (mut label, mut text) in &mut labels {
        // Inactive fields are hidden by the layout.
        let Some(value) = (label.field.value)(&game) else {
            continue;
        };
        if label.shown == Some(value) {
            continue;
        }
        label.shown = Some(value);
        set_text(&mut text, (label.field.format)(value));
    }
}

#[cfg(test)]
mod tests {
    use crate::ui::{
        meter::{BONUS, CLOCK},
        modes::{alchemy, classic, poker},
        status::BEST_MOVE,
    };

    #[test]
    fn status_values() {
        assert_eq!(CLOCK.at(60), "1:00");
        assert_eq!(CLOCK.at(9), "0:09");
        assert_eq!(BONUS.at(0), "");
        assert_eq!(BONUS.at(100), "SPEED BONUS +100");
        assert_eq!(classic::LEVEL.at(12), "12");
        assert_eq!(BEST_MOVE.at(12_500), "12,500");
        assert_eq!(alchemy::BEST_MULTIPLIER.at(3), "x3");
        assert_eq!(poker::BEST_HAND.at(0), "Pair");
    }
}
