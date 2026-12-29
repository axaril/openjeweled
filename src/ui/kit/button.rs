//! Areas that can be clicked, and what is written on them.

use super::{
    motion::approach,
    style::{INK, INVERSE, LABEL, LABEL_SPACING, MUTED, NOTE, NOTE_SPACING},
    text::{set_text, text},
};
use crate::{
    Frame,
    game::{Action, Game, SavedGame, is_not_closing},
    ui::{intro, shown::Shown},
    window::{
        input::{Pointer, is_shift_held},
        layout::{Orientation, to_design},
    },
};
use bevy::{ecs::system::SystemParam, prelude::*, sprite::Anchor};

/// How quickly a button lights up and goes out, as a part of the way per second.
const LIGHT_HASTE: f32 = 16.0;

/// What a button says and does.
#[derive(Clone, Copy, Debug)]
pub struct Row {
    pub label: &'static str,
    /// Less important, at the right end: mostly its key. [`Notes`] can change it.
    pub note: &'static str,
    pub action: Action,
}

impl Row {
    pub const fn new(label: &'static str, action: Action) -> Self {
        Self {
            label,
            note: "",
            action,
        }
    }

    pub const fn note(self, note: &'static str) -> Self {
        Self { note, ..self }
    }

    /// The place among `rows` of the one that does this.
    // Only the demo needs it, and the tests.
    #[cfg_attr(any(not(debug_assertions), target_arch = "wasm32"), allow(dead_code))]
    pub fn find(rows: &[Self], action: Action) -> Option<usize> {
        rows.iter().position(|row| row.action == action)
    }
}

/// An area around its place that can be clicked.
#[derive(Component)]
pub struct Button {
    action: Action,
    half_size: Vec2,
    /// Whether the pointer is over it, and it can be used.
    over: bool,
    /// Whether the press under way began on it.
    held: bool,
    /// How far it is lit, from 0 to 1. Follows `over`.
    light: f32,
}

impl Button {
    /// How far the button that does this is lit, if it is this one.
    pub fn light_for(&self, action: Action) -> Option<f32> {
        (self.action == action).then_some(self.light)
    }

    /// `place` is where the button is now, as those of a dialog move.
    fn contains(&self, place: &Transform, p: Vec2) -> bool {
        let center = to_design(place.translation.xy());
        ((p - center) / self.half_size).abs().max_element() <= 1.0
    }
}

/// The less important text at the right end of a row.
#[derive(Component)]
struct Note;

/// The colour of a text or a square on a button while the pointer is elsewhere.
#[derive(Component)]
pub struct Ink(pub Color);

pub fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        press_buttons
            .run_if(is_not_closing.and_then(intro::is_over))
            .in_set(Frame::Buttons),
    )
    .add_systems(Update, light_buttons.in_set(Frame::Draw));
}

/// A button that is invisible until the pointer is over it.
pub fn button(action: Action, size: Vec2) -> impl Bundle {
    (
        Button {
            action,
            half_size: size / 2.0,
            over: false,
            held: false,
            light: 0.0,
        },
        Sprite::from_color(Color::NONE, size),
    )
}

/// What is written on a button, from `left` to `right` of its middle.
pub fn write_row(button: &mut ChildSpawnerCommands, row: Row, left: f32, right: f32, scale: f32) {
    button.spawn((
        Ink(INK),
        text(row.label, LABEL * scale, LABEL_SPACING, INK),
        Anchor::CENTER_LEFT,
        Transform::from_xyz(left, 0.0, 1.0),
    ));
    button.spawn((
        Note,
        Ink(MUTED),
        text(row.note, NOTE * scale, NOTE_SPACING, MUTED),
        Anchor::CENTER_RIGHT,
        Transform::from_xyz(right, 0.0, 1.0),
    ));
}

/// For systems that change the notes of buttons.
#[derive(SystemParam)]
pub struct Notes<'w, 's> {
    buttons: Query<'w, 's, (&'static Button, &'static Children)>,
    notes: Query<'w, 's, &'static mut Text2d, With<Note>>,
}

impl Notes<'_, '_> {
    /// Have the buttons say what `describe` returns for their action. Those with None stay as they are.
    pub fn show(&mut self, describe: impl Fn(Action) -> Option<String>) {
        for (button, children) in &self.buttons {
            let Some(content) = describe(button.action) else {
                continue;
            };
            for &child in children {
                if let Ok(mut note) = self.notes.get_mut(child) {
                    set_text(&mut note, content.clone());
                }
            }
        }
    }
}

