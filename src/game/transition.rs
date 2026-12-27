//! Going from one scene to another: the picture closes over the old one, then the new one takes its
//! place, and the picture opens again. `graphics/effects/screen/portal.rs` draws it.

use super::Action;
use bevy::prelude::*;

/// How long the picture takes to close and to open, in seconds.
const CLOSE: f32 = 0.5;
const OPEN: f32 = 0.9;
/// The new game waits until no more than this is left of the transition, so that its gems are seen
/// to drop in.
const CLEAR: f32 = 0.3;

/// An [`Action`] that is to be carried out now. Most are at once, but those that lead to another
/// scene only once the picture has closed.
#[derive(Message, Clone, Copy)]
pub struct Perform(pub Action);

/// What a transition looks like, see [`Action::transition`].
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[allow(dead_code)]
pub enum Style {
    /// A giant gem swells and refracts the picture, and its facets turn to the next one as it passes.
    #[default]
    Gem,
    /// A whirl that sucks the picture in.
    Whirl,
    /// A rush forwards.
    Rush,
    /// The whirl turns the other way.
    Unwind,
}

#[derive(Resource, Default)]
pub struct Transition {
    /// What leads to the next scene, while the picture closes.
    pending: Option<Action>,
    style: Style,
    /// From 0, for an untouched picture, to 1, when nothing of it is left.
    amount: f32,
}

impl Transition {
    pub fn style(&self) -> Style {
        self.style
    }

    pub fn amount(&self) -> f32 {
        self.amount
    }

    /// Whether the old scene is on its way out. Nothing can be chosen meanwhile.
    pub fn is_closing(&self) -> bool {
        self.pending.is_some()
    }

    /// A level change keeps the same game and its music.
    pub fn is_leaving_game(&self) -> bool {
        matches!(self.pending, Some(Action::MainMenu | Action::NewGame))
    }

    /// Whether too little of the game is seen for it to go on.
    pub fn is_covering(&self) -> bool {
        self.amount > CLEAR
    }

    /// Go a little further. Returns what to do once the picture has closed.
    fn advance(&mut self, dt: f32) -> Option<Action> {
        if self.pending.is_none() {
            self.amount = (self.amount - dt / OPEN).max(0.0);
            return None;
        }
        self.amount = (self.amount + dt / CLOSE).min(1.0);
        self.pending.take_if(|_| self.amount >= 1.0)
    }
}

impl Action {
    /// How the picture goes from one scene to the next, if this leads to another.
    fn transition(self) -> Option<Style> {
        match self {
            Self::NextLevel => Some(Style::Whirl),
            _ => self.changes_scene().then_some(Style::Gem),
        }
    }

    /// Whether this leads to another scene, or to another board.
    pub fn changes_scene(self) -> bool {
        matches!(
            self,
            Self::Play(_) | Self::StartOver(_) | Self::NewGame | Self::MainMenu | Self::NextLevel
        )
    }
}

/// Let actions through, but hold back those that lead to another scene until the picture has closed.
pub(super) fn direct(
    time: Res<Time>,
    mut transition: ResMut<Transition>,
    mut asked: MessageReader<Action>,
    mut perform: MessageWriter<Perform>,
) {
    for &action in asked.read() {
        if transition.is_closing() {
            // Too late to choose something else.
        } else if let Some(style) = action.transition() {
            transition.pending = Some(action);
            transition.style = style;
        } else {
            perform.write(Perform(action));
        }
    }
    if transition.is_closing() || transition.amount > 0.0 {
        perform.write_batch(transition.advance(time.delta_secs()).map(Perform));
    }
}

/// For systems that take what the player chooses.
pub fn is_not_closing(transition: Res<Transition>) -> bool {
    !transition.is_closing()
}

/// For systems that need the game to be seen.
pub(super) fn is_not_covering(transition: Res<Transition>) -> bool {
    !transition.is_covering()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scene_changes_once_when_the_picture_has_closed() {
        let mut transition = Transition {
            pending: Some(Action::MainMenu),
            ..default()
        };
        let dt = 1.0 / 60.0;
        let mut changes = 0;
        let mut before = 0.0;
        for _ in 0..((CLOSE + OPEN) / dt) as u32 + 3 {
            let was_closing = transition.is_closing();
            if transition.advance(dt).is_some() {
                changes += 1;
                assert_eq!(transition.amount(), 1.0);
                assert!(transition.is_covering());
            }
            assert_eq!(transition.amount() > before, was_closing);
            before = transition.amount();
            if before == 0.0 {
                break;
            }
        }
        assert_eq!((changes, transition.amount()), (1, 0.0));
        assert!(!transition.is_covering());
    }
}
