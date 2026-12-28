//! The rules that only poker has: the cards that swaps deal, the hands that five of them make, and the
//! skulls that cover the lowest hands, which put the game on the flip of a coin.
//!
//! After `old_assets/poker.md`. It does not say how long the countdown to a skull is: here it is
//! [`COUNTDOWN`]. A hand is settled as soon as its last card is dealt, and what follows only shows it.

use super::{ModeRules, Stage, SwapOutcome, variant::Rules};
use crate::sim::{
    COLORS, EVERY_COLOR, Event, Match, MoveId, Rng, SavedSim, Sim, SpecialKind, TICK_HZ,
    board::Board, saving::SavedRules,
};
use serde::{Deserialize, Serialize};

/// How many cards make a hand.
pub const HAND: usize = 5;
/// Bonus points for each special gem made. A supernova gem counts as a lightning gem.
const FLAME_BONUS: u32 = 100;
const STAR_BONUS: u32 = 250;

/// How long a full hand is shown, how long the coin spins and then lies there, and how long the board is
/// shown after it has come up with a skull, in ticks.
const SHOW: u32 = (1.6 * TICK_HZ) as u32;
const SPIN: u32 = (1.5 * TICK_HZ) as u32;
const LIE: u32 = (0.9 * TICK_HZ) as u32;
const OUTRO: u32 = (1.2 * TICK_HZ) as u32;

/// A skull appears each time the hands have used this up, in thousandths of the units of [`Rank::cost`].
const COUNTDOWN: u32 = 1_000;
/// What fills the skull eliminator, in percent.
const FULL: u32 = 100;

/// What a hand is, from the lowest to the highest.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize)]
pub enum Rank {
    Pair,
    Spectrum,
    TwoPair,
    ThreeOfAKind,
    FullHouse,
    FourOfAKind,
    Flush,
}

impl Rank {
    pub const ALL: [Self; 7] = [
        Self::Pair,
        Self::Spectrum,
        Self::TwoPair,
        Self::ThreeOfAKind,
        Self::FullHouse,
        Self::FourOfAKind,
        Self::Flush,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Pair => "Pair",
            Self::Spectrum => "Spectrum",
            Self::TwoPair => "Two Pair",
            Self::ThreeOfAKind => "Three of a Kind",
            Self::FullHouse => "Full House",
            Self::FourOfAKind => "Four of a Kind",
            Self::Flush => "Flush",
        }
    }

    pub fn points(self) -> u32 {
        [2_500, 5_000, 7_500, 10_000, 15_000, 30_000, 50_000][self as usize]
    }

    /// How much of the skull eliminator it fills, in percent.
    fn fill(self) -> u32 {
        [10, 15, 20, 35, 50, 75, 100][self as usize]
    }

    /// How much of the countdown to the next skull it uses up after so many other hands, in
    /// thousandths.
    fn cost(self, hands: u32) -> u32 {
        let base = [50, 45, 30, 25, 20, 10, 0][self as usize];
        base * hands.saturating_add(10).min(COUNTDOWN)
    }

    /// What so many cards of each colour make. None if that is nothing yet.
    fn of(counts: &[u32; COLORS]) -> Option<Self> {
        let mut most = *counts;
        most.sort_unstable_by(|a, b| b.cmp(a));
        match (most[0], most[1]) {
            (5, _) => Some(Self::Flush),
            (4, _) => Some(Self::FourOfAKind),
            (3, 2) => Some(Self::FullHouse),
            (3, _) => Some(Self::ThreeOfAKind),
            (2, 2) => Some(Self::TwoPair),
            (2, _) => Some(Self::Pair),
            _ => (counts.iter().sum::<u32>() == HAND as u32).then_some(Self::Spectrum),
        }
    }
}

/// What a swap has dealt.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Card {
    /// The colours it can stand for, a bit for each.
    colors: u8,
    flames: u8,
    stars: u8,
}

impl Card {
    const WILD: u8 = (1 << COLORS) - 1;

    fn of_swap(swap: &SwapOutcome) -> Self {
        match swap {
            SwapOutcome::Matched { matched, .. } => Self::of_match(matched),
            SwapOutcome::Cube { color, .. } => Self::of_color(*color),
        }
    }

    /// For a hypercube that destroys this colour, or [`EVERY_COLOR`].
    fn of_color(color: usize) -> Self {
        Self {
            colors: if color == EVERY_COLOR {
                Self::WILD
            } else {
                1 << color
            },
            flames: 0,
            stars: 0,
        }
    }

