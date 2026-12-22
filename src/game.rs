//! Connects the simulation to the player: gestures, hints, pausing and replays.

use crate::{
    Frame,
    input::Pointer,
    layout::{BOARD, CELL},
    replay::{AWESOME_POINTS, Replay, Session},
    sim::{Event, Pos, SIZE, Sim, Swap, TICK_HZ},
};
use bevy::prelude::*;

const HINT_COOLDOWN: f32 = 8.0;
const HINT_SHOWN: f32 = 4.0;
/// How long the replay button stays up, in seconds of play.
const REPLAY_OFFERED: f32 = 12.0;
/// How far to drag a gem, in cells, before it swaps.
const DRAG: f32 = 0.4;

#[derive(Default)]
pub enum Mode {
    #[default]
    Playing,
    Paused,
    /// The live game waits while this runs.
    Replaying(Box<Replay>),
}

pub struct Hint {
    pub swap: Swap,
    remaining: f32,
}

struct Offer {
    replay: Replay,
    remaining: f32,
}

#[derive(Resource)]
pub struct Game {
    session: Session,
    pub mode: Mode,
    pub selected: Option<Pos>,
    drag: Option<Drag>,
    pub hint: Option<Hint>,
    hint_cooldown: f32,
    offer: Option<Offer>,
}

struct Drag {
    gem: Pos,
    start: Vec2,
    /// Letting go without dragging puts the gem down again.
    deselect: bool,
}

impl Game {
    pub fn new(seed: u64) -> Self {
        Self {
            session: Session::new(seed),
            mode: Mode::Playing,
            selected: None,
            drag: None,
            hint: None,
            hint_cooldown: 0.0,
            offer: None,
        }
    }

    /// The board to draw: the live one, or the replay's.
    pub fn visible_sim(&self) -> &Sim {
        match &self.mode {
            Mode::Replaying(replay) => replay.sim(),
            _ => self.session.sim(),
        }
    }

    pub fn score(&self) -> u32 {
        self.session.sim().score
    }

    /// 0 just after a hint, 1 when the next is ready.
    pub fn hint_charge(&self) -> f32 {
        1.0 - self.hint_cooldown / HINT_COOLDOWN
    }

    pub fn replay_offered(&self) -> bool {
        self.offer.is_some() && matches!(self.mode, Mode::Playing)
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
        if !matches!(self.mode, Mode::Playing) || self.hint_cooldown > 0.0 {
            return;
        }
        // Mid-cascade there may be nothing to suggest yet; that costs no cooldown.
        let sim = self.session.sim();
        let moves = sim.available_moves();
        if let Some(&swap) = moves.get(sim.tick as usize % moves.len().max(1)) {
            self.hint = Some(Hint {
                swap,
                remaining: HINT_SHOWN,
            });
            self.hint_cooldown = HINT_COOLDOWN;
        }
    }

    fn step(&mut self) -> Vec<Event> {
        let dt = 1.0 / TICK_HZ as f32;
        match &mut self.mode {
            Mode::Paused => Vec::new(),
            Mode::Replaying(replay) => {
                let events = replay.step();
                if replay.is_finished() {
                    self.mode = Mode::Playing;
                }
                events
            }
            Mode::Playing => {
                let events = self.session.step();
                self.hint_cooldown = (self.hint_cooldown - dt).max(0.0);
                if let Some(hint) = &mut self.hint {
                    hint.remaining -= dt;
                    if hint.remaining <= 0.0 || !self.session.sim().can_swap(hint.swap) {
                        self.hint = None;
                    }
                }
                if let Some(offer) = &mut self.offer {
                    offer.remaining -= dt;
                    if offer.remaining <= 0.0 {
                        self.offer = None;
                    }
                }
                for event in &events {
                    if let Event::MoveFinished { move_id, points } = *event
                        && points >= AWESOME_POINTS
                    {
                        self.offer = Some(Offer {
                            replay: self.session.replay_of(move_id),
                            remaining: REPLAY_OFFERED,
                        });
                    }
                }
                if self
                    .selected
                    .is_some_and(|p| !self.session.sim().is_at_rest(p))
                {
                    self.selected = None;
                }
                events
            }
        }
    }
}

/// Something the simulation on screen just did, live or replayed.
#[derive(Message)]
pub struct SimEvent(pub Event);

