//! The leaderboard: the best scores of each way to play, kept from one session to the next.

use super::{Game, SavedGame, SimEvent, save};
use crate::{
    Frame,
    sim::{Event, Variant},
    store::Store,
};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

/// What it is stored as.
const NAME: &str = "scores";
/// How many scores there are of each way to play.
pub const PLACES: usize = 10;

/// The best scores of each way to play, best first. Any that are missing in what is stored are empty.
#[derive(Serialize, Deserialize, Clone, PartialEq, Default, Debug)]
#[serde(default)]
struct Scores {
    classic: Vec<u32>,
    stratamax: Vec<u32>,
    poker: Vec<u32>,
    blitz: Vec<u32>,
    alchemy: Vec<u32>,
    /// Whether a coin was ever flipped in poker. The first flip of all goes well.
    has_flipped: bool,
}

impl Scores {
    fn of(&self, variant: Variant) -> &Vec<u32> {
        match variant {
            Variant::Classic => &self.classic,
            Variant::Stratamax => &self.stratamax,
            Variant::Poker => &self.poker,
            Variant::Blitz => &self.blitz,
            Variant::Alchemy => &self.alchemy,
        }
    }

    fn of_mut(&mut self, variant: Variant) -> &mut Vec<u32> {
        match variant {
            Variant::Classic => &mut self.classic,
            Variant::Stratamax => &mut self.stratamax,
            Variant::Poker => &mut self.poker,
            Variant::Blitz => &mut self.blitz,
            Variant::Alchemy => &mut self.alchemy,
        }
    }

    /// Scores read from a file may be in any order.
    fn parse(text: &str) -> Result<Self, String> {
        let mut scores: Self = ron::from_str(text).map_err(|error| error.to_string())?;
        for variant in Variant::ALL {
            let list = scores.of_mut(variant);
            list.sort_unstable_by(|a, b| b.cmp(a));
            list.truncate(PLACES);
        }
        Ok(scores)
    }
}

#[derive(Resource, Default)]
pub struct Leaderboard {
    scores: Scores,
    /// The place of the game that was over last, from 0, if it got one.
    latest: Option<usize>,
    /// Without one, the scores are only remembered until the program ends.
    store: Option<Store>,
}

impl Leaderboard {
    pub(super) fn load(store: Option<Store>) -> Self {
        let scores = store.as_ref().and_then(Store::read).and_then(|text| {
            Scores::parse(&text)
                .inspect_err(|error| warn!("the leaderboard cannot be used: {error}"))
                .ok()
        });
        Self {
            scores: scores.unwrap_or_default(),
            latest: None,
            store,
        }
    }

    /// The score in a place, from 0, if there are that many.
    pub fn score(&self, variant: Variant, place: usize) -> Option<u32> {
        self.scores.of(variant).get(place).copied()
    }

    /// See the field.
    pub fn latest(&self) -> Option<usize> {
        self.latest
    }

    /// Forget all scores.
    pub(super) fn erase(&mut self) -> Result<(), String> {
        self.scores = Scores::default();
        self.latest = None;
        self.store.as_ref().map_or(Ok(()), Store::clear)
    }

    /// Give the score of a game that is over its place, below any that are the same.
    fn enter(&mut self, variant: Variant, score: u32) {
        let list = self.scores.of_mut(variant);
        let place = list.partition_point(|&other| other >= score);
        self.latest = (score > 0 && place < PLACES).then_some(place);
        if self.latest.is_none() {
            return;
        }
        list.insert(place, score);
        list.truncate(PLACES);
        self.write();
    }

    /// Remember that a coin was flipped.
    fn note_flip(&mut self) {
        if !self.scores.has_flipped {
            self.scores.has_flipped = true;
            self.write();
        }
    }

    fn write(&self) {
        if let Some(store) = &self.store
            && let Err(error) = ron::to_string(&self.scores)
                .map_err(|error| error.to_string())
                .and_then(|text| store.write(&text))
        {
            warn!("the leaderboard could not be saved: {error}");
        }
    }
}

pub fn plugin(app: &mut App) {
    app.insert_resource(Leaderboard::load(Store::open(NAME)))
        .add_systems(Update, favor.after(Frame::Act).before(Frame::Draw))
        .add_systems(Last, enter.before(save::keep));
}

