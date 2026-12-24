//! Connects the simulation to the player: gestures, hints, pausing and replays.

use crate::{
    Frame,
    input::Pointer,
    layout::{BOARD, CELL},
    replay::{AWESOME_POINTS, Replay, Session},
    sim::{Event, Pos, SIZE, Setup, Sim, SpecialKind, Swap, TICK_HZ, Variant, level_for},
};
use bevy::prelude::*;
use std::collections::VecDeque;

const HINT_COOLDOWN: f32 = 8.0;
const HINT_SHOWN: f32 = 4.0;
/// How long the replay button stays up, in seconds of play.
const REPLAY_OFFERED: f32 = 12.0;
/// How far to drag a gem, in cells, before it swaps.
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
    /// The time was up, and the result is shown.
    Over,
}

/// A suggested swap, on show for a while.
pub struct Hint {
    pub swap: Swap,
    /// In seconds.
    remaining: f32,
}

/// A replay the player may watch, for a while.
struct Offer {
    replay: Replay,
    /// In seconds of play.
    remaining: f32,
}

/// The game in progress, and what the player is doing with it.
#[derive(Resource)]
pub struct Game {
    session: Session,
    pub mode: Mode,
    /// The gem that has been picked up.
    pub selected: Option<Pos>,
    drag: Option<Drag>,
    pub hint: Option<Hint>,
    /// Seconds until the next hint can be had.
    hint_cooldown: f32,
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

impl Game {
    pub fn new(seed: u64, variant: Variant) -> Self {
        Self {
            session: Session::new(seed, variant),
            mode: Mode::Playing,
            selected: None,
            drag: None,
            hint: None,
            hint_cooldown: 0.0,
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

    pub fn score(&self) -> u32 {
        self.session.sim().score
    }

    pub fn variant(&self) -> Variant {
        self.session.sim().variant()
    }

    /// Only classic has levels.
    pub fn level(&self) -> Option<u32> {
        (self.variant() == Variant::Classic).then(|| level_for(self.score()))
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
        for event in &events {
            match *event {
                // Not in blitz, where there is no time to watch it.
                Event::MoveFinished { move_id, points }
                    if points >= AWESOME_POINTS && self.variant() == Variant::Classic =>
                {
                    self.offer = Some(Offer {
                        replay: self.session.replay_of(move_id),
                        remaining: REPLAY_OFFERED,
                    });
                }
                Event::TimeUp => self.drop_gestures(),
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

    /// Count down the hint and the replay offer, and withdraw them when it is time.
    fn run_timers(&mut self, dt: f32) {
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

/// What a button or key asks for.
#[derive(Message, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    Hint,
    Replay,
    SkipReplay,
    OpenMenu,
    Resume,
    /// Start a game of this kind.
    Play(Variant),
    /// Start another game of the same kind.
    NewGame,
    /// Give up the game and go back to the main menu.
    MainMenu,
    /// Open or close the dialog of debug mode.
    ToggleDebug,
    /// Get this ready to try out, and go back to the game.
    Prepare(Setup),
    /// The same, but keep the dialog open to add more.
    Queue(Setup),
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    Quit,
}

pub fn plugin(app: &mut App) {
    app.insert_resource(Game::at_title(clock_seed()))
        .insert_resource(Time::<Fixed>::from_hz(TICK_HZ))
        .add_message::<SimEvent>()
        .add_message::<Action>()
        .add_systems(FixedUpdate, step)
        .add_systems(Update, keyboard.in_set(Frame::Buttons))
        .add_systems(
            Update,
            (handle_actions, board_gestures, direction_keys)
                .chain()
                .in_set(Frame::Act),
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

const DIGITS: [KeyCode; 10] = [
    KeyCode::Digit0,
    KeyCode::Digit1,
    KeyCode::Digit2,
    KeyCode::Digit3,
    KeyCode::Digit4,
    KeyCode::Digit5,
    KeyCode::Digit6,
    KeyCode::Digit7,
    KeyCode::Digit8,
    KeyCode::Digit9,
];

/// What a digit prepares in debug mode. The notes in `ui/debug.rs` must match.
fn setup_for(digit: usize, shift: bool) -> Option<Setup> {
    if shift {
        return Setup::MULTIS
            .contains(&digit)
            .then_some(Setup::Multi(digit));
    }
    Some(match digit {
        1 => Setup::Special(SpecialKind::Flame),
        2 => Setup::Special(SpecialKind::Lightning),
        3 => Setup::Special(SpecialKind::Hypercube),
        9 => Setup::Waiting(4),
        0 => Setup::Waiting(5),
        length => Setup::Line(length),
    })
}

fn keyboard(keys: Res<ButtonInput<KeyCode>>, game: Res<Game>, mut actions: MessageWriter<Action>) {
    if keys.just_pressed(KeyCode::KeyH) {
        actions.write(Action::Hint);
    }
    if keys.just_pressed(KeyCode::KeyR) {
        actions.write(Action::Replay);
    }
    // Not for players: it is left out of release builds.
    if cfg!(debug_assertions) && keys.just_pressed(KeyCode::KeyG) {
        actions.write(Action::ToggleDebug);
    }
    // Work without opening the dialog, too.
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    for (digit, key) in DIGITS.into_iter().enumerate() {
        if cfg!(debug_assertions)
            && keys.just_pressed(key)
            && let Some(setup) = setup_for(digit, shift)
        {
            actions.write(Action::Prepare(setup));
        }
    }
    if keys.just_pressed(KeyCode::Enter) {
        actions.write_batch(match game.mode {
            Mode::Title => Some(Action::Play(Variant::Classic)),
            Mode::Over => Some(Action::NewGame),
            _ => None,
        });
    }
    if keys.just_pressed(KeyCode::Escape) {
        let action = match game.mode {
            // Not a way to quit: it is easily pressed once too often.
            Mode::Title => None,
            Mode::Playing => Some(Action::OpenMenu),
            Mode::Paused => Some(Action::Resume),
            Mode::Debugging => Some(Action::ToggleDebug),
            Mode::Replaying(_) => Some(Action::SkipReplay),
            Mode::Over => Some(Action::MainMenu),
        };
        actions.write_batch(action);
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
                if game.is_playing()
                    && let Some(offer) = game.offer.take()
                {
                    game.drop_gestures();
                    game.mode = Mode::Replaying(Box::new(offer.replay));
                }
            }
            Action::SkipReplay => {
                if game.is_replaying() {
                    game.mode = Mode::Playing;
                }
            }
            Action::OpenMenu => {
                game.drop_gestures();
                game.mode = Mode::Paused;
            }
            Action::Resume => game.mode = Mode::Playing,
            Action::Play(variant) => {
                *game = Game::new(clock_seed(), *variant);
            }
            Action::NewGame => {
                *game = Game::new(clock_seed(), game.variant());
            }
            Action::MainMenu => {
                *game = Game::at_title(clock_seed());
            }
            Action::ToggleDebug => {
                if game.is_debugging() {
                    game.mode = Mode::Playing;
                } else if game.is_playing() || game.is_paused() {
                    game.drop_gestures();
                    game.mode = Mode::Debugging;
                }
            }
            Action::Prepare(setup) => {
                if game.is_playing() || game.is_debugging() {
                    game.setups.push_back(*setup);
                    game.mode = Mode::Playing;
                }
            }
            Action::Queue(setup) => {
                if game.is_debugging() {
                    game.setups.push_back(*setup);
                }
            }
            Action::Quit => {
                exit.write(AppExit::Success);
            }
        }
    }
}

/// The cell at a point in design space.
fn cell_at(p: Vec2) -> Option<Pos> {
    let cell = ((p - BOARD) / CELL).floor();
    let on_board = cell.min_element() >= 0.0 && cell.max_element() < SIZE as f32;
    on_board.then(|| Pos::new(cell.y as usize, cell.x as usize))
}

/// Swap by dragging a gem towards its neighbour, or by clicking one and then the other.
fn board_gestures(mut game: ResMut<Game>, mut pointer: ResMut<Pointer>) {
    if pointer.just_pressed && game.is_replaying() {
        // Click anywhere to skip.
        pointer.just_pressed = false;
        game.mode = Mode::Playing;
        return;
    }
    if !game.is_playing() {
        return;
    }
    match pointer.position {
        Some(position) if pointer.just_pressed => game.press(position),
        _ if !pointer.pressed => game.release(),
        Some(position) => game.drag_to(position),
        None => {}
    }
}

/// Swap the gem under the pointer with a neighbour, by WASD or the arrow keys.
fn direction_keys(keys: Res<ButtonInput<KeyCode>>, pointer: Res<Pointer>, mut game: ResMut<Game>) {
    let Some(position) = pointer.position else {
        return;
    };
    if !game.is_playing() {
        return;
    }
    for (either, row, col) in [
        ([KeyCode::KeyW, KeyCode::ArrowUp], -1, 0),
        ([KeyCode::KeyA, KeyCode::ArrowLeft], 0, -1),
        ([KeyCode::KeyS, KeyCode::ArrowDown], 1, 0),
        ([KeyCode::KeyD, KeyCode::ArrowRight], 0, 1),
    ] {
        if keys.any_just_pressed(either) {
            game.swap_towards(position, row, col);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{layout::pos_center, sim::GemState};

    /// Press a key with the pointer over a cell, and return where the gem there is going.
    fn press_key(game: Game, key: KeyCode, over: Pos) -> Option<Pos> {
        let mut keys = ButtonInput::default();
        keys.press(key);
        let mut app = App::new();
        app.insert_resource(game)
            .insert_resource(keys)
            .insert_resource(Pointer {
                position: Some(pos_center(over)),
                ..default()
            })
            .add_systems(Update, direction_keys);
        app.update();
        match app
            .world()
            .resource::<Game>()
            .visible_sim()
            .gem(over)?
            .state
        {
            GemState::Swapping { with, .. } => Some(with),
            _ => None,
        }
    }

    fn settled_game() -> Game {
        let mut game = Game::new(7, Variant::Classic);
        while !game.visible_sim().is_settled() {
            game.step();
        }
        game
    }

    #[test]
    fn direction_keys_swap_the_gem_under_the_pointer() {
        for (key, row, col) in [
            (KeyCode::KeyW, 2, 3),
            (KeyCode::ArrowUp, 2, 3),
            (KeyCode::KeyA, 3, 2),
            (KeyCode::ArrowLeft, 3, 2),
            (KeyCode::KeyS, 4, 3),
            (KeyCode::ArrowDown, 4, 3),
            (KeyCode::KeyD, 3, 4),
            (KeyCode::ArrowRight, 3, 4),
        ] {
            let to = press_key(settled_game(), key, Pos::new(3, 3));
            assert_eq!(to, Some(Pos::new(row, col)), "{key:?}");
        }
    }

    #[test]
    fn debug_setups_wait_for_the_dialog_to_close() {
        let mut app = App::new();
        app.insert_resource(settled_game())
            .add_message::<Action>()
            .add_systems(Update, handle_actions);
        let mut act = |action| {
            app.world_mut().write_message(action);
            app.update();
            let mut game = app.world_mut().resource_mut::<Game>();
            game.step();
            (game.is_debugging(), game.queued(), game.hint.is_some())
        };
        let (four, five) = (Setup::Line(4), Setup::Line(5));
        assert_eq!(act(Action::Queue(four)), (false, 0, false), "not open");
        assert_eq!(act(Action::ToggleDebug), (true, 0, false));
        assert_eq!(act(Action::Queue(four)), (true, 1, false));
        // Both are left, and the first is prepared at once.
        assert_eq!(act(Action::Prepare(five)), (false, 1, true));
        assert_eq!(act(Action::ToggleDebug), (true, 1, false));
        assert_eq!(act(Action::ToggleDebug), (false, 0, true));
        act(Action::OpenMenu);
        assert_eq!(act(Action::Prepare(four)), (false, 0, false), "paused");
    }

    #[test]
    fn the_main_menu_waits_for_a_new_game() {
        let mut app = App::new();
        app.insert_resource(Game::at_title(7))
            .add_message::<Action>()
            .add_systems(Update, handle_actions);
        let mut act = |action| {
            app.world_mut().write_message(action);
            app.update();
            let game = app.world().resource::<Game>();
            (game.is_at_title(), game.is_playing())
        };
        for ignored in [
            Action::Hint,
            Action::Replay,
            Action::ToggleDebug,
            Action::Prepare(Setup::Line(4)),
        ] {
            assert_eq!(act(ignored), (true, false), "{ignored:?}");
        }
        assert_eq!(act(Action::Play(Variant::Classic)), (false, true));
        act(Action::OpenMenu);
        assert_eq!(act(Action::MainMenu), (true, false));
    }

    #[test]
    fn blitz_ends_with_a_result_and_can_be_played_again() {
        let mut game = Game::new(7, Variant::Blitz);
        assert_eq!((game.seconds_left(), game.level()), (Some(60), None));
        for _ in 0..70 * TICK_HZ as u32 {
            game.step();
        }
        assert!(game.is_over() && game.seconds_left() == Some(0));
        let mut app = App::new();
        app.insert_resource(game)
            .add_message::<Action>()
            .add_systems(Update, handle_actions);
        let mut act = |action| {
            app.world_mut().write_message(action);
            app.update();
            let game = app.world().resource::<Game>();
            (game.is_playing(), game.variant(), game.seconds_left())
        };
        let over = (false, Variant::Blitz, Some(0));
        assert_eq!(act(Action::ToggleDebug), over, "ignored");
        assert_eq!(act(Action::NewGame), (true, Variant::Blitz, Some(60)));
    }

    #[test]
    fn the_board_takes_no_input_until_lightning_is_over_and_gems_fall_again() {
        for kind in [SpecialKind::Lightning, SpecialKind::Hypercube] {
            let mut game = settled_game();
            let swap = game.session.prepare(Setup::Special(kind)).unwrap();
            // One picked up before must be let go.
            let elsewhere = |game: &Game| {
                let sim = game.session.sim();
                let mut gems = sim.gems().map(|(p, _)| p);
                gems.find(|&p| sim.is_at_rest(p) && p != swap.from && p != swap.to)
            };
            game.swap(swap.from, swap.to);
            game.press(pos_center(elsewhere(&game).unwrap()));
            assert!(game.selected.is_some());
            let mut locked = 0;
            loop {
                game.step();
                if game.session.sim().is_detonating() {
                    locked += 1;
                    assert!(game.selected.is_none() && game.drag.is_none());
                    if let Some(p) = elsewhere(&game) {
                        game.press(pos_center(p));
                    }
                    assert!(game.selected.is_none(), "{kind:?}");
                } else if locked > 0 {
                    break;
                }
            }
            assert!(locked > 60, "{kind:?}: {locked}");
            assert!(game.accepts_input());
        }
    }

    #[test]
    fn a_flame_gem_does_not_lock_the_board() {
        let mut game = settled_game();
        let flame = Setup::Special(SpecialKind::Flame);
        let swap = game.session.prepare(flame).unwrap();
        game.swap(swap.from, swap.to);
        let mut has_exploded = false;
        for _ in 0..60 {
            let events = game.step();
            has_exploded |= events.iter().any(|e| matches!(e, Event::Exploded(_)));
            assert!(game.accepts_input());
        }
        assert!(has_exploded);
    }

    #[test]
    fn only_classic_offers_replays() {
        for variant in [Variant::Classic, Variant::Blitz] {
            let mut game = Game::new(7, variant);
            let mut is_offered = false;
            for tick in 0..60 * TICK_HZ as u32 {
                if tick % 60 == 0
                    && let Some(swap) = game.session.sim().suggest_move()
                {
                    game.swap(swap.from, swap.to);
                }
                game.step();
                is_offered |= game.replay_offered();
            }
            assert_eq!(is_offered, variant == Variant::Classic);
        }
    }

    #[test]
    fn direction_keys_do_nothing_off_the_board_in_gaps_or_while_paused() {
        let corner = Pos::new(0, 0);
        assert_eq!(press_key(settled_game(), KeyCode::KeyW, corner), None);
        // The gems have yet to drop in.
        assert_eq!(
            press_key(Game::new(7, Variant::Classic), KeyCode::KeyD, corner),
            None
        );
        let mut paused = settled_game();
        paused.mode = Mode::Paused;
        assert_eq!(press_key(paused, KeyCode::KeyD, corner), None);
    }
}
