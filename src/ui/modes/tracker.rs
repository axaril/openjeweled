//! A panel with a number in a badge, and a bar for what it depends on. Blitz and alchemy blitz have the multiplier
//! there and how far it is to the next, and stratamax its bank. Each says what is on it with a [`Tracker`].

use crate::{
    Frame,
    game::Game,
    graphics::effects::GOLDEN,
    ui::{
        Places,
        kit::{Filling, INK, NOTE, Painter, approach, filling, panel, set_text},
        places::STRIP_GAP,
        shown::When,
        status::{Badge, MULTIPLIER, spawn_badge},
    },
    window::layout::{Orientation, z},
};
use bevy::prelude::*;

/// The height of the panel in landscape, where it is below the score, and in portrait, where it is above.
const HEIGHT: f32 = 138.0;
const PORTRAIT_HEIGHT: f32 = 152.0;
/// How much larger things are on it in portrait. Less than on the score, to take less room from the board.
const PORTRAIT_SCALE: f32 = 1.1;

/// The room it takes, for `ModeInfo`.
pub const ABOVE_COUNTS: f32 = HEIGHT + STRIP_GAP;
pub const HEADROOM: f32 = PORTRAIT_HEIGHT + STRIP_GAP;

/// How far the count and the bar are below the heading, and how high the bar is, before scaling.
const COUNT_BELOW: f32 = 36.0;
const BAR_BELOW: f32 = 62.0;
const BAR: f32 = 14.0;
/// Behind the bar.
const GROOVE: Color = Color::srgba(0.906, 0.898, 0.894, 0.08);
/// How quickly the bar follows the game, as a part of the way per second.
const HASTE: f32 = 9.0;

/// What is on the panel, beside the badge. The functions return None in games without it.
pub struct Tracker {
    pub title: &'static str,
    pub count: fn(&Game) -> Option<String>,
    /// What fills the bar, from 0 to 1, and its colour. Each is in front of the one before.
    pub layers: &'static [(Part, Color)],
}

type Part = fn(&Game) -> Option<f32>;

#[derive(Component)]
struct Count(fn(&Game) -> Option<String>);

#[derive(Component)]
struct Layer {
    part: Part,
    color: Color,
    /// How full it is shown.
    level: f32,
}

pub fn plugin(app: &mut App) {
    app.add_systems(Update, (show_counts, fill_layers).in_set(Frame::Draw));
}

impl Tracker {
    /// With the multiplier in the badge.
    pub fn spawn(&self, commands: &mut Commands, when: When, on: Orientation, places: &Places) {
        let badge = Badge {
            field: MULTIPLIER,
            color: GOLDEN,
            has_cross: true,
        };
        let painter = &mut Painter::new(commands, when.on(on), 1.0);
        self.spawn_with(painter, on, places, |painter, area| {
            spawn_badge(painter, area, &badge)
        });
    }

    /// With anything in the badge. `spawn_badge` gets the area of the panel, and returns how much of its width it
    /// takes. Returns the right end of the heading.
    pub fn spawn_with(
        &self,
        painter: &mut Painter,
        on: Orientation,
        places: &Places,
        spawn_badge: impl FnOnce(&mut Painter, Rect) -> f32,
    ) -> Vec2 {
        let (area, scale) = place(on, places.score);
        painter.set_scale(scale);
        painter.panel(panel::strip(area));
        let taken = spawn_badge(painter, area);
        // In line with the score.
        let left = places.inside(area).0.x;
        let heading = Vec2::new(left, area.min.y + 34.0 * scale);
        painter.label(self.title, heading);
        painter
            .text_from(heading + Vec2::Y * COUNT_BELOW * scale, "", NOTE, INK)
            .insert(Count(self.count));
        let corner = heading + Vec2::Y * BAR_BELOW * scale;
        let right = area.max.x - taken - (left - area.min.x);
        let bar = Rect::from_corners(corner, Vec2::new(right, corner.y + BAR * scale));
        painter.spawn(bar.center(), Sprite::from_color(GROOVE, bar.size()));
        for (i, &(part, color)) in self.layers.iter().enumerate() {
            let layer = Layer {
                part,
                color,
                level: 0.0,
            };
            painter
                .spawn_placed(filling(bar, z::HUD + 0.5 + 0.1 * i as f32))
                .insert(layer);
        }
        Vec2::new(right, heading.y)
    }
}

/// Where the panel is, beside that of the score, and its scale.
fn place(on: Orientation, score: Rect) -> (Rect, f32) {
    let (top, height, scale) = match on {
        Orientation::Landscape => (score.max.y + STRIP_GAP, HEIGHT, 1.0),
        Orientation::Portrait => (score.min.y - HEADROOM, PORTRAIT_HEIGHT, PORTRAIT_SCALE),
    };
    let area = Rect::new(score.min.x, top, score.max.x, top + height);
    (area, scale)
}

fn show_counts(game: Res<Game>, mut counts: Query<(&Count, &mut Text2d)>) {
    for (Count(count), mut text) in &mut counts {
        if let Some(content) = count(&game) {
            set_text(&mut text, content);
        }
    }
}

fn fill_layers(
    game: Res<Game>,
    time: Res<Time>,
    mut layers: Query<(&mut Layer, &Filling, &mut Sprite)>,
) {
    for (mut layer, bar, mut sprite) in &mut layers {
        let Some(target) = (layer.part)(&game) else {
            continue;
        };
        layer.level = approach(layer.level, target, HASTE * time.delta_secs());
        bar.fill(&mut sprite, layer.level, layer.color);
    }
}
