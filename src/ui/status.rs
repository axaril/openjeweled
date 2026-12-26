//! The score, the level or the clock, and the buttons that are always there.

use super::{
    NUMBER_BELOW, Places, Shown, When, panel,
    widgets::{
        ACCENT, ALERT, Filling, INK, LINE, NUMBER, filling, fitting_size, number, set_text,
        spawn_label, spawn_strips, text,
    },
};
use crate::{
    Frame,
    game::{Action, Game},
    graphics::effects::{FIERY, GOLDEN},
    window::layout::{Orientation, at, z},
};
use bevy::{prelude::*, sprite::Anchor};

/// The clock changes colour for the last seconds.
pub const HURRY: u32 = 10;

/// The square with the level or the multiplier: its colour, and before scaling, the room around it and the
/// size of its number. Three characters fit.
const BADGE: Color = Color::srgba(0.906, 0.898, 0.894, 0.04);
const BADGE_MARGIN: f32 = 16.0;
const BADGE_NUMBER: f32 = 52.0;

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
        (show_hint_charge, update_score, update_labels).in_set(Frame::Draw),
    );
}

/// The score, the level or the clock, and the buttons that are always there.
pub fn spawn_status(commands: &mut Commands, on: Orientation, places: &Places) {
    let shown = When::InGame.on(on);
    let level = Some((Field::Level, INK));
    let multiplier = Some((Field::Multiplier, GOLDEN));
    for (when, area, badge) in [
        (When::Leveled, places.score_alone, level),
        (When::Multiplied, places.score, multiplier),
        (When::Timed, places.score, None),
    ] {
        spawn_score(commands, when.on(on), places, area, badge);
    }
    for when in [When::Multiplied, When::Timed] {
        spawn_clock(commands, when.on(on), places);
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
    area: Rect,
    badge: Option<(Field, Color)>,
) {
    let scale = places.scale;
    let (left, mut width) = places.inside(area);
    if let Some((field, color)) = badge {
        let margin = BADGE_MARGIN * scale;
        let side = area.height() - 2.0 * margin;
        let middle = Vec2::new(area.max.x - margin - side / 2.0, area.center().y);
        commands.spawn((
            shown,
            Sprite::from_color(BADGE, Vec2::splat(side)),
            at(middle, z::HUD),
        ));
        commands.spawn((
            shown,
            StatusLabel::new(field),
            text("", BADGE_NUMBER * scale, 0.02, color),
            at(middle, z::HUD + 0.5),
        ));
        width -= side + margin;
    }
    let size = NUMBER * scale;
    spawn_titled(
        commands,
        shown,
        places,
        area,
        "SCORE",
        ScoreText::new(size, width),
    );
    // Scores get too long to have anything beside them, so this is beside the title.
    commands.spawn((
        shown,
        StatusLabel::new(Field::Bonus),
        text("", 26.0 * scale, 0.02, FIERY),
        Anchor::CENTER_RIGHT,
        at(left + Vec2::X * width, z::HUD),
    ));
}

fn spawn_clock(commands: &mut Commands, shown: Shown, places: &Places) {
    let label = StatusLabel::new(Field::Clock);
    spawn_titled(commands, shown, places, places.clock, "TIME", label);
}

/// A strip with a title and a number, which `label` keeps up to date.
fn spawn_titled(
    commands: &mut Commands,
    shown: Shown,
    places: &Places,
    area: Rect,
    title: &str,
    label: impl Component,
) {
    let scale = places.scale;
    let (left, _) = places.inside(area);
    commands.spawn((shown, panel::strip(area)));
    spawn_label(commands, shown, title, left, scale, z::HUD);
    let below = Vec2::Y * NUMBER_BELOW * scale;
    let place = at(left + below, z::HUD);
    commands.spawn((shown, label, number("0", NUMBER * scale, place)));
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
