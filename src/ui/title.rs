//! The main menu: the name of the game, a row of turning gems, and what there is to play.

use super::{
    Places, When,
    intro::{Flying, Intro, Name},
    places::{Grid, STRIP_GAP},
    widgets::{Button, INK, Note, set_text, spawn_strips, text},
};
use crate::{
    Frame,
    game::{Action, Game, SavedGame},
    graphics::gem::{self, GemMaterial},
    sim::{COLORS, SavedSim, TICK_HZ, Variant},
    window::layout::{CELL, Orientation, at, z},
};
use bevy::{mesh::MeshTag, prelude::*};
use std::f32::consts::TAU;

const CLASSIC_KEY: &str = "Enter";

/// A new way to play gets a row here.
const ROWS: &[(&str, &str, Action)] = &[
    ("CLASSIC", CLASSIC_KEY, Action::Play(Variant::Classic)),
    ("BLITZ", "1 minute", Action::Play(Variant::Blitz)),
    ("ALCHEMY BLITZ", "2:30", Action::Play(Variant::Alchemy)),
    ("SETTINGS", "", Action::ToggleSettings),
    // A web page has nothing to quit to.
    #[cfg(not(target_arch = "wasm32"))]
    ("QUIT", "", Action::Quit),
];

/// The size of the name. As wide as fits in portrait.
const NAME: f32 = 118.0;
/// Between the middles of two gems.
const SPACING: f32 = 136.0;
/// How long a gem takes to turn once, in seconds.
const TURN: f32 = 9.0;

/// The size of a button, before scaling.
const BUTTON: Vec2 = Vec2::new(460.0, 64.0);

/// How far things are above the middle of the view. For the menu, its top: it grows downwards.
const NAME_ABOVE: f32 = 340.0;
const GEMS_ABOVE: f32 = 170.0;
const MENU_ABOVE: f32 = 40.0;
/// How much nearer each gem is than the one before, so that they pass in the same order.
const GEM_DEPTH: f32 = 0.01;

impl Places {
    /// The buttons of the main menu.
    pub fn title_menu(&self) -> Grid {
        let size = BUTTON * self.scale;
        Grid {
            first: self.middle + Vec2::Y * (size.y / 2.0 - MENU_ABOVE),
            size,
            per_column: ROWS.len(),
            gap: Vec2::new(0.0, STRIP_GAP),
            scale: self.scale,
        }
    }

    /// The middle of the row of gems in the main menu.
    pub fn title_gems(&self) -> Vec2 {
        self.middle - Vec2::Y * GEMS_ABOVE
    }
}

/// A gem that only decorates. It turns ahead of the first one by this angle.
#[derive(Component)]
struct Ornament(f32);

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(
        Update,
        (turn, show_saved_games)
            .run_if(|game: Res<Game>| game.is_at_title())
            .in_set(Frame::Draw),
    );
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<GemMaterial>>,
) {
    // Not those of the board, which are cut off at its top and lit by its special gems.
    let looks = gem::build(&mut meshes, &mut materials, 1e6);
    for on in Orientation::ALL {
        let places = Places::of(on);
        let shown = When::Title.on(on);
        commands.spawn((
            shown,
            Name,
            text("OPENJEWELED", NAME, 0.12, INK),
            at(places.middle - Vec2::Y * NAME_ABOVE, z::HUD),
        ));
        for (index, (mesh, material)) in looks.iter().enumerate() {
            let from_middle = index as f32 - (COLORS - 1) as f32 / 2.0;
            let middle = places.title_gems();
            let home = Vec2::X * from_middle * SPACING;
            let depth = z::GEMS + GEM_DEPTH * index as f32;
            let angle = index as f32 / COLORS as f32 * TAU;
            commands.spawn((
                shown,
                Ornament(angle),
                Flying {
                    index,
                    middle,
                    home,
                },
                Mesh2d(mesh.clone()),
                MeshMaterial2d(material.clone()),
                gem::pack(angle, 1.0, 0.0),
                at(middle + home, depth).with_scale(Vec3::new(CELL / 2.0, CELL / 2.0, 1.0)),
            ));
        }
        let menu = places.title_menu();
        spawn_strips(&mut commands, shown, ROWS, &menu);
    }
}

fn turn(time: Res<Time>, intro: Res<Intro>, mut gems: Query<(&Ornament, &mut MeshTag)>) {
    let turned = time.elapsed_secs_wrapped() / TURN * TAU + intro.spin();
    for (Ornament(ahead), mut tag) in &mut gems {
        tag.set_if_neq(gem::pack(turned + ahead, 1.0, 0.0));
    }
}

/// Beside each way to play, show how far the game is that it goes on with, if there is one.
fn show_saved_games(
    saved: Res<SavedGame>,
    buttons: Query<(&Button, &Children)>,
    mut notes: Query<&mut Text2d, With<Note>>,
) {
    for (button, children) in &buttons {
        let row = ROWS
            .iter()
            .find(|(_, _, action)| *action == button.action());
        let Some(&(_, usual, Action::Play(variant))) = row else {
            continue;
        };
        let content = saved.sim(variant).map_or(usual.to_string(), progress);
        for &child in children {
            if let Ok(mut note) = notes.get_mut(child) {
                set_text(&mut note, content.clone());
            }
        }
    }
}

/// The level of a saved game, or the time it has left.
fn progress(saved: &SavedSim) -> String {
    if let Some(level) = saved.level() {
        return format!("Level {level}");
    }
    let seconds = saved.time_left().unwrap_or(0).div_ceil(TICK_HZ as u32);
    format!("{}:{:02} left", seconds / 60, seconds % 60)
}
