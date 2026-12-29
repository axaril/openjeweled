//! Keeps a game of each way to play from one session to the next: in files, or on the web in the
//! storage of the browser. What is saved is always a board at rest, see [`SavedSim`].

use crate::{
    game::{Action, Game},
    sim::{OldSavedSim, SavedSim, Variant},
    store::Store,
};
use bevy::{prelude::*, time::common_conditions::on_real_timer};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::time::Duration;

/// Raise this when a change gives what is saved another meaning. Older games are then ignored,
/// unless `parse` can still read them.
const VERSION: u32 = 3;
/// Only classic was saved, see [`OldSavedSim`].
const CLASSIC_ONLY: u32 = 2;
/// How often to look for something new to save. A web page is not told when it is closed, so no more
/// than this is lost.
const INTERVAL: Duration = Duration::from_secs(1);

/// What is written, with a [`SavedSim`] or a reference to one.
#[derive(Serialize, Deserialize)]
struct Save<S> {
    version: u32,
    /// See [`Game::scenery`]. Games from before there was one do without.
    #[serde(default)]
    scenery: u64,
    sim: S,
}

/// The version on its own, as the rest depends on it.
#[derive(Deserialize)]
struct Version {
    version: u32,
}

/// The games to go on with: no more than one of each way to play.
#[derive(Resource, Default)]
pub struct SavedGame([Slot; Variant::ALL.len()]);

/// The game of one way to play, if there is one.
#[derive(Default)]
struct Slot {
    sim: Option<SavedSim>,
    scenery: u64,
    /// Without one, the game is only remembered until the program ends.
    store: Option<Store>,
}

impl SavedGame {
    /// `open` finds the place for the game with a name.
    pub(super) fn load(open: impl Fn(&'static str) -> Option<Store>) -> Self {
        Self(Variant::ALL.map(|variant| Slot::load(open(variant.info().key), variant)))
    }

    pub fn sim(&self, variant: Variant) -> Option<&SavedSim> {
        self.0[variant as usize].sim.as_ref()
    }

    /// The game to go on with, if there is one.
    pub fn resume(&self, variant: Variant) -> Option<Game> {
        let slot = &self.0[variant as usize];
        Some(Game::resume(slot.sim.as_ref()?, slot.scenery))
    }

    /// What choosing this way to play leads to: a new game at once, or a question if there is one to go on with.
    pub fn choose(&self, variant: Variant) -> Action {
        if self.sim(variant).is_some() {
            Action::Choose(variant)
        } else {
            Action::Play(variant)
        }
    }

    /// Save the game that is being played, in place of the last of its kind. Does nothing if there is
    /// none, or nothing has changed. A game that is over is forgotten.
    pub fn keep(&mut self, game: &Game) {
        self.0[game.variant() as usize].keep(game);
    }

    /// Forget all games, also any that could not be used.
    pub(super) fn erase(&mut self) -> Result<(), String> {
        let results = self.0.each_mut().map(|slot| {
            slot.sim = None;
            slot.store.as_ref().map_or(Ok(()), Store::clear)
        });
        results.into_iter().collect()
    }
}

impl Slot {
    fn load(store: Option<Store>, variant: Variant) -> Self {
        let saved = store.as_ref().and_then(Store::read).and_then(|text| {
            parse(&text, variant)
                .inspect_err(|error| warn!("the saved game cannot be used: {error}"))
                .ok()
        });
        let (sim, scenery) = saved.unzip();
        Self {
            sim,
            scenery: scenery.unwrap_or_default(),
            store,
        }
    }

