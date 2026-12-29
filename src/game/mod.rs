//! Connects the simulation to the player: gestures, hints, pausing and replays. `controls` turns
//! keys, buttons and the pointer into these, and `transition` holds back those that lead to another scene.
//! `replay` keeps and repeats what has happened, and `save` keeps games between sessions.
//! `scores` keeps the best scores, and `erase` forgets all of that.

mod controls;
mod erase;
mod replay;
mod save;
mod scores;
#[cfg(test)]
mod tests;
mod transition;

pub use controls::Action;
pub use erase::Erasure;
pub use save::SavedGame;
pub use scores::{Leaderboard, PLACES};
use transition::is_not_covering;
pub use transition::{Perform, Style, Transition, is_not_closing};

use crate::{
    Frame,
    sim::{Event, MoveId, Pos, SIZE, SavedSim, Setup, Sim, Stats, Swap, TICK_HZ, Variant},
    window::layout::{BOARD, CELL},
};
use bevy::prelude::*;
use replay::{Replay, Session};
use std::collections::VecDeque;

const HINT_COOLDOWN: f32 = 2.5;
const HINT_SHOWN: f32 = 4.0;
/// The replay button goes away with this many moves after it came up.
const REPLAY_OFFERED: MoveId = 3;
/// How fast a replay runs, compared to the game.
const REPLAY_SPEED: f32 = 0.75;
/// How far to drag a gem, in cells, before it swaps.
const DRAG: f32 = 0.4;

pub enum Mode {
    /// In the main menu, with no board on screen.
    Title,
    /// The same, with the dialog for the settings.
    Settings,
    /// The same, with the question whether to go on with the saved game of this kind.
    Choosing(Variant),
    Playing,
    Paused,
    /// Choosing what to prepare, in the dialog of debug mode.
    Debugging,
    /// The live game waits while this runs.
    Replaying {
        replay: Box<Replay>,
        /// Whether the live game is over, so that this leads back to the result.
        is_over: bool,
    },
    /// The time was up, or there were no moves left, and the result is shown.
    Over,
}

/// A part of the result that can be unfolded.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Section {
    Statistics,
    Leaderboard,
}

/// A suggested swap, on show for a while.
pub struct Hint {
    pub swap: Swap,
    /// In seconds.
    remaining: f32,
}

/// A replay the player may watch, as often as they like, until they have moved on.
struct Offer {
    replay: Replay,
    /// It is withdrawn once this is the next move.
    until: MoveId,
}

/// Moves that have earned a replay, but are still running. It is offered once they have finished.
struct Recording {
    /// The first of them, which the replay starts with.
    first: MoveId,
    /// Those that have yet to finish.
    running: Vec<MoveId>,
}

/// The move with the most points so far, in a game against the clock.
struct BestMove {
    points: u32,
    /// None if it was not good enough for one, or was made before the game was saved.
    replay: Option<Replay>,
}

/// The game in progress, and what the player is doing with it.
#[derive(Resource)]
pub struct Game {
    session: Session,
    /// Decides what is behind the board, by level. Stays with the game when it is saved.
    scenery: u64,
    pub mode: Mode,
    /// The gem that has been picked up.
    pub selected: Option<Pos>,
    drag: Option<Drag>,
    pub hint: Option<Hint>,
    /// Seconds until the next hint can be had.
    hint_cooldown: f32,
    recording: Option<Recording>,
    offer: Option<Offer>,
    best_move: BestMove,
    /// The moves under way that are good enough for a replay, by themselves or together with others.
    deserving: Vec<MoveId>,
    /// Asked for in debug mode, and done once the board is settled.
    setups: VecDeque<Setup>,
    /// What is unfolded in the result.
    unfolded: Option<Section>,
}

/// A gem held down by the pointer.
struct Drag {
    gem: Pos,
    /// Where the pointer went down, in design space.
    start: Vec2,
    /// Letting go without dragging puts the gem down again.
    deselect: bool,
}

