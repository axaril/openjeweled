//! Keeps a game of classic and one of twist from one session to the next: in files, or on the web in the storage
//! of the browser. What is saved is always a board at rest, see [`SavedSim`].

use crate::{
    game::Game,
    sim::{SavedSim, Variant},
};
use bevy::{prelude::*, time::common_conditions::on_real_timer};
use serde::{Deserialize, Serialize};
use std::time::Duration;
use store::Store;

/// Raise this when a change gives what is saved another meaning. Older games are then ignored.
const VERSION: u32 = 2;
/// How often to look for something new to save. A web page is not told when it is closed, so no more
/// than this is lost.
const INTERVAL: Duration = Duration::from_secs(1);

/// What is written, with a [`SavedSim`] or a reference to one.
#[derive(Serialize, Deserialize)]
struct Save<S> {
    version: u32,
    sim: S,
}

/// The ways to play that are kept, and what each is stored as.
const KEPT: [(Variant, &str); 2] = [(Variant::Classic, "classic"), (Variant::Twist, "twist")];

/// The games to go on with, one for each way to play that is kept.
#[derive(Resource)]
pub struct SavedGame([Slot; KEPT.len()]);

struct Slot {
    variant: Variant,
    sim: Option<SavedSim>,
    /// Without one, the game is only remembered until the program ends.
    store: Option<Store>,
}

/// Nothing is saved, and nothing will be stored.
impl Default for SavedGame {
    fn default() -> Self {
        Self::load(|_| None)
    }
}

impl SavedGame {
    /// `open` gives the store with a name.
    fn load(open: impl Fn(&str) -> Option<Store>) -> Self {
        Self(KEPT.map(|(variant, name)| {
            let store = open(name);
            let sim = store.as_ref().and_then(Store::read).and_then(|text| {
                parse(&text)
                    .inspect_err(|error| warn!("the saved game cannot be used: {error}"))
                    .ok()
            });
            Slot {
                variant,
                sim,
                store,
            }
        }))
    }

    /// The game of this kind to go on with, if there is one.
    pub fn sim(&self, variant: Variant) -> Option<&SavedSim> {
        let slot = self.0.iter().find(|slot| slot.variant == variant)?;
        slot.sim.as_ref()
    }

    /// Save the game that is being played, in place of the last of its kind. Does nothing if it is not one to
    /// save, or nothing has changed. A game that is over is forgotten.
    pub fn keep(&mut self, game: &Game) {
        let variant = game.variant();
        if let Some(slot) = self.0.iter_mut().find(|slot| slot.variant == variant) {
            slot.keep(game);
        }
    }
}

impl Slot {
    fn keep(&mut self, game: &Game) {
        if game.is_used_up() {
            if self.sim.take().is_some()
                && let Some(store) = &self.store
                && let Err(error) = store.clear()
            {
                warn!("the saved game could not be deleted: {error}");
            }
            return;
        }
        let Some(sim) = game.save().filter(|sim| self.sim.as_ref() != Some(sim)) else {
            return;
        };
        if let Some(store) = &self.store
            && let Err(error) = write(&sim).and_then(|text| store.write(&text))
        {
            warn!("the game could not be saved: {error}");
        }
        self.sim = Some(sim);
    }
}

fn write(sim: &SavedSim) -> Result<String, String> {
    let version = VERSION;
    ron::to_string(&Save { version, sim }).map_err(|error| error.to_string())
}

fn parse(text: &str) -> Result<SavedSim, String> {
    let save: Save<SavedSim> = ron::from_str(text).map_err(|error| error.to_string())?;
    if save.version != VERSION {
        return Err(format!("it has version {}", save.version));
    }
    if !save.sim.is_sound() {
        return Err("it has gems or a level that cannot be".into());
    }
    Ok(save.sim)
}

pub fn plugin(app: &mut App) {
    app.insert_resource(SavedGame::load(Store::open))
        .add_systems(
            Last,
            keep.run_if(on_real_timer(INTERVAL).or_else(on_message::<AppExit>)),
        );
}

fn keep(game: Res<Game>, mut saved: ResMut<SavedGame>) {
    saved.keep(&game);
}

#[cfg(not(target_arch = "wasm32"))]
mod store {
    use std::{env, fs, path::PathBuf};

    /// The file that holds the game.
    pub struct Store(pub PathBuf);

    impl Store {
        /// In the folder for the data of programs, if there is one.
        pub fn open(name: &str) -> Option<Self> {
            let folder = |name| {
                env::var_os(name)
                    .map(PathBuf::from)
                    .filter(|path| path.is_absolute())
            };
            let data = if cfg!(windows) {
                folder("APPDATA")
            } else if cfg!(target_os = "macos") {
                folder("HOME").map(|home| home.join("Library/Application Support"))
            } else {
                folder("XDG_DATA_HOME").or_else(|| Some(folder("HOME")?.join(".local/share")))
            };
            Some(Self(
                data?.join("openjeweled").join(name).with_extension("ron"),
            ))
        }

        pub fn read(&self) -> Option<String> {
            fs::read_to_string(&self.0).ok()
        }

        /// By way of a second file, so that a crash halfway leaves the old one whole.
        pub fn write(&self, text: &str) -> Result<(), String> {
            let new = self.0.with_extension("new");
            let folder = self.0.parent().ok_or("it has no folder")?;
            fs::create_dir_all(folder)
                .and_then(|()| fs::write(&new, text))
                .and_then(|()| fs::rename(&new, &self.0))
                .map_err(|error| error.to_string())
        }

