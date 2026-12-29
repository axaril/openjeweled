//! Mouse and touch, merged into one pointer in design space.

use crate::{
    Frame,
    window::layout::{MainCamera, to_design},
};
use bevy::prelude::*;

#[derive(Resource, Default, Clone, Copy, Debug)]
pub struct Pointer {
    /// `None` while the pointer is outside the window.
    pub position: Option<Vec2>,
    pub just_pressed: bool,
    pub pressed: bool,
    /// Not if a touch was cancelled, as by a gesture of the system.
    pub just_released: bool,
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
    camera: Single<(&Camera, &GlobalTransform), With<MainCamera>>,
) {
    let (camera, transform) = *camera;
    let touch = touches.iter().next();
    let lifted = touches.iter_just_released().next();
    let pressed = mouse.pressed(MouseButton::Left) || touch.is_some();
    // A finger that was lifted still says where.
    let finger = touch.or(lifted);
    let screen = finger.map(|t| t.position()).or(window.cursor_position());
    *pointer = Pointer {
        position: screen
            .and_then(|p| camera.viewport_to_world_2d(transform, p).ok())
            .map(to_design),
        just_pressed: mouse.just_pressed(MouseButton::Left)
            || finger.is_some_and(|t| touches.just_pressed(t.id())),
        pressed,
        just_released: !pressed && (mouse.just_released(MouseButton::Left) || lifted.is_some()),
    };
}

pub fn is_shift_held(keys: &ButtonInput<KeyCode>) -> bool {
    keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight])
}