/// Finds the button under the pointer, and claims the press if there is one. The button does what it does
/// once it is released, unless the pointer has left it by then.
fn press_buttons(
    game: Res<Game>,
    saved: Res<SavedGame>,
    orientation: Res<Orientation>,
    mut pointer: ResMut<Pointer>,
    keys: Res<ButtonInput<KeyCode>>,
    mut buttons: Query<(&mut Button, &Shown, &Transform)>,
    mut actions: MessageWriter<Action>,
) {
    let shift = is_shift_held(&keys);
    for (mut button, shown, place) in &mut buttons {
        let over = shown.usable(&game, *orientation)
            && pointer.position.is_some_and(|p| button.contains(place, p));
        if over && pointer.just_pressed {
            pointer.just_pressed = false;
            button.held = true;
        }
        // A press that began elsewhere does nothing here.
        button.over = over && (button.held || !pointer.pressed);
        let is_clicked = over && button.held && pointer.just_released;
        button.held &= pointer.pressed;
        if is_clicked {
            actions.write(match button.action {
                Action::Prepare(setup) if shift => Action::Queue(setup),
                Action::Choose(variant) => saved.choose(variant),
                action => action,
            });
        }
    }
}

/// Inverts the button under the pointer, and turns the others back, both smoothly.
fn light_buttons(
    game: Res<Game>,
    time: Res<Time<Real>>,
    mut buttons: Query<(&mut Button, &mut Sprite, &Children)>,
    mut inks: Query<(&Ink, Option<&mut TextColor>, Option<&mut Sprite>), Without<Button>>,
) {
    for (mut button, mut sprite, children) in &mut buttons {
        let target = if button.over { 1.0 } else { 0.0 };
        let light = approach(button.light, target, LIGHT_HASTE * time.delta_secs());
        button.light = light;
        let ground = INK.with_alpha(light);
        if sprite.color != ground {
            sprite.color = ground;
        }
        let is_charging = button.action == Action::Hint && game.hint_charge() < 1.0;
        for &child in children {
            let Ok((ink, text, square)) = inks.get_mut(child) else {
                continue;
            };
            let unlit = if is_charging { MUTED } else { ink.0 };
            let color = unlit.mix(&INVERSE, light);
            if let Some(mut text) = text {
                text.set_if_neq(TextColor(color));
            }
            if let Some(mut square) = square
                && square.color != color
            {
                square.color = color;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ui::shown::When, window::layout::at};

    const ON: Vec2 = Vec2::new(500.0, 500.0);
    const OFF: Vec2 = Vec2::new(900.0, 500.0);

    /// How many actions follow from these states of the pointer: where it is, and whether it is pressed.
    fn clicks(states: &[(Vec2, bool)]) -> usize {
        let mut app = App::new();
        app.add_message::<Action>()
            .insert_resource(Game::at_title(1))
            .init_resource::<SavedGame>()
            .init_resource::<Orientation>()
            .init_resource::<Pointer>()
            .init_resource::<ButtonInput<KeyCode>>()
            .add_systems(Update, press_buttons);
        app.world_mut().spawn((
            When::Title.on(Orientation::Landscape),
            button(Action::ToggleSettings, Vec2::splat(100.0)),
            at(ON, 0.0),
        ));
        let mut was_pressed = false;
        let mut count = 0;
        for &(position, pressed) in states {
            app.insert_resource(Pointer {
                position: Some(position),
                just_pressed: pressed && !was_pressed,
                pressed,
                just_released: !pressed && was_pressed,
            });
            was_pressed = pressed;
            app.update();
            count += (app.world_mut().resource_mut::<Messages<Action>>())
                .drain()
                .count();
        }
        count
    }

    #[test]
    fn a_button_waits_for_the_release() {
        assert_eq!(clicks(&[(ON, false), (ON, true), (ON, true)]), 0);
        assert_eq!(
            clicks(&[(ON, true), (ON, true), (ON, false), (ON, false)]),
            1
        );
    }

    #[test]
    fn a_press_has_to_begin_and_end_on_the_button() {
        assert_eq!(clicks(&[(ON, true), (OFF, true), (OFF, false)]), 0);
        assert_eq!(clicks(&[(OFF, true), (ON, true), (ON, false)]), 0);
        // Back again in time.
        assert_eq!(
            clicks(&[(ON, true), (OFF, true), (ON, true), (ON, false)]),
            1
        );
        // The next press has nothing to do with one that left.
        let states = [(ON, true), (OFF, false), (OFF, true), (ON, false)];
        assert_eq!(clicks(&states), 0);
    }
}