        pub fn clear(&self) -> Result<(), String> {
            fs::remove_file(&self.0).map_err(|error| error.to_string())
        }
    }
}

#[cfg(target_arch = "wasm32")]
mod store {
    use web_sys::Storage;

    /// A key in the storage of the browser.
    pub struct Store(String);

    impl Store {
        pub fn open(name: &str) -> Option<Self> {
            storage().map(|_| Self(format!("openjeweled.{name}")))
        }

        pub fn read(&self) -> Option<String> {
            storage()?.get_item(&self.0).ok()?
        }

        pub fn write(&self, text: &str) -> Result<(), String> {
            storage()
                .ok_or("there is no storage")?
                .set_item(&self.0, text)
                .map_err(|error| format!("{error:?}"))
        }

        pub fn clear(&self) -> Result<(), String> {
            storage()
                .ok_or("there is no storage")?
                .remove_item(&self.0)
                .map_err(|error| format!("{error:?}"))
        }
    }

    /// None if the browser does not allow it.
    fn storage() -> Option<Storage> {
        web_sys::window()?.local_storage().ok()?
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Mode;
    use crate::sim::{Event, Sim};

    fn new_sim(seed: u64) -> SavedSim {
        Sim::new(seed, Variant::Classic).save().unwrap()
    }

    /// Saved at all sorts of moments, with gems swapping, falling and going off.
    #[test]
    fn a_saved_game_is_what_the_live_one_comes_to() {
        let (mut busy, mut detonating) = (0, 0);
        for seed in 0..10 {
            let variant = if seed < 5 {
                Variant::Classic
            } else {
                Variant::Twist
            };
            let mut sim = Sim::new(seed, variant);
            for tick in 0..10_000 {
                if tick % 17 == 0
                    && let Some(swap) = sim.suggest_move()
                {
                    sim.play(swap);
                }
                sim.step();
                if tick % 97 == 0 {
                    busy += u32::from(!sim.is_settled());
                    detonating += u32::from(sim.is_detonating());
                    let saved = sim.save().unwrap();
                    assert!(saved.score >= sim.score);
                    assert_eq!(parse(&write(&saved).unwrap()).as_ref(), Ok(&saved));
                    // Its gems drop in, and then stay as they are.
                    let mut restored = Sim::restore(&saved, variant);
                    assert!(!restored.is_settled());
                    assert_eq!(restored.save().as_ref(), Some(&saved));
                    let is_landing =
                        |event: &Event| matches!(event, Event::Landed | Event::NoMoves);
                    assert!((0..200).all(|_| restored.step().iter().all(is_landing)));
                    assert!(restored.is_settled());
                    assert_eq!(restored.save().as_ref(), Some(&saved));
                }
            }
            let saved = sim.save().unwrap();
            for _ in 0..5_000 {
                sim.step();
            }
            assert_eq!(sim.score, saved.score, "the live game ends up the same");
            assert_eq!(sim.save(), Some(saved));
        }
        assert!(busy > 0 && detonating > 0);
    }

    #[test]
    fn what_cannot_be_used_is_refused() {
        let text = write(&new_sim(1)).unwrap();
        assert!(parse(&text).is_ok());
        assert!(parse("").is_err());
        assert!(parse(&text[..text.len() / 2]).is_err());
        assert!(parse(&text.replacen("version:2", "version:1", 1)).is_err());
        assert!(parse(&text.replacen("(0,None)", "(7,None)", 1)).is_err());
        assert!(parse(&text.replacen("level:1", "level:0", 1)).is_err());
        assert!(parse(&text.replacen("progress:0", "progress:2499", 1)).is_ok());
        assert!(parse(&text.replacen("progress:0", "progress:2500", 1)).is_err());
        assert!(Sim::new(1, Variant::Blitz).save().is_none());
    }

    #[test]
    fn a_game_is_there_again_in_the_next_session() {
        let folder = std::env::temp_dir().join(format!("openjeweled-test-{}", std::process::id()));
        let session = || SavedGame::load(|name| Some(Store(folder.join("deeper").join(name))));
        let classic = Variant::Classic;
        assert!(session().sim(classic).is_none());
        for seed in [1, 2] {
            session().keep(&Game::new(seed, Variant::Classic));
            assert_eq!(session().sim(classic), Some(&new_sim(seed)));
        }
        // Each way to play has a game of its own.
        assert!(session().sim(Variant::Twist).is_none());
        let twist = Game::new(5, Variant::Twist);
        session().keep(&twist);
        assert_eq!(session().sim(Variant::Twist), twist.save().as_ref());
        // Neither of these takes its place.
        session().keep(&Game::new(3, Variant::Blitz));
        session().keep(&Game::at_title(3));
        assert_eq!(session().sim(classic), Some(&new_sim(2)));
        // One that is over is not there again.
        let mut over = Game::new(4, Variant::Classic);
        over.mode = Mode::Over;
        for _ in 0..2 {
            session().keep(&over);
            assert!(session().sim(classic).is_none());
        }
        assert!(session().sim(Variant::Twist).is_some());
        std::fs::remove_dir_all(folder).unwrap();
    }
}
