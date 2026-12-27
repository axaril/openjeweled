//! The score, the level or the multiplier, and the buttons that are always there.

use super::{
    NUMBER_BELOW, Places, Shown, When, panel,
    widgets::{
        ACCENT, Filling, INK, LETTER, LINE, NUMBER, NUMBER_SPACING, filling, fitting_size, number,
        set_text, spawn_label, spawn_strips, text,
    },
};
use crate::{
    Frame,
    game::{Action, Game},
    graphics::effects::GOLDEN,
    sim::SpecialKind,
    window::layout::{Orientation, at, z},
};
use bevy::prelude::*;
use std::f32::consts::FRAC_PI_4;

/// The square with the level or the multiplier: its colour, and before scaling, the room around it and the
/// size of its number. Three characters fit, of which a cross is one.
const BADGE: Color = Color::srgba(0.906, 0.898, 0.894, 0.04);
const BADGE_MARGIN: f32 = 16.0;
const BADGE_NUMBER: f32 = 52.0;
/// The size of each bar of the cross, relative to that of the number.
const CROSS: Vec2 = Vec2::new(0.5, 0.08);

/// A bar of the cross before the multiplier, as the font has none. With the width of a digit.
#[derive(Component)]
struct Cross(f32);

/// The line that shows how far the hint has recharged.
#[derive(Component)]
struct HintCharge;

#[derive(Component)]
pub struct ScoreText {
    /// Counts up to the score.
    shown: f32,
    /// The size of the digits, which get smaller if they would be wider than `width`.
    size: f32,
    width: f32,
}

impl ScoreText {
    pub fn new(size: f32, width: f32) -> Self {
        Self {
            shown: 0.0,
            size,
            width,
        }
    }
}

#[derive(Clone, Copy)]
pub enum Field {
    Level,
    Clock,
    Bonus,
    Multiplier,
    /// The rest are for the result.
    Detonated(SpecialKind),
    BestMove,
    BestMultiplier,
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

impl Field {
    fn value(self, game: &Game) -> Option<u32> {
        match self {
            Self::Level => game.level(),
            Self::Clock => game.seconds_left(),
            Self::Bonus => Some(game.visible_sim().speed_bonus()),
            Self::Multiplier => game.visible_sim().multiplier(),
            Self::Detonated(kind) => Some(game.stats().detonated(kind)),
            Self::BestMove => Some(game.stats().best_move),
            Self::BestMultiplier => game.multiplier(),
        }
    }

    fn format(self, value: u32) -> String {
        match self {
            Self::Level => value.to_string(),
            Self::Clock => format!("{}:{:02}", value / 60, value % 60),
            Self::Bonus if value == 0 => String::new(),
            Self::Bonus => format!("SPEED BONUS +{value}"),
            Self::Multiplier => value.to_string(),
            Self::Detonated(_) | Self::BestMove => with_commas(value),
            Self::BestMultiplier => format!("x{value}"),
        }
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        (
            show_hint_charge,
            update_score,
            (update_labels, place_crosses).chain(),
        )
            .in_set(Frame::Draw),
    );
}

/// The score, the level or the multiplier, and the buttons that are always there.
pub fn spawn_status(commands: &mut Commands, on: Orientation, places: &Places) {
    let shown = When::InGame.on(on);
    let level = Some((Field::Level, INK));
    let multiplier = Some((Field::Multiplier, GOLDEN));
    for (when, badge) in [
        (When::Leveled, level),
        (When::Multiplied, multiplier),
        (When::Timed, None),
    ] {
        spawn_score(commands, when.on(on), places, badge);
    }

    let rows = [
        ("HINT", "Ctrl", Action::Hint),
        ("MENU", "Esc", Action::OpenMenu),
    ];
    // Not for players: it is left out of release builds.
    if cfg!(debug_assertions) {
        let row = [("DEBUG", "G", Action::ToggleDebug)];
        spawn_strips(commands, shown, &row, &places.debug);
    }
    spawn_strips(commands, shown, &rows, &places.buttons);
    // Along the bottom of its strip.
    let mut line = places.buttons.area(0);
    line.min.y = line.max.y - 2.0 * LINE;
    commands.spawn((shown, HintCharge, filling(line, z::HUD + 0.5)));
}

/// The score, with the level or the multiplier in a lighter square at the end of its strip.
fn spawn_score(
    commands: &mut Commands,
    shown: Shown,
    places: &Places,
    badge: Option<(Field, Color)>,
) {
    let (area, scale) = (places.score, places.scale);
    let (left, mut width) = places.inside(area);
    commands.spawn((shown, panel::strip(area)));
    if let Some((field, color)) = badge {
        let margin = BADGE_MARGIN * scale;
        let side = area.height() - 2.0 * margin;
        let middle = Vec2::new(area.max.x - margin - side / 2.0, area.center().y);
        commands.spawn((
            shown,
            Sprite::from_color(BADGE, Vec2::splat(side)),
            at(middle, z::HUD),
        ));
        spawn_badge_number(commands, shown, field, color, middle, BADGE_NUMBER * scale);
        width -= side + margin;
    }
    let size = NUMBER * scale;
    spawn_label(commands, shown, "SCORE", left, scale, z::HUD);
    let below = Vec2::Y * NUMBER_BELOW * scale;
    commands.spawn((
        shown,
        ScoreText::new(size, width),
        number("0", size, at(left + below, z::HUD)),
    ));
}

fn spawn_badge_number(
    commands: &mut Commands,
    shown: Shown,
    field: Field,
    color: Color,
    mut middle: Vec2,
    size: f32,
) {
    let has_cross = matches!(field, Field::Multiplier);
    let digit = size * (LETTER + NUMBER_SPACING);
    if has_cross {
        // The middle is that of the cross and the digits together.
        middle.x += digit / 2.0;
    }
    let mut label = commands.spawn((
        shown,
        StatusLabel::new(field),
        text("", size, NUMBER_SPACING, color),
        at(middle, z::HUD + 0.5),
    ));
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
    mut scores: Query<(&mut Text2d, &mut TextFont, &mut ScoreText)>,
) {
    let target = game.score() as f32;
    for (mut text, mut font, mut score) in &mut scores {
        if score.shown == target {
            continue;
        }
        // Count up to the new score, but drop to zero at once for a new game.
        let step = (target - score.shown) * (time.delta_secs() * 8.0).min(1.0);
        score.shown = if target - score.shown < 1.0 {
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
        let Some(value) = label.field.value(&game) else {
            continue;
        };
        if label.shown == Some(value) {
            continue;
        }
        label.shown = Some(value);
        set_text(&mut text, label.field.format(value));
    }
}

pub fn with_commas(n: u32) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{Field, with_commas};

    #[test]
    fn status_values() {
        assert_eq!(Field::Clock.format(60), "1:00");
        assert_eq!(Field::Clock.format(9), "0:09");
        assert_eq!(Field::Bonus.format(0), "");
        assert_eq!(Field::Bonus.format(100), "SPEED BONUS +100");
        assert_eq!(Field::Multiplier.format(3), "3");
        assert_eq!(Field::Level.format(12), "12");
        assert_eq!(Field::BestMove.format(12_500), "12,500");
        assert_eq!(Field::BestMultiplier.format(3), "x3");
    }

    #[test]
    fn commas() {
        assert_eq!(with_commas(0), "0");
        assert_eq!(with_commas(950), "950");
        assert_eq!(with_commas(22_490), "22,490");
        assert_eq!(with_commas(1_000_000), "1,000,000");
    }
}