impl Game {
    pub fn new(seed: u64, variant: Variant) -> Self {
        Self::with(Session::new(seed, variant), seed)
    }

    /// Go on with a saved game.
    pub fn resume(saved: &SavedSim, scenery: u64) -> Self {
        Self::with(Session::resume(Sim::restore(saved)), scenery)
    }

    fn with(session: Session, scenery: u64) -> Self {
        let best_move = BestMove {
            points: session.sim().stats().best_move,
            replay: None,
        };
        Self {
            session,
            scenery,
            mode: Mode::Playing,
            selected: None,
            drag: None,
            hint: None,
            hint_cooldown: 0.0,
            recording: None,
            offer: None,
            best_move,
            deserving: Vec::new(),
            setups: VecDeque::new(),
            unfolded: Some(Section::Statistics),
        }
    }

    /// The main menu. The game behind it is never seen: starting one replaces it.
    pub fn at_title(seed: u64) -> Self {
        Self {
            mode: Mode::Title,
            ..Self::new(seed, Variant::Classic)
        }
    }

    /// The board to draw: the live one, or the replay's.
    pub fn visible_sim(&self) -> &Sim {
        match &self.mode {
            Mode::Replaying { replay, .. } => replay.sim(),
            _ => self.session.sim(),
        }
    }

    /// The live game as it is to be saved, if there is one.
    pub fn save(&self) -> Option<SavedSim> {
        // The one behind the main menu is not a real game.
        if self.is_at_title() {
            return None;
        }
        self.session.sim().save()
    }

    pub fn is_at_title(&self) -> bool {
        matches!(self.mode, Mode::Title | Mode::Settings | Mode::Choosing(_))
    }

    /// Whether the settings are open. They are part of the main menu.
    pub fn is_in_settings(&self) -> bool {
        matches!(self.mode, Mode::Settings)
    }

    /// The kind of game that may be gone on with, while that is asked. This is part of the main menu, too.
    pub fn choosing(&self) -> Option<Variant> {
        match self.mode {
            Mode::Choosing(variant) => Some(variant),
            _ => None,
        }
    }

    pub fn is_playing(&self) -> bool {
        matches!(self.mode, Mode::Playing)
    }

    pub fn is_paused(&self) -> bool {
        matches!(self.mode, Mode::Paused)
    }

    pub fn is_over(&self) -> bool {
        matches!(self.mode, Mode::Over)
    }

    /// The same, but also while a replay hides the result.
    fn has_ended(&self) -> bool {
        matches!(
            self.mode,
            Mode::Over | Mode::Replaying { is_over: true, .. }
        )
    }

    pub fn is_debugging(&self) -> bool {
        matches!(self.mode, Mode::Debugging)
    }

    /// Whether everything on the board stands still behind a dialog.
    pub fn is_stopped(&self) -> bool {
        self.is_paused() || self.is_debugging()
    }

    /// How many things have been asked for in debug mode, but not prepared yet.
    pub fn queued(&self) -> usize {
        self.setups.len()
    }

    pub fn is_replaying(&self) -> bool {
        matches!(self.mode, Mode::Replaying { .. })
    }

    /// How fast everything runs. Below 1 in a replay.
    pub fn speed(&self) -> f32 {
        if self.is_replaying() {
            REPLAY_SPEED
        } else {
            1.0
        }
    }

    /// During a replay it is that of the replay.
    pub fn score(&self) -> u32 {
        self.visible_sim().score
    }

    pub fn stats(&self) -> &Stats {
        self.session.sim().stats()
    }

    pub fn unfolded(&self) -> Option<Section> {
        self.unfolded
    }

    /// Unfold this part of the result and fold the other, or fold it if it is unfolded.
    fn unfold(&mut self, section: Section) {
        if self.is_over() {
            self.unfolded = (self.unfolded != Some(section)).then_some(section);
        }
    }

    pub fn variant(&self) -> Variant {
        self.session.sim().variant()
    }

