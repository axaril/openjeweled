//! Connects the simulation to the player: gestures, hints, pausing and replays. `controls` turns
//! keys, buttons and the pointer into these, and `transition` holds back those that lead to another scene.

mod controls;
#[cfg(test)]
mod tests;
mod transition;

pub use controls::Action;
pub use transition::{Perform, Style, Transition, is_not_closing};

use crate::{
    Frame,
    layout::{BOARD, CELL, block_center, pos_center},
    replay::{Replay, Session},
    sim::{Event, Move, MoveId, Pos, SIZE, SavedSim, Setup, Sim, Swap, TICK_HZ, Twist, Variant},
};
use bevy::prelude::*;
use std::collections::VecDeque;

const HINT_COOLDOWN: f32 = 2.5;
const HINT_SHOWN: f32 = 4.0;
/// The replay button goes away with this many moves after it came up.
const REPLAY_OFFERED: MoveId = 3;
/// How fast a replay runs, compared to the game.
const REPLAY_SPEED: f32 = 0.75;
/// How far to drag a gem, in cells, before it swaps or twists.
const DRAG: f32 = 0.4;

pub enum Mode {
    /// In the main menu, with no board on screen.
    Title,
    Playing,
    Paused,
    /// Choosing what to prepare, in the dialog of debug mode.
    Debugging,
    /// The live game waits while this runs.
    Replaying(Box<Replay>),
    /// The time was up, or there were no moves left, and the result is shown.
    Over,
}

/// A suggested move, on show for a while.
pub struct Hint {
    pub play: Move,
    /// In seconds.
    remaining: f32,
}

impl Hint {
    /// How long it has been shown, in seconds.
    pub fn age(&self) -> f32 {
        HINT_SHOWN - self.remaining
    }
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

/// The game in progress, and what the player is doing with it.
#[derive(Resource)]
pub struct Game {
    session: Session,
    pub mode: Mode,
    /// The gem that has been picked up.
    pub selected: Option<Pos>,
    drag: Option<Drag>,
    /// What is held down in a game of twist, instead of `drag`.
    grip: Option<Grip>,
    /// What a click would turn, in a game of twist: the four gems around the pointer, given by the
    /// one at the top left.
    pub aimed: Option<Pos>,
    pub hint: Option<Hint>,
    /// Seconds until the next hint can be had.
    hint_cooldown: f32,
    recording: Option<Recording>,
    offer: Option<Offer>,
    /// Asked for in debug mode, and done once the board is settled.
    setups: VecDeque<Setup>,
}

/// A gem held down by the pointer.
struct Drag {
    gem: Pos,
    /// Where the pointer went down, in design space.
    start: Vec2,
    /// Letting go without dragging puts the gem down again.
    deselect: bool,
}

/// A block of four gems held down by the pointer.
struct Grip {
    /// The gem at the top left.
    corner: Pos,
    /// The one under the pointer.
    gem: Pos,
    /// Where the pointer went down, in design space.
    start: Vec2,
}

impl Grip {
    /// Whether the block turns clockwise if the gem under the pointer is pulled this way.
    fn is_clockwise(&self, pull: Vec2) -> bool {
        let pull = if pull.x.abs() > pull.y.abs() {
            Vec2::X * pull.x
        } else {
            Vec2::Y * pull.y
        };
        // As y points down, this is positive for a clockwise turn.
        (pos_center(self.gem) - block_center(self.corner)).perp_dot(pull) > 0.0
    }
}

impl Game {
    pub fn new(seed: u64, variant: Variant) -> Self {
        Self::with(Session::new(seed, variant))
    }

    /// Go on with a saved game of this kind.
    pub fn resume(saved: &SavedSim, variant: Variant) -> Self {
        Self::with(Session::resume(Sim::restore(saved, variant)))
    }

