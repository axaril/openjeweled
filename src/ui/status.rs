//! The score, the level or the multiplier, and the buttons that are always there.

use super::{
    Places,
    kit::{
        ACCENT, Filling, INK, LETTER, LINE, NUMBER, NUMBER_BELOW, NUMBER_SPACING, Painter, Row,
        clock, filling, fitting_size, panel, set_text, text, with_commas,
    },
    shown::When,
};
use crate::{
    Frame,
    game::{Action, Game},
    graphics::effects::GOLDEN,
    sim::{Rank, SpecialKind},
    window::layout::z,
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
    Hands,
    BestHand,
    Busted,
    Flips,
    /// And these for poker: which hand it is, how full the bars are in percent, and the odds of the coin.
    Hand,
    Eliminator,
    Threat,
    Odds,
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
            _ => {
                let poker = game.visible_sim().poker()?;
                match self {
                    Self::Hands => Some(poker.hands()),
                    Self::BestHand => poker.best().map(|rank| rank as u32),
                    Self::Busted => Some(poker.busted()),
                    Self::Flips => Some(poker.flips()),
                    // One that is full counts as played already.
                    Self::Hand if poker.is_full() => Some(poker.hands().max(1)),
                    Self::Hand => Some(poker.hands() + 1),
                    Self::Eliminator => Some(poker.eliminator()),
                    Self::Threat => Some((poker.threat() * 100.0) as u32),
                    Self::Odds => Some(poker.odds()),
                    _ => None,
                }
            }
        }
    }

    fn format(self, value: u32) -> String {
        match self {
            Self::Level => value.to_string(),
            Self::Clock => clock(value),
            Self::Bonus if value == 0 => String::new(),
            Self::Bonus => format!("SPEED BONUS +{value}"),
            Self::Multiplier => value.to_string(),
            Self::Detonated(_) | Self::BestMove => with_commas(value),
            Self::BestMultiplier => format!("x{value}"),
            Self::Hands | Self::Busted | Self::Flips => with_commas(value),
            Self::BestHand => Rank::ALL[value as usize].name().to_string(),
            Self::Hand => format!("#{value}"),
            Self::Eliminator | Self::Threat => format!("{value}%"),
            Self::Odds => match value {
                0 => "NONE".to_string(),
                1 => "CERTAIN".to_string(),
                _ => format!("1 IN {value}"),
            },
        }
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
        let mut painter = Painter::new(&mut commands, When::Timed.on(on), places.scale);
        spawn_score(&mut painter, &places, None);
        painter.shown = When::Leveled.on(on);
        spawn_score(&mut painter, &places, Some((Field::Level, INK)));
        painter.shown = When::Multiplied.on(on);
        spawn_score(&mut painter, &places, Some((Field::Multiplier, GOLDEN)));

        painter.shown = When::InGame.on(on);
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

/// The score, with the level or the multiplier in a lighter square at the end of its strip.
pub fn spawn_score(painter: &mut Painter, places: &Places, badge: Option<(Field, Color)>) {
    let (area, scale) = (places.score, places.scale);
    let (left, mut width) = places.inside(area);
    painter.panel(panel::strip(area));
    if let Some((field, color)) = badge {
        let margin = BADGE_MARGIN * scale;
        let side = area.height() - 2.0 * margin;
        let middle = Vec2::new(area.max.x - margin - side / 2.0, area.center().y);
        painter.spawn(middle, Sprite::from_color(BADGE, Vec2::splat(side)));
        spawn_badge_number(painter, field, color, middle, BADGE_NUMBER * scale);
        width -= side + margin;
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

fn spawn_badge_number(
    painter: &mut Painter,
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

#[cfg(test)]
mod tests {
    use super::Field;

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
}