    fn of_match(m: &Match) -> Self {
        let made = |wanted: &[SpecialKind]| {
            let is_wanted = |earned: &&_| {
                let earned: &crate::sim::Earned = earned;
                wanted.contains(&earned.kind)
            };
            m.specials.iter().filter(is_wanted).count() as u8
        };
        let is_wild = made(&[SpecialKind::Hypercube]) > 0;
        Self {
            flames: made(&[SpecialKind::Flame]),
            stars: made(&[SpecialKind::Lightning, SpecialKind::Supernova]),
            ..Self::of_color(if is_wild { EVERY_COLOR } else { m.color })
        }
    }

    /// The card for two matches of one swap.
    fn joined(self, other: Self) -> Self {
        Self {
            colors: self.colors | other.colors,
            flames: self.flames.saturating_add(other.flames),
            stars: self.stars.saturating_add(other.stars),
        }
    }

    /// The colours it can stand for.
    pub fn colors(self) -> impl Iterator<Item = usize> {
        (0..COLORS).filter(move |color| self.colors & 1 << color != 0)
    }

    /// What it adds to a hand that scores.
    pub fn bonus(self) -> u32 {
        FLAME_BONUS * u32::from(self.flames) + STAR_BONUS * u32::from(self.stars)
    }

    fn is_sound(self) -> bool {
        (1..=Self::WILD).contains(&self.colors)
    }
}

/// Cards in the order they were dealt, without gaps.
type Cards = [Option<Card>; HAND];

/// Returns whether there was room.
fn add(cards: &mut Cards, card: Card) -> bool {
    let free = cards.iter_mut().find(|place| place.is_none());
    free.map(|place| *place = Some(card)).is_some()
}

/// The best that these cards can be.
fn best(cards: &[Option<Card>], counts: &mut [u32; COLORS]) -> Option<Rank> {
    let Some((Some(card), rest)) = cards.split_first() else {
        return Rank::of(counts);
    };
    let mut found = None;
    for color in card.colors() {
        counts[color] += 1;
        found = found.max(best(rest, counts));
        counts[color] -= 1;
    }
    found
}

/// What is going on besides the board. Each has the ticks since it began.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
enum Phase {
    Dealing,
    /// The hand is full, and shown.
    Showing(u32),
    /// It was under a skull, so the coin is flipped.
    Flipping {
        ticks: u32,
        is_clover: bool,
    },
    /// The coin has come up with a skull.
    Lost(u32),
}

/// The coin on its way.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Coin {
    /// How far it has spun, from 0 to 1. Then it lies there.
    pub spun: f32,
    /// What it comes up with. A skull ends the game.
    pub is_clover: bool,
}

/// What a game of poker keeps track of besides the board.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Poker {
    cards: Cards,
    /// Dealt by swaps that were still under way when the hand was full.
    next: Cards,
    phase: Phase,
    /// Whether the hand that is shown was under a skull.
    is_doomed: bool,
    /// How many have been played.
    hands: u32,
    /// How many of the lowest ranks are covered.
    skulls: u32,
    /// How full the skull eliminator is, in percent.
    fill: u32,
    /// See [`COUNTDOWN`]. Goes down.
    countdown: u32,
    flips: u32,
    /// Whether the first flip is sure to go well.
    is_lucky: bool,
    /// For the result.
    best: Option<Rank>,
    busted: u32,
}

impl Default for Poker {
    fn default() -> Self {
        Self {
            cards: [None; HAND],
            next: [None; HAND],
            phase: Phase::Dealing,
            is_doomed: false,
            hands: 0,
            skulls: 0,
            fill: 0,
            countdown: COUNTDOWN,
            flips: 0,
            is_lucky: false,
            best: None,
            busted: 0,
        }
    }
}

impl Poker {
    pub fn cards(&self) -> &[Option<Card>; HAND] {
        &self.cards
    }

    /// What the cards make so far.
    pub fn standing(&self) -> Option<Rank> {
        best(&self.cards, &mut [0; COLORS])
    }

    pub fn has_skull(&self, rank: Rank) -> bool {
        (rank as u32) < self.skulls
    }

    pub fn hands(&self) -> u32 {
        self.hands
    }

    /// In percent.
    pub fn eliminator(&self) -> u32 {
        self.fill
    }

    /// How close the next skull is, from 0 to 1.
    pub fn threat(&self) -> f32 {
        1.0 - self.countdown as f32 / COUNTDOWN as f32
    }

    pub fn flips(&self) -> u32 {
        self.flips
    }

