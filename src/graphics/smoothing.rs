//! Smooths the edges of everything, unless the player does not want that.
//!
//! Every shader has to be compiled again for this, and nothing is drawn with one that is not ready. So the
//! picture stays as it is at first, while a second camera draws the same out of sight. Once its shaders are
//! ready, the first one changes as well.

use super::Rehearsing;
use crate::{
    Frame,
    settings::Settings,
    ui::{Intro, Unready},
    window::layout::MainCamera,
};
use bevy::{camera::RenderTarget, prelude::*, render::render_resource::TextureFormat};

/// How many frames in a row all shaders must be ready. It takes some until the first is asked for.
const READY_FRAMES: u32 = 10;

/// The width and height of what the second camera draws, in pixels.
const SIZE: u32 = 64;

/// The second camera.
#[derive(Component)]
struct Understudy;

pub fn plugin(app: &mut App) {
    app.add_systems(Update, smooth.in_set(Frame::Draw));
}

fn smooth(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    settings: Res<Settings>,
    intro: Res<Intro>,
    unready: Res<Unready>,
    camera: Single<(&mut Msaa, &Projection, &Transform), With<MainCamera>>,
    understudies: Query<(Entity, &Msaa), (With<Understudy>, Without<MainCamera>)>,
    mut rehearsing: Query<
        (&mut Visibility, &mut Transform),
        (With<Rehearsing>, Without<MainCamera>),
    >,
    mut ready_frames: Local<u32>,
) {
    let (mut shown, projection, place) = camera.into_inner();
    let wanted = if settings.smoothing {
        Msaa::Sample4
    } else {
        Msaa::Off
    };
    if *shown == wanted {
        for (understudy, _) in &understudies {
            commands.entity(understudy).despawn();
            for (mut visibility, _) in &mut rehearsing {
                *visibility = Visibility::Hidden;
            }
        }
    } else if !intro.is_over() {
        // The window is still black until all is ready, or the opening has only begun.
        *shown = wanted;
    } else if understudies.is_empty() {
        *ready_frames = 0;
        // Of the same format as that of the window, or its shaders would be others.
        let format = TextureFormat::Rgba8UnormSrgb;
        let picture = Image::new_target_texture(SIZE, SIZE, format, None);
        commands.spawn((
            Understudy,
            Camera2d,
            RenderTarget::Image(images.add(picture).into()),
            Camera {
                order: -1,
                ..default()
            },
            wanted,
            projection.clone(),
            *place,
        ));
        // What is not in the main menu has to be drawn as well. The first camera also sees it, so it is too
        // small to notice.
        for (mut visibility, mut place) in &mut rehearsing {
            *visibility = Visibility::Visible;
            place.scale = Vec3::new(0.001, 0.001, 1.0);
        }
    } else if unready.is_none() {
        *ready_frames += 1;
        if *ready_frames >= READY_FRAMES {
            *shown = wanted;
        }
    } else {
        *ready_frames = 0;
    }
}
