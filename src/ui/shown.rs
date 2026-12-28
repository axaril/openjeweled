//! When each part of the interface is on screen, and when it can be used.

use super::{dialog::Dialogs, kit::accordion::Shift};
use crate::{
    game::Game,
    sim::Variant,
    window::layout::{Orientation, visible_if},
};
use bevy::prelude::*;

/// When something is on screen.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum When {
    /// In the main menu. Visible but not usable behind its dialogs.
    Title,
    Settings,
    /// The question whether to go on with the saved game of this kind.
    Choice(Variant),
    /// Visible outside the main menu, but only usable while playing.
    InGame,
    /// The same, but only in a game of this kind.
    Playing(Variant),
    /// The same, but only in games with a time limit.
    Timed,
    /// Only in games with the bar below the board, and in those that count what a move adds up to. See
    /// `ModeInfo`.
    Progressing,
    Counting,
    /// With a speed bonus, and so with the bar for it.
    Speeding,
    ReplayOffered,
    Replaying,
    Menu,
    /// The result of any game.
    Over,
    /// The same, but only if it [`fits`](When::fits).
    Result {
        /// Whether there is a replay of the best move.
        has_replay: bool,
        /// If it is only for one way to play.
        only: Option<Variant>,
    },
    /// The dialog of debug mode.
    Debug,
}

impl When {
    pub fn on(self, on: Orientation) -> Shown {
        Shown { when: self, on }
    }

    pub fn holds(self, game: &Game) -> bool {
        match self {
            When::Title => game.is_at_title(),
            When::Settings => game.is_in_settings(),
            When::Choice(variant) => game.choosing() == Some(variant),
            When::InGame => !game.is_at_title(),
            When::Playing(variant) => !game.is_at_title() && game.variant() == variant,
            When::Timed => !game.is_at_title() && game.seconds_left().is_some(),
            When::Progressing => !game.is_at_title() && game.variant().info().progress.is_some(),
            When::Counting => !game.is_at_title() && game.variant().info().has_counts,
            When::Speeding => !game.is_at_title() && game.visible_sim().speed_bonus() > 0,
            When::ReplayOffered => game.replay_offered(),
            When::Replaying => game.is_replaying(),
            When::Menu => game.is_paused(),
            When::Over => game.is_over(),
            When::Result { .. } => game.is_over() && self.fits(game),
            When::Debug => game.is_debugging(),
        }
    }

    /// Whether this is about a game like this one, on screen or not. A dialog that goes away still has to know.
    pub fn fits(self, game: &Game) -> bool {
        match self {
            When::Result { has_replay, only } => {
                has_replay == game.has_best_replay()
                    && only.is_none_or(|variant| variant == game.variant())
            }
            _ => true,
        }
    }
}

/// When something is on screen, and in which orientation. Everything is there once for each.
/// Buttons need one, and only work while shown.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub struct Shown {
    pub when: When,
    pub on: Orientation,
}

impl Shown {
    pub fn now(self, game: &Game, orientation: Orientation) -> bool {
        self.on == orientation && self.when.holds(game)
    }

    pub fn usable(self, game: &Game, orientation: Orientation) -> bool {
        let is_covered = match self.when {
            When::InGame => !game.is_playing(),
            When::Title => game.is_in_settings() || game.choosing().is_some(),
            _ => false,
        };
        self.now(game, orientation) && !is_covered
    }
}

pub fn show_and_hide(
    game: Res<Game>,
    orientation: Res<Orientation>,
    dialogs: Res<Dialogs>,
    mut items: Query<(&Shown, Option<&Shift>, &mut Visibility)>,
) {
    for (shown, shift, mut visibility) in &mut items {
        let is_shown = match dialogs.progress(shown.when) {
            // Also while it goes away.
            Some(progress) => {
                shown.on == *orientation
                    && progress > 0.0
                    && shown.when.fits(&game)
                    && shift.is_none_or(|shift| !shift.is_hidden)
            }
            None => shown.now(&game, *orientation),
        };
        visibility.set_if_neq(visible_if(is_shown));
    }
}
