//! The dialog with the settings, in the main menu. A click on a row goes on to its next choice.

use super::{
    Places, When, spawn_dialog,
    widgets::{Button, Note, set_text},
};
use crate::{
    Frame,
    game::{Action, Erasure},
    settings::{Setting, Settings},
    window::layout::{Orientation, z},
};
use bevy::prelude::*;

pub(super) const ROWS: &[(&str, &str, Action)] = &[
    ("FRAME LIMIT", "", Action::Change(Setting::FrameLimit)),
    ("EDGE SMOOTHING", "", Action::Change(Setting::Smoothing)),
    ("RENDER RESOLUTION", "", Action::Change(Setting::Resolution)),
    ("DISTORTION", "", Action::Change(Setting::Distortion)),
    // On the web it is always on.
    #[cfg(not(target_arch = "wasm32"))]
    ("VSYNC", "", Action::Change(Setting::Vsync)),
    ("ERASE ALL DATA", "", Action::Erase),
    ("CLOSE", "Esc", Action::ToggleSettings),
];

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(
        Update,
        show_choices
            .run_if(resource_changed::<Settings>.or_else(resource_changed::<Erasure>))
            .in_set(Frame::Draw),
    );
}

fn setup(mut commands: Commands) {
    for on in Orientation::ALL {
        let dialog = Places::of(on).settings();
        let shown = When::Settings.on(on);
        let z = z::DIALOG + 2.0;
        spawn_dialog(&mut commands, shown, "SETTINGS", ROWS, &dialog, z);
    }
}

fn show_choices(
    settings: Res<Settings>,
    erasure: Res<Erasure>,
    buttons: Query<(&Button, &Children)>,
    mut notes: Query<&mut Text2d, With<Note>>,
) {
    for (button, children) in &buttons {
        let choice = match button.action() {
            Action::Change(setting) => settings.describe(setting),
            Action::Erase => erasure.describe().to_string(),
            _ => continue,
        };
        for &child in children {
            if let Ok(mut note) = notes.get_mut(child) {
                set_text(&mut note, choice.clone());
            }
        }
    }
}
