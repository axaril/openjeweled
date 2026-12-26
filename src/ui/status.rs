//! The score, the level or the clock, and the buttons that are always there.

use super::{
    NUMBER_BELOW, Places, When,
    widgets::{
        ACCENT, ALERT, INK, LINE, NUMBER, RULE, fitting_size, number, set_text, spawn_heading,
        spawn_rows, text,
    },
};
use crate::{
    Frame,
    game::{Action, Game},
    graphics::effects::{FIERY, GOLDEN},
    window::layout::{Orientation, at, visible_if, z},
};
use bevy::{prelude::*, sprite::Anchor};

/// The clock changes colour for the last seconds.
pub const HURRY: u32 = 10;

/// The room at the end of a heading for a bonus of five digits, and for a multiplier of two, before scaling.
const BONUS_ROOM: f32 = 112.0;
const MULTIPLIER_ROOM: f32 = 70.0;

/// The line that shows how far the hint has recharged.
#[derive(Component)]
struct HintCharge {
    /// When full.
    width: f32,
    on: Orientation,
}

/// The end of the line beside SCORE, which makes way for the bonus.
#[derive(Component)]
struct BonusRule;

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
enum Field {
    Level,
    Clock,
    Bonus,
    Multiplier,
}

/// Each layout keeps its own last value so new labels always get initialized.
#[derive(Component)]
struct StatusLabel {
    field: Field,
    shown: Option<u32>,
}

impl StatusLabel {
    fn new(field: Field) -> Self {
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
        }
    }

    fn format(self, value: u32) -> String {
        match self {
            Self::Level => value.to_string(),
            Self::Clock => format!("{}:{:02}", value / 60, value % 60),
            Self::Bonus if value == 0 => String::new(),
            Self::Bonus => format!("+{value}"),
            Self::Multiplier => format!("x{value}"),
        }
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        (
            show_hint_charge,
            update_score,
            update_labels,
            update_bonus_rule,
        )
            .in_set(Frame::Draw),
    );
}

/// The score, the level or the clock, and the buttons that are always there.
pub fn spawn_status(commands: &mut Commands, on: Orientation, places: &Places) {
    let shown = When::InGame.on(on);
    let scale = places.scale;
    let (leveled, timed) = (When::Leveled.on(on), When::Timed.on(on));
    let (multiplied, unmultiplied) = (When::Multiplied.on(on), When::Unmultiplied.on(on));
    // Scores and times get too long to have anything beside them. So the bonus and the multiplier are
    // at the end of the headings, whose lines are shorter for it.
    let (score_width, level_width) = (places.score_width, places.level_width);
    let short_score = score_width - BONUS_ROOM * scale;
    let short_time = level_width - MULTIPLIER_ROOM * scale;
    for (shown, title, left, width) in [
        (leveled, "SCORE", places.score, score_width),
        (timed, "SCORE", places.score, short_score),
        (leveled, "LEVEL", places.level, level_width),
        (unmultiplied, "TIME", places.level, level_width),
        (multiplied, "TIME", places.level, short_time),
    ] {
        spawn_heading(commands, shown, title, left, width, scale, z::HUD);
    }
    let below = Vec2::Y * NUMBER_BELOW * scale;
    let size = NUMBER * scale;
    // Larger digits need more room above their middle.
    let below_score = below + Vec2::Y * 0.35 * (places.score_size - size);
    commands.spawn((
        shown,
        ScoreText::new(places.score_size, score_width),
        number(
            "0",
            places.score_size,
            at(places.score + below_score, z::HUD),
        ),
    ));
    commands.spawn((
        leveled,
        StatusLabel::new(Field::Level),
        number("1", size, at(places.level + below, z::HUD)),
    ));
    commands.spawn((
        timed,
        StatusLabel::new(Field::Clock),
        number("", size, at(places.level + below, z::HUD)),
    ));

    commands.spawn((
        timed,
        StatusLabel::new(Field::Bonus),
        text("", 26.0 * scale, 0.02, FIERY),
        Anchor::CENTER_RIGHT,
        at(places.score + Vec2::X * score_width, z::HUD),
    ));
    commands.spawn((
        timed,
        BonusRule,
        Sprite::from_color(RULE, Vec2::new(BONUS_ROOM * scale, LINE)),
        Anchor::CENTER_RIGHT,
        at(places.score + Vec2::X * score_width, z::HUD),
    ));

    commands.spawn((
        multiplied,
        StatusLabel::new(Field::Multiplier),
        text("", 30.0 * scale, 0.02, GOLDEN),
        Anchor::CENTER_RIGHT,
        at(places.level + Vec2::X * level_width, z::HUD),
    ));

    let rows = [
        ("HINT", "Ctrl", Action::Hint),
        ("MENU", "Esc", Action::OpenMenu),
    ];
    // Not for players: it is left out of release builds.
    if cfg!(debug_assertions) {
        let row = [("DEBUG", "G", Action::ToggleDebug)];
        spawn_rows(commands, shown, &row, &places.debug, z::HUD);
    }
    let buttons = &places.buttons;
    spawn_rows(commands, shown, &rows, buttons, z::HUD);
    let bottom_left = buttons.middle(0) + Vec2::new(-buttons.size.x, buttons.size.y) / 2.0;
    commands.spawn((
        HintCharge {
            width: buttons.size.x,
            on,
        },
        Sprite::from_color(ACCENT, Vec2::new(0.0, LINE)),
        Anchor::CENTER_LEFT,
        at(bottom_left, z::HUD + 0.5),
        Visibility::Hidden,
    ));
}

fn update_bonus_rule(game: Res<Game>, mut rules: Query<&mut Sprite, With<BonusRule>>) {
    let has_bonus = game.visible_sim().speed_bonus() > 0;
    let color = if has_bonus { Color::NONE } else { RULE };
    for mut sprite in &mut rules {
        if sprite.color != color {
            sprite.color = color;
        }
    }
}

fn show_hint_charge(
    game: Res<Game>,
    orientation: Res<Orientation>,
    mut lines: Query<(&HintCharge, &mut Sprite, &mut Visibility)>,
) {
    let charge = game.hint_charge();
    for (line, mut sprite, mut visibility) in &mut lines {
        let is_shown = charge < 1.0 && line.on == *orientation;
        visibility.set_if_neq(visible_if(is_shown));
        if is_shown {
            sprite.custom_size = Some(Vec2::new(line.width * charge, 2.0 * LINE));
        }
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

fn update_labels(
    game: Res<Game>,
    mut labels: Query<(&mut StatusLabel, &mut Text2d, &mut TextColor)>,
) {
    for (mut label, mut text, mut color) in &mut labels {
        // Inactive fields are hidden by the layout.
        let Some(value) = label.field.value(&game) else {
            continue;
        };
        if label.shown == Some(value) {
            continue;
        }
        label.shown = Some(value);
        set_text(&mut text, label.field.format(value));
        if matches!(label.field, Field::Clock) {
            color.set_if_neq(TextColor(if value <= HURRY { ALERT } else { INK }));
        }
    }
}

fn with_commas(n: u32) -> String {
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
        assert_eq!(Field::Bonus.format(100), "+100");
        assert_eq!(Field::Multiplier.format(3), "x3");
        assert_eq!(Field::Level.format(12), "12");
    }

    #[test]
    fn commas() {
        assert_eq!(with_commas(0), "0");
        assert_eq!(with_commas(950), "950");
        assert_eq!(with_commas(22_490), "22,490");
        assert_eq!(with_commas(1_000_000), "1,000,000");
    }
}
