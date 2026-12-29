//! Stratamax: the level beside the score, as in classic, and a panel for the bank with what the next move costs.
//! Its bar is full at the most that the bank has held on this level. Beside its heading is how much the moves under way have changed it, which stays for a while once they are over.

use super::{classic::LEVEL_BADGE, tracker::Tracker};
use crate::{
    Frame,
    game::Game,
    graphics::effects::GOLDEN,
    sim::{Bank, Variant},
    ui::{
        Places,
        kit::{INK, LETTER, NOTE, NUMBER_SPACING, Painter, fitting_size, set_text, text},
        shown::When,
        status::{BADGE_NUMBER, spawn_badge_square, spawn_score},
    },
};
use bevy::prelude::*;

const BANK: Tracker = Tracker {
    title: "GEM BANK",
    count: |game| Some(format!("NEXT MOVE -{}", bank(game)?.cost)),
    layers: &[(
        |game| {
            let bank = bank(game)?;
            Some((bank.gems as f32 / bank.peak.max(1) as f32).clamp(0.0, 1.0))
        },
        GOLDEN,
    )],
};

/// The balance if a match of three would leave nothing, and a change for the worse.
const ALARMING: Color = Color::srgb(0.95, 0.36, 0.28);
/// How many characters of the balance fit at full size.
const DIGITS: f32 = 3.0;
/// How quickly the balance counts, in gems per second, or as a part of the way if that is more.
const PACE: f32 = 24.0;
const HASTE: f32 = 6.0;
/// How long the change stays once the bank is settled, and how long it then takes to fade, in seconds.
const HOLD: f32 = 2.0;
const FADE: f32 = 0.6;
/// How much larger it is when it is settled, and for how long, in seconds.
const BUMP: f32 = 0.3;
const BUMP_TIME: f32 = 0.25;

fn bank(game: &Game) -> Option<Bank> {
    game.visible_sim().bank()
}

/// The balance, which counts to what it is.
#[derive(Component)]
struct Balance {
    shown: f32,
    /// The size of its digits.
    size: f32,
}

/// By how much it has changed.
#[derive(Component)]
struct Change {
    /// Seconds since the bank was settled.
    age: f32,
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup)
        .add_systems(Update, (count, show_change).in_set(Frame::Draw));
}

fn setup(mut commands: Commands) {
    for (on, places) in Places::all() {
        let shown = When::Playing(Variant::Stratamax).on(on);
        let mut painter = Painter::new(&mut commands, shown, places.scale);
        spawn_score(&mut painter, &places, Some(LEVEL_BADGE));
        let end = BANK.spawn_with(&mut painter, on, &places, |painter, area| {
            let (middle, taken) = spawn_badge_square(painter, area);
            let size = BADGE_NUMBER * painter.scale();
            let balance = Balance { shown: 0.0, size };
            let number = text("0", size, NUMBER_SPACING, INK);
            painter.spawn_above(0.5, middle, (balance, number));
            taken
        });
        let change = Change { age: HOLD + FADE };
        painter.text_to(end, "", NOTE, INK).insert(change);
    }
}

/// The balance on the next frame, on the way to `target`.
fn follow(shown: f32, target: f32, seconds: f32) -> f32 {
    let left = target - shown;
    let step = (left.abs() * HASTE).max(PACE) * seconds;
    shown + left.clamp(-step, step)
}

fn count(
    game: Res<Game>,
    time: Res<Time>,
    mut balances: Query<(&mut Balance, &mut Text2d, &mut TextFont, &mut TextColor)>,
) {
    let Some(bank) = bank(&game) else { return };
    let target = bank.gems as f32;
    // A bank that no move has changed yet is that of another game.
    let is_new = bank.change.is_none();
    for (mut balance, mut text, mut font, mut color) in &mut balances {
        if balance.shown != target {
            balance.shown = if is_new {
                target
            } else {
                follow(balance.shown, target, time.delta_secs())
            };
        }
        let content = format!("{}", balance.shown.round() as i32);
        let width = DIGITS * balance.size * (LETTER + NUMBER_SPACING);
        let size = FontSize::Px(fitting_size(content.len(), balance.size, width));
        if font.font_size != size {
            font.font_size = size;
        }
        set_text(&mut text, content);
        let is_low = bank.gems + 3 <= bank.cost;
        color.set_if_neq(TextColor(if is_low { ALARMING } else { INK }));
    }
}

fn show_change(
    game: Res<Game>,
    time: Res<Time>,
    mut changes: Query<(&mut Change, &mut Text2d, &mut TextColor, &mut Transform)>,
) {
    let Some(bank) = bank(&game) else { return };
    for (mut change, mut text, mut color, mut place) in &mut changes {
        let Some(by) = bank.change else {
            change.age = HOLD + FADE;
            color.set_if_neq(TextColor(INK.with_alpha(0.0)));
            continue;
        };
        if !bank.is_settled {
            change.age = 0.0;
        } else if !game.is_stopped() {
            change.age = (change.age + time.delta_secs()).min(HOLD + FADE);
        }
        set_text(&mut text, format!("{by:+}"));
        let alpha = ((HOLD + FADE - change.age) / FADE).clamp(0.0, 1.0);
        let usual = match by {
            ..0 => ALARMING,
            0 => INK,
            _ => GOLDEN,
        };
        color.set_if_neq(TextColor(usual.with_alpha(alpha)));
        let bump = if bank.is_settled {
            BUMP * (1.0 - change.age / BUMP_TIME).max(0.0)
        } else {
            0.0
        };
        let scale = Vec2::splat(1.0 + bump).extend(1.0);
        if place.scale != scale {
            place.scale = scale;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_balance_counts_to_what_it_is() {
        for (from, to) in [(30.0, 26.0), (-3.0, 5.0), (0.0, 100.0)] {
            let mut shown = from;
            for _ in 0..120 {
                let next = follow(shown, to, 1.0 / 60.0);
                assert!((to - next).abs() <= (to - shown).abs());
                shown = next;
            }
            assert_eq!(shown, to);
        }
    }
}
