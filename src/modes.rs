//! What the menus say about each way to play, what it is stored as, and which of the shared parts of the screen it
//! has. The rules are in `sim::modes`, and what only it has on screen is in `ui::modes`.

use crate::{
    game::Game,
    sim::{SavedSim, TICK_HZ, Variant},
    ui::{
        BEST_MOVE, Field, clock,
        modes::{alchemy, classic, poker, tracker},
    },
};

/// All of this is needed for each way to play. The title screen, its dialogs, the saved games, the result
/// and the screen of the game are made from it.
pub struct ModeInfo {
    /// Its button in the main menu, and the line below the name of the game while the pointer is over that.
    pub label: &'static str,
    pub about: &'static str,
    /// What a saved game is stored as. If this changes, players lose theirs.
    pub key: &'static str,
    /// How far a saved game is, to choose whether to go on with it.
    pub how_far: fn(&SavedSim) -> String,
    /// The lines of the statistics that not every way to play has. They follow those that are always there.
    pub results: &'static [(&'static str, Field)],
    /// How full the bar below the board is, from 0 to 1. None if there is no such bar.
    pub progress: Option<fn(&Game) -> Option<f32>>,
    /// Whether what a move adds up to is counted beside the board. Not if there is something else in that place.
    pub has_counts: bool,
    /// In portrait, how much more room its panels need above the board than usual.
    pub headroom: f32,
    /// In landscape, how much room its panels need between the score and those counts.
    pub above_counts: f32,
}

const CLASSIC: ModeInfo = ModeInfo {
    label: "CLASSIC",
    about: "Original untimed ruleset.",
    key: "classic",
    how_far: level,
    results: &[("BEST MOVE", BEST_MOVE), ("BEST LEVEL", classic::LEVEL)],
    progress: Some(Game::level_progress),
    has_counts: true,
    headroom: 0.0,
    above_counts: 0.0,
};

const STRATAMAX: ModeInfo = ModeInfo {
    label: "STRATAMAX",
    about: "Every move costs gems. Clear more to stay in play.",
    key: "stratamax",
    how_far: level,
    results: &[("BEST MOVE", BEST_MOVE), ("BEST LEVEL", classic::LEVEL)],
    progress: Some(Game::level_progress),
    has_counts: true,
    headroom: tracker::HEADROOM,
    above_counts: tracker::ABOVE_COUNTS,
};

const POKER: ModeInfo = ModeInfo {
    label: "POKER",
    about: "Make hands from matched gems.",
    key: "poker",
    how_far: |saved| format!("Hand {}", saved.hands().unwrap_or(0) + 1),
    // Moves score nothing, so there is no best one.
    results: &[
        ("HANDS PLAYED", poker::HANDS),
        ("BEST HAND", poker::BEST_HAND),
        ("SKULLS BUSTED", poker::BUSTED),
        ("COINS FLIPPED", poker::FLIPS),
    ],
    progress: None,
    has_counts: false,
    headroom: poker::HEADROOM,
    above_counts: 0.0,
};

const BLITZ: ModeInfo = ModeInfo {
    label: "BLITZ",
    about: "1 minute of blazing matches.",
    key: "blitz",
    how_far: time_left,
    results: &[("BEST MOVE", BEST_MOVE)],
    progress: Some(Game::time_part),
    has_counts: true,
    headroom: tracker::HEADROOM,
    above_counts: tracker::ABOVE_COUNTS,
};

const ALCHEMY: ModeInfo = ModeInfo {
    label: "ALCHEMY",
    about: "Earn multiplier and time by transmuting the board.",
    key: "alchemy",
    how_far: time_left,
    results: &[
        ("BEST MOVE", BEST_MOVE),
        ("BEST MULTIPLIER", alchemy::BEST_MULTIPLIER),
    ],
    progress: Some(Game::time_part),
    has_counts: true,
    headroom: tracker::HEADROOM,
    above_counts: tracker::ABOVE_COUNTS,
};

fn level(saved: &SavedSim) -> String {
    format!("Level {}", saved.level().unwrap_or(1))
}

fn time_left(saved: &SavedSim) -> String {
    let seconds = saved.time_left().unwrap_or(0).div_ceil(TICK_HZ as u32);
    format!("{} left", clock(seconds))
}

impl Variant {
    pub fn info(self) -> &'static ModeInfo {
        match self {
            Self::Classic => &CLASSIC,
            Self::Stratamax => &STRATAMAX,
            Self::Poker => &POKER,
            Self::Blitz => &BLITZ,
            Self::Alchemy => &ALCHEMY,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::Sim;
    use std::collections::HashSet;

    #[test]
    fn each_has_a_name_and_a_place_of_its_own() {
        let count = |of: fn(&ModeInfo) -> &'static str| {
            let all: HashSet<_> = Variant::ALL.iter().map(|it| of(it.info())).collect();
            all.len()
        };
        assert_eq!(count(|info| info.label), Variant::ALL.len());
        assert_eq!(count(|info| info.key), Variant::ALL.len());
        // `SavedGame` and the demo find them by their place.
        for (place, variant) in Variant::ALL.into_iter().enumerate() {
            assert_eq!(variant as usize, place);
        }
    }

    #[test]
    fn all_that_is_shown_is_there() {
        for variant in Variant::ALL {
            let info = variant.info();
            let game = Game::new(1, variant);
            if let Some(progress) = info.progress {
                let part = progress(&game).expect("it has a bar");
                assert!((0.0..=1.0).contains(&part), "{variant:?}");
            }
            let saved = Sim::new(1, variant).save().unwrap();
            assert!(!(info.how_far)(&saved).is_empty());
        }
    }
}
