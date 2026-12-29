//! What is behind the board: one of the drawings in `figures`, which `linework` turns into a mesh, tilts
//! and blurs. Each game and each level gets one at random.

mod figures;
mod linework;

use crate::{Frame, game::Game, sim::Rng};
use bevy::prelude::*;

#[derive(Resource, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Backdrop {
    /// Flat circles and squares. That of the main menu.
    #[default]
    Dial,
    /// Rings, interlaced petals and an eight-pointed star.
    Astrolabe,
    /// Squares within squares, each turned a little further.
    Quadrature,
    /// A globe of rings around a cut gem.
    Armillary,
    /// The pointed arches of a rose window.
    Rose,
    /// A shaft of stars and octagons, seen from its mouth.
    Shaft,
    /// Curving chambers between the arms of a spiral.
    Nautilus,
    /// A sun with long, faceted rays.
    Corona,
    /// Interwoven bands like those engraved on a watch.
    Guilloche,
}

impl Backdrop {
    /// Those that can be behind a game.
    pub const LEVELS: [Self; 8] = [
        Self::Astrolabe,
        Self::Quadrature,
        Self::Armillary,
        Self::Rose,
        Self::Shaft,
        Self::Nautilus,
        Self::Corona,
        Self::Guilloche,
    ];

    /// That of a level, which count from 1. Random, but always the same for a game with this `scenery`, and never
    /// that of the level before.
    fn of_level(scenery: u64, level: u32) -> Self {
        let count = Self::LEVELS.len() as u64;
        let mut rng = Rng::new(scenery);
        let first = rng.next() % count;
        // Each goes on by at least one, but not all the way around.
        let place = (1..level).fold(first, |place, _| {
            (place + 1 + rng.next() % (count - 1)) % count
        });
        Self::LEVELS[place as usize]
    }

    fn behind(game: &Game) -> Self {
        if game.is_at_title() {
            return Self::Dial;
        }
        // Only classic and stratamax have levels.
        Self::of_level(game.scenery(), game.level().unwrap_or(1))
    }

    fn next(self) -> Self {
        let place = Self::LEVELS.iter().position(|&other| other == self);
        Self::LEVELS[place.map_or(0, |i| (i + 1) % Self::LEVELS.len())]
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Backdrop>()
        .add_plugins(linework::plugin)
        .add_systems(Update, (follow_game, switch).chain().in_set(Frame::Draw));
}

/// Games and levels change while the picture is closed, so this is not seen.
fn follow_game(game: Res<Game>, mut backdrop: ResMut<Backdrop>, mut last: Local<Option<Backdrop>>) {
    let wanted = Backdrop::behind(&game);
    if last.replace(wanted) != Some(wanted) {
        backdrop.set_if_neq(wanted);
    }
}

/// In debug mode, `B` shows the next one, until the game asks for another.
fn switch(keys: Res<ButtonInput<KeyCode>>, mut backdrop: ResMut<Backdrop>) {
    if cfg!(debug_assertions) && keys.just_pressed(KeyCode::KeyB) {
        *backdrop = backdrop.next();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::Variant;

    #[test]
    fn levels_look_random_but_never_like_the_last() {
        let mut firsts = Vec::new();
        for scenery in 0..50 {
            let of_level = |level| Backdrop::of_level(scenery, level);
            firsts.push(of_level(1));
            for level in 1..20 {
                assert_ne!(of_level(level), of_level(level + 1));
                assert_eq!(of_level(level), of_level(level));
            }
        }
        for backdrop in Backdrop::LEVELS {
            assert!(firsts.contains(&backdrop), "{backdrop:?}");
        }
    }

    #[test]
    fn the_main_menu_has_its_own() {
        assert_eq!(Backdrop::behind(&Game::at_title(1)), Backdrop::Dial);
        for variant in Variant::ALL {
            assert_ne!(Backdrop::behind(&Game::new(1, variant)), Backdrop::Dial);
        }
    }
}