    fn keep(&mut self, game: &Game) {
        if game.has_ended() {
            if self.sim.take().is_some()
                && let Some(store) = &self.store
                && let Err(error) = store.clear()
            {
                warn!("the saved game could not be deleted: {error}");
            }
            return;
        }
        let scenery = game.scenery();
        let is_new = |sim: &SavedSim| self.sim.as_ref() != Some(sim) || self.scenery != scenery;
        let Some(sim) = game.save().filter(is_new) else {
            return;
        };
        if let Some(store) = &self.store
            && let Err(error) = write(&sim, scenery).and_then(|text| store.write(&text))
        {
            warn!("the game could not be saved: {error}");
        }
        self.sim = Some(sim);
        self.scenery = scenery;
    }
}

fn write(sim: &SavedSim, scenery: u64) -> Result<String, String> {
    let version = VERSION;
    ron::to_string(&Save {
        version,
        scenery,
        sim,
    })
    .map_err(|error| error.to_string())
}

/// The game, and its scenery.
fn parse(text: &str, variant: Variant) -> Result<(SavedSim, u64), String> {
    let (sim, scenery) = match read::<Version>(text)?.version {
        VERSION => {
            let save = read::<Save<SavedSim>>(text)?;
            (save.sim, save.scenery)
        }
        CLASSIC_ONLY => (read::<Save<OldSavedSim>>(text)?.sim.into(), 0),
        version => return Err(format!("it has version {version}")),
    };
    if sim.variant() != variant {
        return Err("it is of another kind".into());
    }
    if !sim.is_sound() {
        return Err("it has something that cannot be".into());
    }
    Ok((sim, scenery))
}

fn read<T: DeserializeOwned>(text: &str) -> Result<T, String> {
    ron::from_str(text).map_err(|error| error.to_string())
}

pub fn plugin(app: &mut App) {
    app.insert_resource(SavedGame::load(Store::open))
        .add_systems(
            Last,
            keep.run_if(on_real_timer(INTERVAL).or_else(on_message::<AppExit>)),
        );
}

pub(super) fn keep(game: Res<Game>, mut saved: ResMut<SavedGame>) {
    saved.keep(&game);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Mode;
    use crate::sim::{Event, Sim, Stage};

    fn parse_as(text: &str, variant: Variant) -> Result<SavedSim, String> {
        super::parse(text, variant).map(|(sim, _)| sim)
    }

    fn parse(text: &str) -> Result<SavedSim, String> {
        parse_as(text, Variant::Classic)
    }

    fn write(sim: &SavedSim) -> Result<String, String> {
        super::write(sim, 5)
    }

    fn new_sim(seed: u64) -> SavedSim {
        Sim::new(seed, Variant::Classic).save().unwrap()
    }

    /// Saved at all sorts of moments, with gems swapping, falling and going off.
    #[test]
    fn a_saved_game_is_what_the_live_one_comes_to() {
        let (mut busy, mut detonating, mut ended) = (0, 0, 0);
        let games = Variant::ALL.map(|variant| (0..5).map(move |seed| (seed, variant)));
        for (seed, variant) in games.into_iter().flatten() {
            let mut sim = Sim::new(seed, variant);
            for tick in 0..10_000 {
                if tick % 17 == 0
                    && let Some(swap) = sim.suggest_move()
                {
                    sim.swap(swap);
                }
                sim.step();
                if tick % 97 == 0 {
                    busy += u32::from(!sim.is_settled());
                    detonating += u32::from(sim.is_detonating());
                    let saved = sim.save().unwrap();
                    assert!(saved.score >= sim.score);
                    assert_eq!(
                        parse_as(&write(&saved).unwrap(), variant).as_ref(),
                        Ok(&saved)
                    );
                    // Its gems are in place, and stay as they are.
                    let mut restored = Sim::restore(&saved);
                    assert!(restored.is_settled());
                    assert_eq!(restored.save().as_ref(), Some(&saved));
                    assert_eq!(restored.time_left(), saved.time_left());
                    // A clock waits for the start, unless there is only the ending left.
                    ended += u32::from(
                        restored.stage() != Stage::Starting && variant != Variant::Classic,
                    );
                    while restored.stage() == Stage::Starting {
                        assert_eq!(restored.save().as_ref(), Some(&saved));
                        let events = restored.step();
                        assert!(events.is_empty() || events == [Event::Started]);
                    }
                    if variant == Variant::Classic {
                        let is_end = |event: &Event| *event == Event::NoMoves;
                        assert!((0..200).all(|_| restored.step().iter().all(is_end)));
                        assert_eq!(restored.save().as_ref(), Some(&saved));
                    }
                }
            }
            if variant != Variant::Classic {
                continue;
            }
            let saved = sim.save().unwrap();
            for _ in 0..5_000 {
                sim.step();
            }
            assert_eq!(sim.score, saved.score, "the live game ends up the same");
            assert_eq!(sim.save(), Some(saved));
        }
        assert!(busy > 0 && detonating > 0 && ended > 0);
    }

    #[test]
    fn what_cannot_be_used_is_refused() {
        let text = write(&new_sim(1)).unwrap();
        assert!(parse(&text).is_ok());
        assert!(parse("").is_err());
        assert!(parse(&text[..text.len() / 2]).is_err());
        assert!(parse(&text.replacen("version:3", "version:1", 1)).is_err());
        assert!(parse(&text.replacen("(0,None)", "(7,None)", 1)).is_err());
        assert!(parse(&text.replacen("level:1", "level:0", 1)).is_err());
        assert!(parse(&text.replacen("progress:0", "progress:2499", 1)).is_ok());
        assert!(parse(&text.replacen("progress:0", "progress:2500", 1)).is_err());

        let blitz = write(&Sim::new(1, Variant::Blitz).save().unwrap()).unwrap();
        assert!(parse_as(&blitz, Variant::Blitz).is_ok());
        assert!(parse_as(&blitz, Variant::Classic).is_err(), "misplaced");
        let refused = |from: &str, to: &str| {
            assert!(blitz.contains(from), "{from}");
            parse_as(&blitz.replacen(from, to, 1), Variant::Blitz).is_err()
        };
        assert!(refused("time_left:7200", "time_left:7201"));
        assert!(refused("charge:0.0", "charge:NaN"));
        assert!(refused("charge:0.0", "charge:1.5"));
        assert!(refused("matched:(None", "matched:(Some(1)"));
        assert!(refused("blaze:0", "blaze:961"));
        assert!(refused("multiplier:1", "multiplier:0"));
        assert!(refused("multiplier:1", "multiplier:11"));
        assert!(refused("matches:0", "matches:8"));
        let alchemy = write(&Sim::new(1, Variant::Alchemy).save().unwrap()).unwrap();
        assert!(parse_as(&alchemy, Variant::Alchemy).is_ok());
        let gold = alchemy.replace("Base", "Gold");
        assert!(parse_as(&gold, Variant::Alchemy).is_err());

        let stratamax = write(&Sim::new(1, Variant::Stratamax).save().unwrap()).unwrap();
        assert!(parse_as(&stratamax, Variant::Stratamax).is_ok());
        for (from, to) in [("level:1", "level:0"), ("progress:0", "progress:2500")] {
            assert!(stratamax.contains(from), "{from}");
            let text = stratamax.replacen(from, to, 1);
            assert!(parse_as(&text, Variant::Stratamax).is_err(), "{to}");
        }

        let poker = write(&Sim::new(1, Variant::Poker).save().unwrap()).unwrap();
        assert!(parse_as(&poker, Variant::Poker).is_ok());
        for (from, to) in [
            ("skulls:0", "skulls:7"),
            ("fill:0", "fill:100"),
            ("countdown:1000", "countdown:0"),
            ("countdown:1000", "countdown:1001"),
            ("is_doomed:false", "is_doomed:true"),
            ("phase:Dealing", "phase:Showing(3)"),
            ("phase:Dealing", "phase:Lost(0)"),
        ] {
            assert!(poker.contains(from), "{from}");
            let text = poker.replacen(from, to, 1);
            assert!(parse_as(&text, Variant::Poker).is_err(), "{to}");
        }
    }

    #[test]
    fn a_game_without_scenery_can_still_be_used() {
        let saved = new_sim(1);
        let text = write(&saved).unwrap();
        let old = text.replacen("scenery:5,", "", 1);
        assert_ne!(old, text);
        assert_eq!(
            super::parse(&text, Variant::Classic),
            Ok((saved.clone(), 5))
        );
        assert_eq!(super::parse(&old, Variant::Classic), Ok((saved, 0)));
    }

    /// From before other ways to play were saved.
    #[test]
    fn an_older_game_of_classic_can_still_be_used() {
        let saved = new_sim(1);
        let text = write(&saved).unwrap();
        let old = text.replacen("version:3", "version:2", 1).replacen(
            "rules:Classic(level:1,progress:0)",
            "level:1,progress:0",
            1,
        );
        assert!(!old.contains("rules"));
        assert_eq!(parse(&old), Ok(saved));
    }

    /// From before blitz had a multiplier.
    #[test]
    fn an_older_game_of_blitz_can_still_be_used() {
        let saved = Sim::new(1, Variant::Blitz).save().unwrap();
        let text = write(&saved).unwrap();
        let combo = ",combo:Some((multiplier:1,matches:0,has_slipped:false))";
        assert!(text.contains(combo), "{text}");
        let old = parse_as(&text.replacen(combo, "", 1), Variant::Blitz).unwrap();
        assert_eq!(Sim::restore(&old).save(), Some(saved));
    }

    /// The clock, the streak and the tiles are those of the moment it was saved.
    #[test]
    fn a_timed_game_goes_on_with_all_it_had() {
        let mut sim = Sim::new(3, Variant::Alchemy);
        while !(sim.is_blazing() && sim.is_settled() && sim.multiplier() > Some(1)) {
            if let Some(swap) = sim.suggest_move() {
                sim.swap(swap);
            }
            assert!(!sim.step().contains(&Event::GameOver));
        }
        let mut live = sim.clone();
        while live.active_moves().next().is_some() || !live.is_settled() {
            live.step();
        }
        let restored = Sim::restore(&sim.save().unwrap());
        let state = |sim: &Sim| {
            let tiles: Vec<_> = crate::sim::positions().map(|p| sim.metal(p)).collect();
            let speed = (sim.speed_bonus(), sim.ignition(), sim.is_blazing());
            (sim.score, sim.time_left(), sim.multiplier(), speed, tiles)
        };
        assert_eq!(state(&restored), state(&live));
        assert!(restored.is_blazing());
    }

    #[test]
    fn a_game_is_there_again_in_the_next_session() {
        let folder = std::env::temp_dir().join(format!("begilded-test-{}", std::process::id()));
        let session = || SavedGame::load(|name| Some(Store(folder.join("deeper").join(name))));
        let new_sim = |seed, variant| Sim::new(seed, variant).save().unwrap();
        for variant in Variant::ALL {
            assert!(session().sim(variant).is_none());
            for seed in [1, 2] {
                session().keep(&Game::new(seed, variant));
                assert_eq!(session().sim(variant), Some(&new_sim(seed, variant)));
                let resumed = session().resume(variant).unwrap();
                assert_eq!(resumed.scenery(), seed, "it looks the same");
            }
        }
        // None has taken the place of another, and nor does the one behind the main menu.
        session().keep(&Game::at_title(3));
        for variant in Variant::ALL {
            assert_eq!(session().sim(variant), Some(&new_sim(2, variant)));
        }
        // One that is over is not there again.
        for (done, variant) in Variant::ALL.into_iter().enumerate() {
            let mut over = Game::new(4, variant);
            over.mode = Mode::Over;
            for _ in 0..2 {
                session().keep(&over);
                let left = Variant::ALL.map(|variant| session().sim(variant).is_some());
                assert_eq!(left, std::array::from_fn(|index| index > done));
            }
        }
        std::fs::remove_dir_all(folder).unwrap();
    }
}