#[derive(Message, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    Hint,
    Replay,
    SkipReplay,
    OpenMenu,
    Resume,
    NewGame,
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    Quit,
}

pub fn plugin(app: &mut App) {
    app.insert_resource(Game::new(clock_seed()))
        .insert_resource(Time::<Fixed>::from_hz(TICK_HZ))
        .add_message::<SimEvent>()
        .add_message::<Action>()
        .add_systems(FixedUpdate, step)
        .add_systems(Update, keyboard.in_set(Frame::Buttons))
        .add_systems(
            Update,
            (handle_actions, board_gestures).chain().in_set(Frame::Act),
        );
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

fn keyboard(keys: Res<ButtonInput<KeyCode>>, game: Res<Game>, mut actions: MessageWriter<Action>) {
    if keys.just_pressed(KeyCode::KeyH) {
        actions.write(Action::Hint);
    }
    if keys.just_pressed(KeyCode::KeyR) {
        actions.write(Action::Replay);
    }
    if keys.just_pressed(KeyCode::Escape) {
        actions.write(match game.mode {
            Mode::Playing => Action::OpenMenu,
            Mode::Paused => Action::Resume,
            Mode::Replaying(_) => Action::SkipReplay,
        });
    }
}

fn handle_actions(
    mut game: ResMut<Game>,
    mut actions: MessageReader<Action>,
    mut exit: MessageWriter<AppExit>,
) {
    for action in actions.read() {
        match action {
            Action::Hint => game.show_hint(),
            Action::Replay => {
                if matches!(game.mode, Mode::Playing)
                    && let Some(offer) = game.offer.take()
                {
                    game.drop_gestures();
                    game.mode = Mode::Replaying(Box::new(offer.replay));
                }
            }
            Action::SkipReplay => {
                if matches!(game.mode, Mode::Replaying(_)) {
                    game.mode = Mode::Playing;
                }
            }
            Action::OpenMenu => {
                game.drop_gestures();
                game.mode = Mode::Paused;
            }
            Action::Resume => game.mode = Mode::Playing,
            Action::NewGame => *game = Game::new(clock_seed()),
            Action::Quit => {
                exit.write(AppExit::Success);
            }
        }
    }
}

fn cell_at(p: Vec2) -> Option<Pos> {
    let cell = ((p - BOARD) / CELL).floor();
    let on_board = cell.min_element() >= 0.0 && cell.max_element() < SIZE as f32;
    on_board.then(|| Pos::new(cell.y as usize, cell.x as usize))
}

/// Swap by dragging a gem towards its neighbour, or by clicking one and then the other.
fn board_gestures(mut game: ResMut<Game>, mut pointer: ResMut<Pointer>) {
    if pointer.just_pressed && matches!(game.mode, Mode::Replaying(_)) {
        // Click anywhere to skip.
        pointer.just_pressed = false;
        game.mode = Mode::Playing;
        return;
    }
    if !matches!(game.mode, Mode::Playing) {
        return;
    }
    if pointer.just_pressed
        && let Some(start) = pointer.position
    {
        let pressed = cell_at(start).filter(|&p| game.session.sim().is_at_rest(p));
        match (game.selected, pressed) {
            (Some(selected), Some(pressed)) if selected.adjacent(pressed) => {
                game.swap(selected, pressed);
            }
            (selected, Some(pressed)) => {
                game.drag = Some(Drag {
                    gem: pressed,
                    start,
                    deselect: selected == Some(pressed),
                });
                game.selected = Some(pressed);
            }
            (_, None) => game.selected = None,
        }
        return;
    }
    let Some(drag) = &game.drag else { return };
    if !pointer.pressed {
        if drag.deselect {
            game.selected = None;
        }
        game.drag = None;
    } else if let Some(position) = pointer.position {
        let moved = position - drag.start;
        if moved.abs().max_element() > DRAG * CELL {
            let (row, col) = if moved.x.abs() > moved.y.abs() {
                (0, moved.x.signum() as i32)
            } else {
                (moved.y.signum() as i32, 0)
            };
            let from = drag.gem;
            match from.offset(row, col) {
                Some(to) => game.swap(from, to),
                None => game.drag = None,
            }
        }
    }
}
