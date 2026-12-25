//! Dims the screen a little while a lightning gem or a hypercube goes off, which is also when the board
//! takes no input. The effects themselves and the text stay bright.

use crate::{
    game::Game,
    window::layout::{DESIGN, VIEW_CENTER, at, visible_if, z},
};
use bevy::prelude::*;

/// How dark it gets, from 0 to 1.
const DARKNESS: f32 = 0.35;
/// How long it takes to get dark or light again, in seconds.
const EASE: f32 = 0.2;

#[derive(Component)]
pub struct Dimmer;

pub fn setup(mut commands: Commands) {
    commands.spawn((
        Dimmer,
        // Large enough for windows of any shape.
        Sprite::from_color(Color::BLACK.with_alpha(0.0), DESIGN * 5.0),
        at(VIEW_CENTER, z::DIM),
        Visibility::Hidden,
    ));
}

pub fn dim(
    game: Res<Game>,
    time: Res<Time>,
    dimmer: Single<(&mut Sprite, &mut Visibility), With<Dimmer>>,
) {
    let (mut sprite, mut visibility) = dimmer.into_inner();
    let is_dark = game.visible_sim().is_detonating() && !game.is_at_title();
    let step = time.delta_secs() / EASE * DARKNESS;
    let old = sprite.color.alpha();
    let new = (old + if is_dark { step } else { -step }).clamp(0.0, DARKNESS);
    if new != old {
        sprite.color.set_alpha(new);
    }
    visibility.set_if_neq(visible_if(new > 0.0));
}