    /// The chance of the next flip to go well is one in so many. 0 if there is none.
    pub fn odds(&self) -> u32 {
        match self.flips {
            0 if self.is_lucky => 1,
            0 => 2,
            1 => 3,
            _ => 0,
        }
    }

    pub fn best(&self) -> Option<Rank> {
        self.best
    }

    pub fn busted(&self) -> u32 {
        self.busted
    }

    /// The coin, from when it is flipped.
    pub fn coin(&self) -> Option<Coin> {
        match self.phase {
            Phase::Flipping { ticks, is_clover } => Some(Coin {
                spun: (ticks as f32 / SPIN as f32).min(1.0),
                is_clover,
            }),
            Phase::Lost(_) => Some(Coin {
                spun: 1.0,
                is_clover: false,
            }),
            Phase::Dealing | Phase::Showing(_) => None,
        }
    }

    pub fn is_full(&self) -> bool {
        self.cards.iter().all(Option::is_some)
    }

    /// The hand is full: pay it, unless it is under a skull. Returns what has happened.
    fn settle(&mut self) -> Option<Event> {
        let rank = self.standing()?;
        let has_skull = self.has_skull(rank);
        let had_skulls = self.skulls;
        self.best = self.best.max(Some(rank));
        let points = if has_skull {
            0
        } else {
            if self.skulls > 0 {
                self.fill += rank.fill();
            }
            if self.fill >= FULL {
                self.fill = 0;
                self.skulls -= 1;
                self.busted += 1;
            }
            rank.points() + self.cards.iter().flatten().map(|c| c.bonus()).sum::<u32>()
        };
        // With all covered that can be, there is nothing to count down to.
        if self.skulls < Rank::Flush as u32 {
            self.countdown = self.countdown.saturating_sub(rank.cost(self.hands));
            if self.countdown == 0 {
                self.countdown = COUNTDOWN;
                self.skulls += 1;
            }
        }
        if self.skulls == 0 {
            self.fill = 0;
        }
        self.hands += 1;
        self.phase = Phase::Showing(0);
        Some(Event::HandSettled {
            rank,
            points,
            has_skull,
            skulls: self.skulls as i32 - had_skulls as i32,
        })
    }

    /// Returns whether the coin comes up with a clover.
    fn flip(&mut self, rng: &mut Rng) -> bool {
        let is_clover = match self.odds() {
            0 => false,
            odds => (rng.next() as usize).is_multiple_of(odds as usize),
        };
        self.flips += 1;
        is_clover
    }

    fn next_hand(&mut self) {
        self.cards = std::mem::take(&mut self.next);
        self.phase = Phase::Dealing;
    }
}

impl ModeRules for Poker {
    /// A full hand is an interlude until the next one, or the end.
    fn stage(&self) -> Stage {
        match self.phase {
            Phase::Dealing if !self.is_full() => Stage::Playing,
            Phase::Dealing | Phase::Showing(_) | Phase::Flipping { .. } => Stage::Interlude,
            Phase::Lost(_) => Stage::Ending,
        }
    }

    fn step(&mut self, board: &mut Board, events: &mut Vec<Event>) {
        match &mut self.phase {
            Phase::Dealing => {
                if self.is_full()
                    && let Some(event) = self.settle()
                {
                    if let Event::HandSettled {
                        points, has_skull, ..
                    } = event
                    {
                        board.score = board.score.saturating_add(points);
                        self.is_doomed = has_skull;
                    }
                    events.push(event);
                }
            }
            Phase::Showing(ticks) if *ticks < SHOW => *ticks += 1,
            Phase::Showing(_) => {
                if std::mem::take(&mut self.is_doomed) {
                    let is_clover = self.flip(&mut board.rng);
                    self.phase = Phase::Flipping {
                        ticks: 0,
                        is_clover,
                    };
                    events.push(Event::CoinFlipped);
                } else {
                    self.next_hand();
                }
            }
            Phase::Flipping { ticks, is_clover } => {
                let is_clover = *is_clover;
                *ticks += 1;
                if *ticks == SPIN {
                    events.push(Event::CoinLanded { is_clover });
                } else if *ticks >= SPIN + LIE {
                    if is_clover {
                        self.next_hand();
                    } else {
                        self.phase = Phase::Lost(0);
                    }
                }
            }
            Phase::Lost(ticks) => {
                // What the last swaps have set off plays out first.
                if *ticks < OUTRO && board.is_idle() {
                    *ticks += 1;
                    if *ticks == OUTRO {
                        events.push(Event::GameOver);
                    }
                }
            }
        }
    }
    /// All of it, but the ending starts over.
    fn saved(&self) -> SavedRules {
        let mut saved = *self;
        if self.stage() == Stage::Ending {
            saved.phase = Phase::Lost(0);
        }
        SavedRules::Poker(saved)
    }