    fn with(session: Session) -> Self {
        Self {
            session,
            mode: Mode::Playing,
            selected: None,
            drag: None,
            grip: None,
            aimed: None,
            hint: None,
            hint_cooldown: 0.0,
            recording: None,
            offer: None,
            setups: VecDeque::new(),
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
            Mode::Replaying(replay) => replay.sim(),
            _ => self.session.sim(),
        }
    }

    /// The live game as it is to be saved, if it is one that is kept: only those with levels are.
    pub fn save(&self) -> Option<SavedSim> {
        // The one behind the main menu is not a real game.
        if self.is_at_title() {
            return None;
        }
        self.session.sim().save()
    }

    pub fn is_at_title(&self) -> bool {
        matches!(self.mode, Mode::Title)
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

    /// Whether this was a game that is kept, but there is nothing left to go on with.
    pub fn is_used_up(&self) -> bool {
        self.is_over() && self.level().is_some()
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
        matches!(self.mode, Mode::Replaying(_))
    }

    /// How fast everything runs. Below 1 in a replay.
    pub fn speed(&self) -> f32 {
        if self.is_replaying() {
            REPLAY_SPEED
        } else {
            1.0
        }
    }

    pub fn score(&self) -> u32 {
        self.session.sim().score
    }

    pub fn variant(&self) -> Variant {
        self.session.sim().variant()
    }

    /// Classic and twist have levels.
    pub fn level(&self) -> Option<u32> {
        self.session.sim().level()
    }

    /// What the clock shows, if there is a time limit. At 0, blazing speed may still go on.
    pub fn seconds_left(&self) -> Option<u32> {
        let ticks = self.session.sim().time_left()?;
        Some(ticks.div_ceil(TICK_HZ as u32))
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

    fn drop_gestures(&mut self) {
        self.selected = None;
        self.drag = None;
        self.grip = None;
        self.aimed = None;
        self.hint = None;
    }

    fn play(&mut self, play: impl Into<Move>) {
        self.selected = None;
        self.drag = None;
        self.grip = None;
        if self.session.play(play.into()) {
            self.hint = None;
        }
    }

    fn show_hint(&mut self) {
        if !self.accepts_input() || self.hint_cooldown > 0.0 {
            return;
        }
        // Mid-cascade there may be nothing to suggest yet; that costs no cooldown.
        if let Some(play) = self.session.sim().suggest_move() {
            self.point_out(play);
            self.hint_cooldown = HINT_COOLDOWN;
        }
    }

    fn point_out(&mut self, play: Move) {
        self.hint = Some(Hint {
            play,
            remaining: HINT_SHOWN,
        });
    }

    /// Advance what is on screen by one tick.
    fn step(&mut self) -> Vec<Event> {
        match &mut self.mode {
            Mode::Title | Mode::Paused | Mode::Debugging | Mode::Over => Vec::new(),
            Mode::Replaying(replay) => {
                let events = replay.step();
                if replay.is_finished() {
                    self.mode = Mode::Playing;
                }
                events
            }
            Mode::Playing => self.step_live(),
        }
    }

    /// Prepare the next thing asked for in debug mode, and point out how to use it.
    fn prepare(&mut self) {
        if self.session.sim().is_settled()
            && let Some(setup) = self.setups.pop_front()
            && let Some(play) = self.session.prepare(setup)
        {
            self.drop_gestures();
            if let Setup::Waiting(_) = setup {
                // There is no time to do it by hand.
                self.session.play(play);
            } else {
                self.point_out(play);
            }
        }
    }

    fn step_live(&mut self) -> Vec<Event> {
        self.prepare();
        let events = self.session.step();
        self.run_timers(1.0 / TICK_HZ as f32);
        for event in &events {
            match *event {
                Event::Praised {
                    earns_replay: true, ..
                } => self.record(),
                Event::MoveFinished { move_id, .. } => self.finish_recording(move_id),
                Event::TimeUp | Event::NoMoves => self.drop_gestures(),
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

    /// Count down the hint, and withdraw it and the replay offer when it is time.
    fn run_timers(&mut self, dt: f32) {
        self.hint_cooldown = (self.hint_cooldown - dt).max(0.0);
        if let Some(hint) = &mut self.hint {
            hint.remaining -= dt;
            if hint.remaining <= 0.0 || !self.session.sim().can_play(hint.play) {
                self.hint = None;
            }
        }
        let next_move = self.session.sim().next_move_id();
        self.offer.take_if(|offer| next_move >= offer.until);
    }

    /// The pointer is at `position`, if it is anywhere: mark what a click there would turn.
    fn aim(&mut self, position: Option<Vec2>) {
        let is_ready = self.variant() == Variant::Twist && self.accepts_input();
        self.aimed = match &self.grip {
            _ if !is_ready => None,
            Some(grip) => Some(grip.corner),
            None => position.and_then(block_at),
        };
    }

    /// Turn the four gems with this one at the top left, in a game of twist.
    fn twist(&mut self, corner: Pos, clockwise: bool) {
        if self.accepts_input()
            && let Some(twist) = Twist::at(corner, clockwise)
        {
            self.play(twist);
        }
    }

    /// The right button went down at `position`.
    fn press_right(&mut self, position: Vec2) {
        if let Some(corner) = block_at(position) {
            self.twist(corner, true);
        }
    }

    /// The pointer went down at `start`: swap with the selected gem, or pick one up. In a game of
    /// twist, take hold of the gems there instead.
    fn press(&mut self, start: Vec2) {
        if !self.accepts_input() {
            return;
        }
        if self.variant() == Variant::Twist {
            self.grip = cell_at(start)
                .zip(block_at(start))
                .map(|(gem, corner)| Grip { corner, gem, start });
            return;
        }
        let pressed = cell_at(start).filter(|&p| self.session.sim().is_at_rest(p));
        match (self.selected, pressed) {
            (Some(selected), Some(pressed)) if selected.adjacent(pressed) => {
                self.play(Swap {
                    from: selected,
                    to: pressed,
                });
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

    /// The pointer is held at `position`: swap or twist once it has moved far enough.
    fn drag_to(&mut self, position: Vec2) {
        if let Some(grip) = &self.grip {
            let pull = position - grip.start;
            if pull.abs().max_element() > DRAG * CELL {
                self.twist(grip.corner, grip.is_clockwise(pull));
            }
            return;
        }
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
            Some(to) => self.play(Swap { from, to }),
            None => self.drag = None,
        }
    }

    /// A direction key went down with the pointer at `position`: swap the gem there with its
    /// neighbour. Does nothing unless both are at rest, nor in a game of twist.
    fn swap_towards(&mut self, position: Vec2, row: i32, col: i32) {
        if self.accepts_input()
            && let Some(from) = cell_at(position)
            && let Some(to) = from.offset(row, col)
            && self.session.sim().can_play(Swap { from, to })
        {
            self.play(Swap { from, to });
        }
    }

    /// The pointer is up. Without a drag, that twists what it held counter-clockwise.
    fn release(&mut self) {
        if let Some(grip) = self.grip.take() {
            self.twist(grip.corner, false);
        }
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
        .add_plugins(controls::plugin)
        .add_systems(
            FixedUpdate,
            step.run_if(|transition: Res<Transition>| !transition.is_covering()),
        )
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

/// The four gems around the corner of a cell that is nearest to a point in design space. Along the
/// edge of the board, the nearest that there are. Given by the one at the top left.
fn block_at(p: Vec2) -> Option<Pos> {
    cell_at(p)?;
    let corner = ((p - BOARD) / CELL - 0.5)
        .floor()
        .clamp(Vec2::ZERO, Vec2::splat(SIZE as f32 - 2.0));
    Some(Pos::new(corner.y as usize, corner.x as usize))
}