    pub fn scenery(&self) -> u64 {
        self.scenery
    }

    /// Only classic and stratamax have levels. Always that of the live game, as the scenery follows it.
    pub fn level(&self) -> Option<u32> {
        self.session.sim().level()
    }

    /// From 0 to 1, if there are levels. During a replay it is that of the replay.
    pub fn level_progress(&self) -> Option<f32> {
        self.visible_sim().level_progress()
    }

    /// See [`Sim::favor`].
    fn favor(&mut self) {
        self.session.favor();
    }

    /// Whether the picture should change to the next level now. Not while a replay or a dialog is up.
    fn awaits_next_level(&self) -> bool {
        self.is_playing() && self.session.sim().is_level_over()
    }

    fn next_level(&mut self) {
        if self.session.next_level() {
            self.drop_gestures();
        }
    }

    /// Only blitz and alchemy blitz have one.
    pub fn multiplier(&self) -> Option<u32> {
        self.session.sim().multiplier()
    }

    /// What the clock shows, if there is a time limit. At 0, blazing speed may still go on. During a
    /// replay it is that of the replay.
    pub fn seconds_left(&self) -> Option<u32> {
        let ticks = self.visible_sim().time_left()?;
        Some(ticks.div_ceil(TICK_HZ as u32))
    }

    /// How much is left of the time there was at the start, or when some was last added, from 0 to 1, if there is
    /// a time limit. Also that of a replay.
    pub fn time_part(&self) -> Option<f32> {
        self.visible_sim().time_part()
    }

    /// Whether the player can do anything on the board. Not while a lightning gem or a hypercube goes off.
    fn accepts_input(&self) -> bool {
        let sim = self.session.sim();
        self.is_playing() && sim.accepts_moves() && !sim.is_detonating()
    }

    /// 0 just after a hint, 1 when the next is ready.
    pub fn hint_charge(&self) -> f32 {
        1.0 - self.hint_cooldown / HINT_COOLDOWN
    }

    pub fn replay_offered(&self) -> bool {
        self.offer.is_some() && self.is_playing()
    }

    /// Whether the result comes with a replay of the best move.
    pub fn has_best_replay(&self) -> bool {
        self.best_move.replay.is_some()
    }

    /// Show the replay that can be had now, if there is one: that of the best move once the game is over,
    /// or else the one on offer. Both stay, to watch them again.
    fn start_replay(&mut self) {
        let is_over = self.is_over();
        let replay = if is_over {
            self.best_move.replay.as_ref()
        } else if self.is_playing() {
            self.offer.as_ref().map(|offer| &offer.replay)
        } else {
            None
        };
        if let Some(replay) = replay {
            let replay = Box::new(replay.clone());
            self.drop_gestures();
            self.mode = Mode::Replaying { replay, is_over };
        }
    }

    /// Go back to where the replay was started from.
    fn end_replay(&mut self) {
        if let Mode::Replaying { is_over, .. } = self.mode {
            self.mode = if is_over { Mode::Over } else { Mode::Playing };
        }
    }

    fn drop_gestures(&mut self) {
        self.selected = None;
        self.drag = None;
        self.hint = None;
    }

    fn swap(&mut self, from: Pos, to: Pos) {
        self.selected = None;
        self.drag = None;
        if self.session.swap(Swap { from, to }) {
            self.hint = None;
        }
    }

    fn show_hint(&mut self) {
        if !self.accepts_input() || self.hint_cooldown > 0.0 {
            return;
        }
        // Mid-cascade there may be nothing to suggest yet; that costs no cooldown.
        if let Some(swap) = self.session.sim().suggest_move() {
            self.point_out(swap);
            self.hint_cooldown = HINT_COOLDOWN;
        }
    }

    fn point_out(&mut self, swap: Swap) {
        self.hint = Some(Hint {
            swap,
            remaining: HINT_SHOWN,
        });
    }

