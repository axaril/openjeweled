//! The main menu: the name of the game, a row of turning gems, and what there is to play.

use super::{
    Dialog, Places, When,
    intro::{Flying, Intro, Name},
    spawn_dialog,
    widgets::{Button, INK, Note, set_text, text},
};
use crate::{
    Frame,
    game::{Action, Game},
    gem::{self, GemMaterial},
    layout::{CELL, Orientation, at, z},
    save::SavedGame,
    sim::{COLORS, Variant},
};
use bevy::{mesh::MeshTag, prelude::*};
use std::f32::consts::TAU;

const CLASSIC_KEY: &str = "Enter";

/// A new way to play gets a row here.
const ROWS: &[(&str, &str, Action)] = &[
    ("CLASSIC", CLASSIC_KEY, Action::Play(Variant::Classic)),
    ("BLITZ", "1 minute", Action::Play(Variant::Blitz)),
    ("TWIST", "Turn 2x2", Action::Play(Variant::Twist)),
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

/// How far things are above the middle of the view. For the panel, its top: it grows downwards.
const NAME_ABOVE: f32 = 340.0;
const GEMS_ABOVE: f32 = 170.0;
const PANEL_ABOVE: f32 = 40.0;
/// How much nearer each gem is than the one before, so that they pass in the same order.
const GEM_DEPTH: f32 = 0.01;

impl Places {
    /// The panel of the main menu.
    pub fn title_menu(&self) -> Dialog {
        let mut middle = self.middle - Vec2::Y * PANEL_ABOVE;
        middle.y += self.dialog_size(ROWS.len()).y / 2.0;
        self.dialog(middle, ROWS.len())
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
        (turn, show_saved_game)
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
        for (color, (mesh, material)) in looks.iter().enumerate() {
            let from_middle = color as f32 - (COLORS - 1) as f32 / 2.0;
            let middle = places.title_gems();
            let home = Vec2::X * from_middle * SPACING;
            let depth = z::GEMS + GEM_DEPTH * color as f32;
            let angle = color as f32 / COLORS as f32 * TAU;
            commands.spawn((
                shown,
                Ornament(angle),
                Flying {
                    color,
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
        spawn_dialog(&mut commands, shown, "PLAY", ROWS, &menu, z::HUD);
    }
}

fn turn(time: Res<Time>, intro: Res<Intro>, mut gems: Query<(&Ornament, &mut MeshTag)>) {
    let turned = time.elapsed_secs_wrapped() / TURN * TAU + intro.spin();
    for (Ornament(ahead), mut tag) in &mut gems {
        tag.set_if_neq(gem::pack(turned + ahead, 1.0, 0.0));
    }
}

/// Beside a way to play, show the level of the game that it goes on with, or else its usual note.
fn show_saved_game(
    saved: Res<SavedGame>,
    buttons: Query<(&Button, &Children)>,
    mut notes: Query<&mut Text2d, With<Note>>,
) {
    for (button, children) in &buttons {
        let Action::Play(variant) = button.action() else {
            continue;
        };
        let usual = ROWS
            .iter()
            .find(|(_, _, action)| *action == button.action());
        let content = match (saved.sim(variant), usual) {
            (Some(sim), _) => format!("Level {}", sim.level),
            (None, Some((_, note, _))) => note.to_string(),
            (None, None) => continue,
        };
        for &child in children {
            if let Ok(mut note) = notes.get_mut(child) {
                set_text(&mut note, content.clone());
            }
        }
    }
}
