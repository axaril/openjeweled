//! The title, the score, the level or the clock, and the buttons that are always there.

use super::{
    NUMBER_BELOW, Places, When,
    widgets::{ACCENT, ALERT, INK, LINE, number, set_text, spawn_heading, spawn_rows, text},
};
use crate::{
    Frame,
    effects::{FIERY, GOLDEN},
    game::{Action, Game},
    layout::{Orientation, at, visible_if, z},
};
use bevy::{prelude::*, sprite::Anchor};

/// The clock changes colour for the last seconds.
const HURRY: u32 = 10;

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

#[derive(Component, Default)]
pub struct ScoreText {
    /// Counts up to the score.
    shown: f32,
}

#[derive(Component)]
struct LevelText;

#[derive(Component)]
struct ClockText;

/// The speed bonus, beside the score or its heading.
#[derive(Component)]
struct BonusText;

/// What the points are multiplied by in alchemy blitz, beside the heading of the clock.
#[derive(Component)]
struct MultiplierText;

pub fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        (
            show_hint_charge,
            update_score,
            update_level,
            update_clock,
            update_bonus,
            update_multiplier,
        )
            .in_set(Frame::Draw),
    );
}

/// The title, the score, the level or the clock, and the buttons that are always there.
pub fn spawn_status(commands: &mut Commands, on: Orientation, places: &Places) {
    let shown = When::InGame.on(on);
    let scale = places.scale;
    commands.spawn((
        shown,
        text("OPENJEWELED", 40.0 * scale, 0.12, INK),
        Anchor::CENTER_LEFT,
        at(places.title, z::HUD),
    ));
    let (leveled, timed) = (When::Leveled.on(on), When::Timed.on(on));
    let (multiplied, unmultiplied) = (When::Multiplied.on(on), When::Unmultiplied.on(on));
    // With a multiplier, scores and times get too long to have anything beside them. So the bonus and
    // the multiplier are at the end of the headings, whose lines are shorter for it.
    let (score_width, level_width) = (places.score_width, places.level_width);
    let short_score = score_width - BONUS_ROOM * scale;
    let short_time = level_width - MULTIPLIER_ROOM * scale;
    for (shown, title, left, width) in [
        (leveled, "SCORE", places.score, score_width),
        (unmultiplied, "SCORE", places.score, score_width),
        (multiplied, "SCORE", places.score, short_score),
        (leveled, "LEVEL", places.level, level_width),
        (unmultiplied, "TIME", places.level, level_width),
        (multiplied, "TIME", places.level, short_time),
    ] {
        spawn_heading(commands, shown, title, left, width, scale, z::HUD);
    }
    let below = Vec2::Y * NUMBER_BELOW * scale;
    commands.spawn((
        shown,
        ScoreText::default(),
        number("0", scale, at(places.score + below, z::HUD)),
    ));
    commands.spawn((
        leveled,
        LevelText,
        number("1", scale, at(places.level + below, z::HUD)),
    ));
    commands.spawn((
        timed,
        ClockText,
        number("", scale, at(places.level + below, z::HUD)),
    ));

    let score_end = places.score + Vec2::X * score_width;
    for (shown, place) in [(unmultiplied, score_end + below), (multiplied, score_end)] {
        commands.spawn((
            shown,
            BonusText,
            text("", 26.0 * scale, 0.02, FIERY),
            Anchor::CENTER_RIGHT,
            at(place, z::HUD),
        ));
    }

    commands.spawn((
        multiplied,
        MultiplierText,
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
    mut scores: Query<(&mut Text2d, &mut ScoreText)>,
) {
    let target = game.score() as f32;
    for (mut text, mut score) in &mut scores {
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
        set_text(&mut text, with_commas(score.shown as u32));
    }
}

fn update_level(game: Res<Game>, mut levels: Query<&mut Text2d, With<LevelText>>) {
    let Some(level) = game.level() else { return };
    for mut text in &mut levels {
        set_text(&mut text, level.to_string());
    }
}

fn update_bonus(game: Res<Game>, mut texts: Query<&mut Text2d, With<BonusText>>) {
    let bonus = match game.visible_sim().speed_bonus() {
        0 => String::new(),
        bonus => format!("+{bonus}"),
    };
    for mut text in &mut texts {
        set_text(&mut text, bonus.clone());
    }
}

fn update_multiplier(game: Res<Game>, mut texts: Query<&mut Text2d, With<MultiplierText>>) {
    let multiplier = match game.visible_sim().multiplier() {
        None => String::new(),
        Some(multiplier) => format!("x{multiplier}"),
    };
    for mut text in &mut texts {
        set_text(&mut text, multiplier.clone());
    }
}

fn update_clock(
    game: Res<Game>,
    mut clocks: Query<(&mut Text2d, &mut TextColor), With<ClockText>>,
) {
    let Some(left) = game.seconds_left() else {
        return;
    };
    let ink = if left <= HURRY { ALERT } else { INK };
    for (mut text, mut color) in &mut clocks {
        set_text(&mut text, format!("{}:{:02}", left / 60, left % 60));
        color.set_if_neq(TextColor(ink));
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
    use super::with_commas;

    #[test]
    fn commas() {
        assert_eq!(with_commas(0), "0");
        assert_eq!(with_commas(950), "950");
        assert_eq!(with_commas(22_490), "22,490");
        assert_eq!(with_commas(1_000_000), "1,000,000");
    }
}