    /// Advance what is on screen by one tick.
    fn step(&mut self) -> Vec<Event> {
        match &mut self.mode {
            Mode::Title
            | Mode::Settings
            | Mode::Choosing(_)
            | Mode::Paused
            | Mode::Debugging
            | Mode::Over => Vec::new(),
            Mode::Replaying { replay, .. } => {
                let events = replay.step();
                if replay.is_finished() {
                    self.end_replay();
                }
                events
            }
            Mode::Playing => self.step_live(),
        }
    }

    /// Prepare the next thing asked for in debug mode, and point out how to use it.
    fn prepare(&mut self) {
        // Those asked for before the start, or as a level or a hand ends, wait until the game goes on.
        if self.session.sim().is_settled()
            && self.session.sim().accepts_moves()
            && let Some(setup) = self.setups.pop_front()
            && let Some(swap) = self.session.prepare(setup)
        {
            self.drop_gestures();
            if let Setup::Waiting(_) = setup {
                // There is no time to do it by hand.
                self.session.swap(swap);
            } else {
                self.point_out(swap);
            }
        }
    }

    fn step_live(&mut self) -> Vec<Event> {
        self.prepare();
        let events = self.session.step();
        self.run_timers(1.0 / TICK_HZ as f32);
        self.note_deserving();
        for event in &events {
            match *event {
                Event::Praised {
                    earns_replay: true, ..
                } => self.record(),
                Event::MoveFinished { move_id, points } => {
                    self.finish_recording(move_id);
                    self.keep_best(move_id, points);
                }
                Event::TimeUp
                | Event::NoMoves
                | Event::BankEmpty
                | Event::LevelDone
                | Event::HandSettled { .. } => self.drop_gestures(),
                Event::GameOver => self.mode = Mode::Over,
                _ => {}
            }
        }
        if self.session.sim().is_detonating() {
            self.drop_gestures();
        }
        let sim = self.session.sim();
        if self.selected.is_some_and(|p| !sim.is_at_rest(p)) {
            self.selected = None;
        }
        events
    }

    /// Have a replay of the moves under way, unless there is going to be one already.
    fn record(&mut self) {
        let running: Vec<MoveId> = self.session.sim().active_moves().collect();
        if self.recording.is_none()
            && let Some(&first) = running.first()
        {
            self.recording = Some(Recording { first, running });
        }
    }

    /// Offer the replay if the move that has just finished was the last it waited for.
    fn finish_recording(&mut self, finished: MoveId) {
        let done = self.recording.take_if(|recording| {
            recording.running.retain(|id| *id != finished);
            recording.running.is_empty()
        });
        if let Some(Recording { first, .. }) = done {
            self.offer = Some(Offer {
                replay: self.session.replay_of(first),
                until: self.session.sim().next_move_id() + REPLAY_OFFERED,
            });
        }
    }

    /// Remember which moves are good enough for a replay, as that can only be told while they run.
    fn note_deserving(&mut self) {
        let sim = self.session.sim();
        if sim.deserves_replay() {
            for id in sim.active_moves() {
                if !self.deserving.contains(&id) {
                    self.deserving.push(id);
                }
            }
        }
    }

    /// Keep the replay of a move that has just finished if it is the best so far. Games without a clock have offers instead.
    fn keep_best(&mut self, finished: MoveId, points: u32) {
        let is_deserving = self.deserving.contains(&finished);
        self.deserving.retain(|id| *id != finished);
        // The final hurrah is not a move of the player.
        if self.session.sim().offers_replays()
            || finished == Sim::HURRAH_ID
            || points <= self.best_move.points
        {
            return;
        }
        self.best_move = BestMove {
            points,
            // Now, as the session forgets what is long past.
            replay: is_deserving.then(|| self.session.replay_of(finished)),
        };
    }

    /// Count down the hint, and withdraw it and the replay offer when it is time.
    fn run_timers(&mut self, dt: f32) {
        self.hint_cooldown = (self.hint_cooldown - dt).max(0.0);
        if let Some(hint) = &mut self.hint {
            hint.remaining -= dt;
            if hint.remaining <= 0.0 || !self.session.sim().can_swap(hint.swap) {
                self.hint = None;
            }
        }
        let next_move = self.session.sim().next_move_id();
        self.offer.take_if(|offer| next_move >= offer.until);
    }

