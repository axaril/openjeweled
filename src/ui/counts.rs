//! How many gems the moves under way have cleared, and how many cascades they have made. Each comes up
//! beside the board once it is high enough, except in poker, where there is no room for them, is renewed as it goes up, and fades away.

use super::{
    Places,
    kit::{INK, NUMBER_SPACING, Painter, set_text, shadow, text},
    shown::{Shown, When},
};
use crate::{
    Frame,
    game::{Game, Perform},
    graphics::effects::GOLDEN,
    sim::Sim,
    window::layout::{Orientation, at, z},
};
use bevy::{
    prelude::*,
    sprite::{Anchor, Text2dShadow},
};

/// How long a count stays after it last went up, and how long it then takes to fade, in seconds.
const HOLD: f32 = 1.6;
const FADE: f32 = 0.6;
/// How much larger it is when it goes up, and for how long, in seconds.
const BUMP: f32 = 0.14;
const BUMP_TIME: f32 = 0.18;
/// How far the shadow is from the text, relative to its size.
const SHADOW: f32 = 0.07;

#[derive(Clone, Copy, Debug)]
enum Kind {
    Gems,
    Cascades,
}

impl Kind {
    /// From the top.
    const ALL: [Self; 2] = [Self::Gems, Self::Cascades];

    fn count(self, sim: &Sim) -> u32 {
        match self {
            Self::Gems => sim.gems_cleared(),
            Self::Cascades => sim.cascades(),
        }
    }

    /// The lowest count that is shown.
    fn least(self) -> u32 {
        match self {
            Self::Gems => 10,
            Self::Cascades => 3,
        }
    }

    fn format(self, count: u32) -> String {
        match self {
            Self::Gems => format!("{count} GEMS"),
            Self::Cascades => format!("{count} CASCADES"),
        }
    }

    fn color(self) -> Color {
        match self {
            Self::Gems => INK,
            Self::Cascades => GOLDEN,
        }
    }
}

#[derive(Component)]
struct Counter {
    kind: Kind,
    /// Where it is, unless the way to play has a panel there.
    place: Vec2,
    /// The count on the last frame.
    last: u32,
    /// Seconds since it last went up.
    age: f32,
}

impl Counter {
    fn new(kind: Kind, place: Vec2) -> Self {
        Self {
            kind,
            place,
            last: 0,
            age: HOLD + FADE,
        }
    }

    /// Follow the count. Returns whether it is to be shown anew. When it falls, as a move is over, what is
    /// on screen stays until it has faded.
    fn follow(&mut self, count: u32, seconds: f32) -> bool {
        self.age += seconds;
        let is_news = count > self.last && count >= self.kind.least();
        self.last = count;
        if is_news {
            self.age = 0.0;
        }
        is_news
    }

    fn alpha(&self) -> f32 {
        ((HOLD + FADE - self.age) / FADE).clamp(0.0, 1.0)
    }

    fn scale(&self) -> f32 {
        1.0 + BUMP * (1.0 - self.age / BUMP_TIME).max(0.0)
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup)
        .add_systems(Update, show.in_set(Frame::Draw));
}

fn setup(mut commands: Commands) {
    for (on, places) in Places::all() {
        let size = places.count_text;
        let mut painter = Painter::new(&mut commands, When::Counting.on(on), places.scale);
        for (kind, right) in Kind::ALL.into_iter().zip(places.counts) {
            painter.spawn(
                right,
                (
                    Counter::new(kind, right),
                    text("", size, NUMBER_SPACING, kind.color().with_alpha(0.0)),
                    shadow(size, SHADOW, 0.0),
                    Anchor::CENTER_RIGHT,
                ),
            );
        }
    }
}

fn show(
    game: Res<Game>,
    time: Res<Time>,
    mut actions: MessageReader<Perform>,
    mut was_replaying: Local<bool>,
    mut counters: Query<(
        &Shown,
        &mut Counter,
        &mut Text2d,
        &mut TextColor,
        &mut Text2dShadow,
        &mut Transform,
    )>,
) {
    // Those of another board would be out of place.
    let is_new = actions.read().any(|Perform(action)| action.changes_scene());
    let is_replaying = game.is_replaying();
    let is_other = is_new || is_replaying != *was_replaying;
    *was_replaying = is_replaying;
    let seconds = if game.is_stopped() {
        0.0
    } else {
        time.delta_secs()
    };
    for (shown, mut counter, mut text, mut color, mut shadow, mut place) in &mut counters {
        if is_other {
            *counter = Counter::new(counter.kind, counter.place);
        }
        let count = counter.kind.count(game.visible_sim());
        if counter.follow(count, seconds) {
            set_text(&mut text, counter.kind.format(count));
        }
        let alpha = counter.alpha();
        let faded = color.0.with_alpha(alpha);
        color.set_if_neq(TextColor(faded));
        let faded = shadow.color.with_alpha(alpha);
        if shadow.color != faded {
            shadow.color = faded;
        }
        let lower = match shown.on {
            Orientation::Landscape => game.variant().info().above_counts,
            Orientation::Portrait => 0.0,
        };
        let scale = Vec2::splat(counter.scale()).extend(1.0);
        place.set_if_neq(at(counter.place + Vec2::Y * lower, z::HUD).with_scale(scale));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_count_comes_up_once_it_is_high_enough() {
        for (kind, least) in [(Kind::Gems, 10), (Kind::Cascades, 3)] {
            let mut counter = Counter::new(kind, Vec2::ZERO);
            assert!(!counter.follow(least - 1, 0.1), "{kind:?}");
            assert_eq!(counter.alpha(), 0.0);
            assert!(counter.follow(least, 0.1), "{kind:?}");
            assert_eq!(counter.alpha(), 1.0);
        }
    }

    #[test]
    fn a_count_is_renewed_as_it_goes_up_and_fades_otherwise() {
        let mut counter = Counter::new(Kind::Cascades, Vec2::ZERO);
        assert!(counter.follow(3, 0.0));
        assert!(!counter.follow(3, HOLD + FADE / 2.0));
        assert!((0.4..0.6).contains(&counter.alpha()));
        assert!(counter.follow(4, 0.1));
        assert_eq!(counter.alpha(), 1.0);
        // The move is over, but the count lingers.
        assert!(!counter.follow(0, 0.1));
        assert_eq!(counter.alpha(), 1.0);
        assert!(!counter.follow(0, HOLD + FADE));
        assert_eq!(counter.alpha(), 0.0);
        // The next move starts over.
        assert!(counter.follow(3, 0.1));
    }
}
