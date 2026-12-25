//! Mouse and touch, merged into one pointer in design space.

use crate::{Frame, layout::to_design};
use bevy::prelude::*;

#[derive(Resource, Default, Clone, Copy, Debug)]
pub struct Pointer {
    /// `None` while the pointer is outside the window.
    pub position: Option<Vec2>,
    pub just_pressed: bool,
    pub pressed: bool,
    /// By the right button of a mouse. There is no such touch.
    pub just_pressed_right: bool,
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Pointer>()
        .add_systems(Update, read_pointer.in_set(Frame::Read));
}

pub fn read_pointer(
    mut pointer: ResMut<Pointer>,
    mouse: Res<ButtonInput<MouseButton>>,
    touches: Res<Touches>,
    window: Single<&Window>,
    camera: Single<(&Camera, &GlobalTransform)>,
) {
    let (camera, transform) = *camera;
    let touch = touches.iter().next();
    let screen = touch.map(|t| t.position()).or(window.cursor_position());
    *pointer = Pointer {
        position: screen
            .and_then(|p| camera.viewport_to_world_2d(transform, p).ok())
            .map(to_design),
        just_pressed: mouse.just_pressed(MouseButton::Left)
            || touch.is_some_and(|t| touches.just_pressed(t.id())),
        pressed: mouse.pressed(MouseButton::Left) || touch.is_some(),
        just_pressed_right: mouse.just_pressed(MouseButton::Right),
    };
}

pub fn is_shift_held(keys: &ButtonInput<KeyCode>) -> bool {
    keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight])
}