    /// The pointer went down at `start`: swap with the selected gem, or pick one up.
    fn press(&mut self, start: Vec2) {
        if !self.accepts_input() {
            return;
        }
        let pressed = cell_at(start).filter(|&p| self.session.sim().is_at_rest(p));
        match (self.selected, pressed) {
            (Some(selected), Some(pressed)) if selected.adjacent(pressed) => {
                self.swap(selected, pressed);
            }
            (selected, Some(pressed)) => {
                self.drag = Some(Drag {
                    gem: pressed,
                    start,
                    deselect: selected == Some(pressed),
                });
                self.selected = Some(pressed);
            }
            (_, None) => self.selected = None,
        }
    }

    /// The pointer is held at `position`: swap once it has moved far enough.
    fn drag_to(&mut self, position: Vec2) {
        let Some(drag) = &self.drag else { return };
        let moved = position - drag.start;
        if moved.abs().max_element() <= DRAG * CELL {
            return;
        }
        let (row, col) = if moved.x.abs() > moved.y.abs() {
            (0, moved.x.signum() as i32)
        } else {
            (moved.y.signum() as i32, 0)
        };
        let from = drag.gem;
        match from.offset(row, col) {
            Some(to) => self.swap(from, to),
            None => self.drag = None,
        }
    }

    /// A direction key went down with the pointer at `position`: swap the gem there with its
    /// neighbour. Does nothing unless both are at rest.
    fn swap_towards(&mut self, position: Vec2, row: i32, col: i32) {
        if self.accepts_input()
            && let Some(from) = cell_at(position)
            && let Some(to) = from.offset(row, col)
            && self.session.sim().can_swap(Swap { from, to })
        {
            self.swap(from, to);
        }
    }

    /// The pointer is up.
    fn release(&mut self) {
        if self.drag.take().is_some_and(|drag| drag.deselect) {
            self.selected = None;
        }
    }
}

/// Something the simulation on screen just did, live or replayed.
#[derive(Message)]
pub struct SimEvent(pub Event);

pub fn plugin(app: &mut App) {
    app.insert_resource(Game::at_title(clock_seed()))
        .insert_resource(Time::<Fixed>::from_hz(TICK_HZ))
        .add_message::<SimEvent>()
        .add_plugins((
            controls::plugin,
            erase::plugin,
            save::plugin,
            scores::plugin,
        ))
        .add_systems(FixedUpdate, step.run_if(is_not_covering))
        .add_systems(Update, set_pace.in_set(Frame::Draw));
}

fn clock_seed() -> u64 {
    #[cfg(not(target_arch = "wasm32"))]
    use std::time::{SystemTime, UNIX_EPOCH};
    #[cfg(target_arch = "wasm32")]
    use web_time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos() as u64)
}

fn step(mut game: ResMut<Game>, mut events: MessageWriter<SimEvent>) {
    events.write_batch(game.step().into_iter().map(SimEvent));
}

/// Slow the clock down for a replay, and with it the simulation, the effects and the animations.
/// `sound` slows the sounds down. Only acts on a change, as the demo sets the clock too.
fn set_pace(game: Res<Game>, mut clock: ResMut<Time<Virtual>>, mut old: Local<Option<f32>>) {
    let speed = game.speed();
    if old.replace(speed).is_some_and(|old| old != speed) {
        clock.set_relative_speed(speed);
    }
}

/// The cell at a point in design space.
fn cell_at(p: Vec2) -> Option<Pos> {
    let cell = ((p - BOARD) / CELL).floor();
    let on_board = cell.min_element() >= 0.0 && cell.max_element() < SIZE as f32;
    on_board.then(|| Pos::new(cell.y as usize, cell.x as usize))
}
