//! Erases all that is kept from one session to the next: the saved games, the leaderboard and the settings.
//! It cannot be undone, so it takes a second press of the button.

use super::{Action, Leaderboard, Perform, SavedGame};
use crate::{
    Frame,
    settings::{Kept, Settings},
};
use bevy::prelude::*;

/// A second press only counts this long after the first, in seconds. Or a double click would erase it all.
const PAUSE: f32 = 0.5;

#[derive(Resource, Default, Clone, Copy, PartialEq, Debug)]
pub enum Erasure {
    #[default]
    Idle,
    /// Pressed once, at this time.
    Asked(f32),
    Done,
    /// Something is still there.
    Failed,
}

impl Erasure {
    /// What the button says beside its label.
    pub fn describe(self) -> &'static str {
        match self {
            Self::Idle => "",
            Self::Asked(_) => "Press again",
            Self::Done => "Erased",
            Self::Failed => "Failed",
        }
    }

    /// The button was pressed. Returns whether to erase everything now.
    fn press(&mut self, now: f32) -> bool {
        match *self {
            Self::Asked(since) => now - since >= PAUSE,
            _ => {
                *self = Self::Asked(now);
                false
            }
        }
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Erasure>()
        .add_systems(Update, erase.after(Frame::Act).before(Frame::Draw));
}

fn erase(
    time: Res<Time<Real>>,
    mut actions: MessageReader<Perform>,
    mut erasure: ResMut<Erasure>,
    mut saved: ResMut<SavedGame>,
    mut leaderboard: ResMut<Leaderboard>,
    mut settings: ResMut<Settings>,
    kept: Res<Kept>,
) {
    for &Perform(action) in actions.read() {
        if action != Action::Erase {
            // Anything else calls it off.
            *erasure = Erasure::Idle;
        } else if erasure.press(time.elapsed_secs()) {
            // All of them, even if one fails.
            let results = [saved.erase(), leaderboard.erase(), kept.erase()];
            *settings = Settings::default();
            *erasure = Erasure::Done;
            for error in results.into_iter().filter_map(Result::err) {
                warn!("not everything could be erased: {error}");
                *erasure = Erasure::Failed;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{game::Game, settings::Setting, sim::Variant, store::Store};
    use std::{fs, time::Duration};

    #[test]
    fn a_second_press_erases_everything() {
        let folder = std::env::temp_dir().join(format!("openjeweled-erase-{}", std::process::id()));
        let open = |name: &str| Some(Store(folder.join(name)));
        // One that cannot be used goes as well.
        fs::create_dir_all(&folder).unwrap();
        for name in ["blitz", "scores", "settings"] {
            fs::write(folder.join(name), "nonsense").unwrap();
        }
        let mut saved = SavedGame::load(open);
        saved.keep(&Game::new(1, Variant::Classic));
        let files = || fs::read_dir(&folder).unwrap().count();
        assert_eq!(files(), 4);

        let mut app = App::new();
        app.insert_resource(saved)
            .insert_resource(Leaderboard::load(open("scores")))
            .insert_resource(Kept(open("settings")))
            .insert_resource(Settings {
                vsync: false,
                ..default()
            })
            .init_resource::<Erasure>()
            .init_resource::<Time<Real>>()
            .add_message::<Perform>()
            .add_systems(Update, erase);
        let mut act = |action, wait| {
            let mut time = app.world_mut().resource_mut::<Time<Real>>();
            time.advance_by(Duration::from_secs_f32(wait));
            app.world_mut().write_message(Perform(action));
            app.update();
            let world = app.world();
            let is_kept = world
                .resource::<SavedGame>()
                .sim(Variant::Classic)
                .is_some();
            let vsync = world.resource::<Settings>().vsync;
            (world.resource::<Erasure>().describe(), is_kept, vsync)
        };
        let asked = ("Press again", true, false);
        assert_eq!(act(Action::Erase, 1.0), asked);
        assert_eq!(act(Action::Erase, 0.1), asked, "a double click");
        let called_off = act(Action::Change(Setting::Distortion), 1.0);
        assert_eq!(called_off, ("", true, false));
        assert_eq!(act(Action::Erase, 1.0), asked);
        assert_eq!(files(), 4);
        assert_eq!(act(Action::Erase, 1.0), ("Erased", false, true));
        assert_eq!(files(), 0);
        // Nor does it fail if there is nothing left.
        act(Action::Erase, 1.0);
        assert_eq!(act(Action::Erase, 1.0), ("Erased", false, true));
        fs::remove_dir_all(folder).unwrap();
    }
}