    fn is_sound(&self) -> bool {
        let is_ended = self.phase == Phase::Lost(0);
        let dealt = self.cards.iter().flatten().count();
        self.cards.iter().flatten().all(|card| card.is_sound())
            && self.cards[..dealt].iter().all(Option::is_some)
            && (is_ended && dealt == HAND || self.phase == Phase::Dealing && dealt < HAND)
            && (is_ended || self.next == [None; HAND])
            && !self.is_doomed
            && self.skulls <= Rank::Flush as u32
            && self.fill < FULL
            && (1..=COUNTDOWN).contains(&self.countdown)
    }

    /// Only hands score.
    fn points(&mut self, _base: u32) -> u32 {
        0
    }

    /// Deal what the swaps have earned. Each gets one card, whatever it matches.
    fn after_swaps(&mut self, board: &mut Board, swaps: &[SwapOutcome], _events: &mut Vec<Event>) {
        let mut earned: Vec<(MoveId, Card)> = swaps
            .iter()
            .map(|swap| (swap.move_id(), Card::of_swap(swap)))
            .collect();
        while !earned.is_empty() {
            let (id, mut card) = earned.remove(0);
            earned.retain(|&(other, more)| {
                if other == id {
                    card = card.joined(more);
                }
                other != id
            });
            let Some(active) = board.active.iter_mut().find(|m| m.id == id) else {
                continue;
            };
            if !std::mem::replace(&mut active.has_card, true)
                && !(self.phase == Phase::Dealing && add(&mut self.cards, card))
            {
                add(&mut self.next, card);
            }
        }
    }
}

impl SavedSim {
    /// How many hands of poker have been played.
    pub fn hands(&self) -> Option<u32> {
        match self.rules() {
            Rules::Poker(poker) => Some(poker.hands()),
            _ => None,
        }
    }
}

impl Sim {
    /// Only poker has this.
    pub fn poker(&self) -> Option<&Poker> {
        match &self.rules {
            Rules::Poker(poker) => Some(poker),
            _ => None,
        }
    }