/// The first coin that is ever flipped comes up with a clover.
fn favor(mut game: ResMut<Game>, leaderboard: Res<Leaderboard>) {
    let is_new = |game: &Game| {
        let poker = game.visible_sim().poker();
        poker.is_some_and(|poker| poker.flips() == 0 && poker.odds() != 1)
    };
    if !leaderboard.scores.has_flipped && is_new(&game) {
        game.favor();
    }
}

/// Enter each game once, as it ends. The saved game goes at the same time, or going on with it would
/// end it, and enter it, again.
fn enter(
    mut events: MessageReader<SimEvent>,
    game: Res<Game>,
    mut leaderboard: ResMut<Leaderboard>,
    mut saved: ResMut<SavedGame>,
) {
    let mut has_ended = false;
    for SimEvent(event) in events.read() {
        match event {
            Event::GameOver => has_ended = true,
            Event::CoinFlipped => leaderboard.note_flip(),
            _ => {}
        }
    }
    if has_ended && game.is_over() {
        leaderboard.enter(game.variant(), game.score());
        saved.keep(&game);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{game::step, sim::TICK_HZ};

    #[test]
    fn the_ten_best_scores_are_kept_in_order() {
        let mut board = Leaderboard::default();
        board.enter(Variant::Classic, 0);
        assert_eq!(
            (board.latest(), board.score(Variant::Classic, 0)),
            (None, None)
        );
        let mut enter = |score| {
            board.enter(Variant::Classic, score);
            board.latest()
        };
        assert_eq!(enter(50), Some(0));
        assert_eq!(enter(70), Some(0));
        assert_eq!(enter(60), Some(1));
        assert_eq!(enter(60), Some(2), "below the same score");
        for score in 100..106 {
            assert_eq!(enter(score), Some(0));
        }
        assert_eq!(enter(50), None, "all ten are taken");
        assert_eq!(enter(55), Some(9));
        assert_eq!(
            board.scores.classic,
            [105, 104, 103, 102, 101, 100, 70, 60, 60, 55]
        );
        assert_eq!(board.score(Variant::Blitz, 0), None, "each has its own");
    }

    #[test]
    fn scores_are_there_again_in_the_next_session() {
        let folder = std::env::temp_dir().join(format!("begilded-scores-{}", std::process::id()));
        let session = || Leaderboard::load(Some(Store(folder.join("scores.ron"))));
        session().enter(Variant::Blitz, 300);
        session().enter(Variant::Alchemy, 500);
        session().enter(Variant::Blitz, 400);
        let board = session();
        assert_eq!(board.scores.blitz, [400, 300]);
        assert_eq!(board.scores.alchemy, [500]);
        assert_eq!(board.latest(), None);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn stored_scores_are_put_in_order() {
        let scores = Scores::parse("(blitz:[1,3,2,4,5,6,7,8,9,10,11,12])").unwrap();
        assert_eq!(scores.blitz, [12, 11, 10, 9, 8, 7, 6, 5, 4, 3]);
        assert!(scores.classic.is_empty());
        assert!(Scores::parse("(blitz:[-1])").is_err());
    }

    #[test]
    fn a_game_is_entered_once_when_it_ends() {
        let mut game = Game::new(7, Variant::Blitz);
        while game.score() == 0 {
            if let Some(swap) = game.visible_sim().suggest_move() {
                game.swap(swap.from, swap.to);
            }
            game.step();
        }
        let mut app = App::new();
        let mut saved = SavedGame::default();
        saved.keep(&game);
        app.insert_resource(game)
            .insert_resource(saved)
            .init_resource::<Leaderboard>()
            .add_message::<SimEvent>()
            .add_systems(Update, step)
            .add_systems(Last, enter);
        for _ in 0..90 * TICK_HZ as u32 {
            app.update();
        }
        let world = app.world();
        let game = world.resource::<Game>();
        let board = world.resource::<Leaderboard>();
        assert!(game.is_over());
        assert_eq!(board.scores.blitz, [game.score()]);
        assert_eq!(board.latest(), Some(0));
        assert!(world.resource::<SavedGame>().sim(Variant::Blitz).is_none());
    }
}
