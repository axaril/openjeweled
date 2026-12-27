//! The dialog with the settings, in the main menu. A click on a row goes on to its next choice.

use super::{
    Places,
    kit::{Notes, Row, spawn_dialog},
    places::{Dialog, WIDE_DIALOG},
    shown::When,
};
use crate::{
    Frame,
    game::{Action, Erasure},
    settings::{Setting, Settings},
};
use bevy::prelude::*;

const ROWS: &[Row] = &[
    Row::new("FRAME LIMIT", Action::Change(Setting::FrameLimit)),
    Row::new("EDGE SMOOTHING", Action::Change(Setting::Smoothing)),
    Row::new("RENDER RESOLUTION", Action::Change(Setting::Resolution)),
    Row::new("DISTORTION", Action::Change(Setting::Distortion)),
    // On the web it is always on.
    #[cfg(not(target_arch = "wasm32"))]
    Row::new("VSYNC", Action::Change(Setting::Vsync)),
    Row::new("ERASE ALL DATA", Action::Erase),
    Row::new("CLOSE", Action::ToggleSettings).note("Esc"),
];

impl Places {
    /// The settings, in the main menu.
    pub fn settings(&self) -> Dialog {
        self.dialog(WIDE_DIALOG, ROWS.len())
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(
        Update,
        show_choices
            .run_if(resource_changed::<Settings>.or_else(resource_changed::<Erasure>))
            .in_set(Frame::Draw),
    );
}

fn setup(mut commands: Commands) {
    for (on, places) in Places::all() {
        let shown = When::Settings.on(on);
        spawn_dialog(&mut commands, shown, "SETTINGS", ROWS, &places.settings());
    }
}

fn show_choices(settings: Res<Settings>, erasure: Res<Erasure>, mut notes: Notes) {
    notes.show(|action| match action {
        Action::Change(setting) => Some(settings.describe(setting)),
        Action::Erase => Some(erasure.describe().to_string()),
        _ => None,
    });
}