    /// Have the first flip of the coin go well.
    pub fn favor(&mut self) {
        if let Rules::Poker(poker) = &mut self.rules {
            poker.is_lucky = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::Variant;

    fn hand(colors: &[u8]) -> Poker {
        let mut poker = Poker::default();
        for &colors in colors {
            let card = Card {
                colors,
                flames: 0,
                stars: 0,
            };
            assert!(add(&mut poker.cards, card));
        }
        poker
    }

    const A: u8 = 1;
    const B: u8 = 2;
    const C: u8 = 4;
    const D: u8 = 8;
    const E: u8 = 16;

    #[test]
    fn hands_are_the_best_the_cards_allow() {
        for (cards, rank) in [
            ([A, A, B, C, D], Rank::Pair),
            ([A, B, C, D, E], Rank::Spectrum),
            ([A, A, B, B, C], Rank::TwoPair),
            ([A, B, A, C, A], Rank::ThreeOfAKind),
            ([A, A, A, B, B], Rank::FullHouse),
            ([A, A, B, A, A], Rank::FourOfAKind),
            ([A; HAND], Rank::Flush),
            // The example of the rules: either two pair or a full house.
            ([A, A, B, B, B | C], Rank::FullHouse),
            // Three of a kind is better than a spectrum.
            ([Card::WILD, B, C, D, E], Rank::Spectrum),
            ([Card::WILD, B, B, D, E], Rank::ThreeOfAKind),
            ([Card::WILD; HAND], Rank::Flush),
        ] {
            assert_eq!(hand(&cards).standing(), Some(rank), "{cards:?}");
        }
        assert_eq!(hand(&[]).standing(), None);
        assert_eq!(hand(&[A, B, C, D]).standing(), None, "not a spectrum yet");
        assert_eq!(hand(&[A, B, A]).standing(), Some(Rank::Pair));
    }

    /// The points, whether there was a skull, and how the skulls have changed.
    fn settle(poker: &mut Poker) -> (u32, bool, i32) {
        match poker.settle() {
            Some(Event::HandSettled {
                points,
                has_skull,
                skulls,
                ..
            }) => (points, has_skull, skulls),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn special_gems_add_points() {
        let mut poker = hand(&[A, A, A, B]);
        let card = Card {
            colors: B,
            flames: 2,
            stars: 1,
        };
        add(&mut poker.cards, card);
        assert_eq!(settle(&mut poker), (15_450, false, 0));
    }

    #[test]
    fn two_full_houses_remove_a_skull() {
        let mut poker = Poker {
            skulls: 2,
            ..hand(&[A, A, A, B, B])
        };
        assert_eq!(settle(&mut poker), (15_000, false, 0));
        assert_eq!(poker.eliminator(), 50);
        assert_eq!(settle(&mut poker), (15_000, false, -1));
        assert_eq!((poker.eliminator(), poker.busted()), (0, 1));
        assert!(poker.has_skull(Rank::Pair) && !poker.has_skull(Rank::Spectrum));
    }

    #[test]
    fn skulls_come_sooner_as_the_game_goes_on() {
        assert_eq!(Rank::Pair.cost(0), 500);
        assert_eq!(Rank::Pair.cost(10), 1_000);
        assert_eq!(Rank::FullHouse.cost(10), 400);
        assert_eq!(Rank::Flush.cost(1_000), 0);
        let mut poker = hand(&[A, A, B, C, D]);
        assert_eq!(settle(&mut poker), (2_500, false, 0));
        assert_eq!(settle(&mut poker), (2_500, false, 1));
        assert_eq!(settle(&mut poker).0, 0, "it is under a skull now");
        poker.hands = u32::MAX - 10;
        for _ in 0..9 {
            settle(&mut poker);
        }
        assert!(poker.has_skull(Rank::FourOfAKind));
        assert!(!poker.has_skull(Rank::Flush), "it is always safe");
    }

    #[test]
    fn the_odds_get_worse() {
        let clovers = |flips, is_lucky| {
            let flip = |seed| {
                let mut poker = Poker {
                    flips,
                    is_lucky,
                    ..default()
                };
                poker.flip(&mut Rng::new(seed))
            };
            (0..3_000).filter(|&seed| flip(seed)).count()
        };
        assert!((1_350..1_650).contains(&clovers(0, false)));
        assert!((850..1_150).contains(&clovers(1, true)));
        assert_eq!(clovers(2, true), 0);
        assert_eq!(clovers(0, true), 3_000);
    }

    fn default() -> Poker {
        Poker::default()
    }

    /// Plays whole games, with moves that overlap.
    #[test]
    fn games_deal_a_card_for_each_swap_that_matches_and_end_with_a_skull() {
        let mut either = 0;
        for seed in 0..10 {
            let mut sim = Sim::new(seed, Variant::Poker);
            let (mut paid, mut swaps, mut landed) = (0, 0, Vec::new());
            let mut is_over = false;
            for tick in 0..2_000_000 {
                if tick % 20 == 0
                    && let Some(swap) = sim.suggest_move()
                {
                    swaps += u32::from(sim.swap(swap));
                }
                for event in sim.step() {
                    match event {
                        Event::HandSettled {
                            points, has_skull, ..
                        } => {
                            assert_eq!(points == 0, has_skull);
                            paid += points;
                        }
                        Event::CoinLanded { is_clover } => landed.push(is_clover),
                        Event::GameOver => is_over = true,
                        _ => {}
                    }
                }
                assert_eq!(sim.score, paid, "only hands score");
                let cards = sim.poker().unwrap().cards().iter().flatten();
                either += cards.filter(|card| card.colors().count() == 2).count();
                if is_over {
                    break;
                }
            }
            assert!(is_over, "{seed}");
            assert_eq!(landed.pop(), Some(false));
            assert!(landed.len() <= 2 && landed.into_iter().all(|clover| clover));
            let hands = sim.poker().unwrap().hands();
            assert!(hands * HAND as u32 <= swaps, "{hands} hands, {swaps} swaps");
            assert!(sim.stage() == Stage::Ending);
        }
        assert!(either > 0);
    }

    #[test]
    fn a_swapped_hypercube_deals_the_color_it_destroys() {
        let mut sim = Sim::new(3, Variant::Poker);
        while !sim.is_settled() {
            sim.step();
        }
        let kind = SpecialKind::Hypercube;
        let swap = sim.prepare(crate::sim::Setup::Special(kind)).unwrap();
        let color = sim.gem(swap.to).unwrap().color;
        assert!(sim.swap(swap));
        for _ in 0..1_000 {
            sim.step();
        }
        let cards: Vec<Card> = sim
            .poker()
            .unwrap()
            .cards()
            .iter()
            .flatten()
            .copied()
            .collect();
        assert_eq!(cards, [Card::of_color(color)], "cascades deal none");
        // Two of them are wild.
        assert_eq!(Card::of_color(EVERY_COLOR).colors().count(), COLORS);
    }
}
