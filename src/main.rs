#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

mod blast;
mod board;
#[cfg(not(target_arch = "wasm32"))]
mod demo;
mod effects;
mod flame;
mod game;
mod gem;
mod input;
mod layout;
mod replay;
mod sim;
mod ui;
mod warp;

use bevy::{asset::AssetMetaCheck, prelude::*};

/// The order systems run in each frame.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
enum Frame {
    /// Read the pointer.
    Read,
    /// Buttons, which may claim a press before the board sees it.
    Buttons,
    /// Board gestures, hints and menu actions.
    Act,
    /// Make the screen match the game.
    Draw,
}

fn main() {
    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title: "Begilded".into(),
                    resolution: (1280, 720).into(),
                    fit_canvas_to_parent: true,
                    ..default()
                }),
                ..default()
            })
            .set(AssetPlugin {
                // Web servers often answer a missing .meta file with an HTML page.
                meta_check: AssetMetaCheck::Never,
                ..default()
            }),
    )
    .configure_sets(
        Update,
        (Frame::Read, Frame::Buttons, Frame::Act, Frame::Draw).chain(),
    )
    .add_plugins((
        layout::plugin,
        input::plugin,
        game::plugin,
        gem::plugin,
        flame::plugin,
        blast::plugin,
        warp::plugin,
        board::plugin,
        effects::plugin,
        ui::plugin,
    ));
    #[cfg(not(target_arch = "wasm32"))]
    app.add_plugins(demo::plugin);
    app.run();
}
