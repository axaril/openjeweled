//! The main menu: the name of the game, and what there is to play.

use super::{
    Places,
    kit::{Button, INK, NOTE_SPACING, Notes, Painter, Row, spawn_dialog, text},
    name::{self, Name, NameMaterial},
    places::{DIALOG, Dialog, Grid, STRIP_GAP},
    shown::When,
};
use crate::{
    Frame,
    game::{Action, Game, SavedGame},
    sim::Variant,
};
use bevy::prelude::*;

/// How many columns of buttons there are.
const COLUMNS: usize = 2;

/// What is in a cell of the menu that has no button yet.
const NOTHING_YET: &str = "???";

/// The cells of the menu, one column after the other: the ways to play without a clock, then those against it.
/// None where there is no button yet.
fn cells() -> Vec<Option<Row>> {
    let play = |variant: Variant| Some(Row::new(variant.info().label, Action::Choose(variant)));
    let settings = Some(Row::new("SETTINGS", Action::ToggleSettings));
    let mut cells = vec![
        play(Variant::Classic),
        play(Variant::Stratamax),
        play(Variant::Poker),
    ];
    // A web page has nothing to quit to. Without that, the others fill the columns.
    if cfg!(target_arch = "wasm32") {
        cells.extend([play(Variant::Blitz), play(Variant::Alchemy), settings]);
    } else {
        let quit = Some(Row::new("QUIT", Action::Quit));
        cells.extend([settings, play(Variant::Blitz), play(Variant::Alchemy)]);
        cells.extend([None, quit]);
    }
    cells
}

/// How many buttons there are to choose from if there is a saved game.
const CHOICES: usize = 3;

/// Those buttons. How far the saved game is gets shown beside the first.
fn choices(variant: Variant) -> [Row; CHOICES] {
    [
        Row::new("CONTINUE", Action::Play(variant)),
        Row::new("NEW GAME", Action::StartOver(variant)),
        Row::new("BACK", Action::CancelChoice).note("Esc"),
    ]
}

/// The height of a button, before scaling. Together, the columns are as wide as the name.
const BUTTON: f32 = 64.0;

/// The size of the text that says what a way to play is about, before scaling.
const ABOUT: f32 = 20.0;

/// How far things are above the middle of the view. For the menu, its top: it grows downwards.
const NAME_ABOVE: f32 = 210.0;
const ABOUT_ABOVE: f32 = 88.0;
const MENU_ABOVE: f32 = 40.0;

impl Places {
    /// The buttons of the main menu.
    pub fn title_menu(&self) -> Grid {
        let gaps = STRIP_GAP * (COLUMNS - 1) as f32;
        let size = Vec2::new((name::WIDTH - gaps) / COLUMNS as f32, BUTTON * self.scale);
        let corner = self.middle - Vec2::new(name::WIDTH / 2.0, MENU_ABOVE);
        Grid {
            first: corner + size / 2.0,
            size,
            per_column: cells().len().div_ceil(COLUMNS),
            gap: Vec2::splat(STRIP_GAP),
            scale: self.scale,
        }
    }

    /// The middle of the button of the main menu that does this.
    // Only the demo needs it, and the tests.
    #[cfg_attr(any(not(debug_assertions), target_arch = "wasm32"), allow(dead_code))]
    pub fn title_button(&self, action: Action) -> Option<Vec2> {
        let is_it = |cell: &Option<Row>| cell.is_some_and(|row| row.action == action);
        Some(self.title_menu().middle(cells().iter().position(is_it)?))
    }

    /// The middle of the name in the main menu.
    pub fn title_name(&self) -> Vec2 {
        self.middle - Vec2::Y * NAME_ABOVE
    }

    /// The middle of the line below that.
    fn title_about(&self) -> Vec2 {
        self.middle - Vec2::Y * ABOUT_ABOVE
    }

    /// The question whether to go on with a saved game, in the main menu.
    pub fn choice(&self) -> Dialog {
        self.dialog(DIALOG, CHOICES)
    }
}

/// What a way to play is about, below the name of the game while the pointer is over its button.
#[derive(Component)]
struct About(Variant);

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(
        Update,
        (show_saved_games, show_abouts)
            .run_if(|game: Res<Game>| game.is_at_title())
            .in_set(Frame::Draw),
    );
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<NameMaterial>>,
) {
    let name = name::build(&mut meshes, &mut materials);
    for (on, places) in Places::all() {
        let mut painter = Painter::new(&mut commands, When::Title.on(on), places.scale);
        painter.spawn(places.title_name(), (Name, name.clone()));
        let menu = places.title_menu();
        for (i, cell) in cells().into_iter().enumerate() {
            match cell {
                Some(row) => painter.strip(row, &menu, i),
                None => painter.empty_strip(NOTHING_YET, &menu, i),
            }
        }
        for variant in Variant::ALL {
            let about = text(
                variant.info().about,
                ABOUT * places.scale,
                NOTE_SPACING,
                INK.with_alpha(0.0),
            );
            painter.spawn(places.title_about(), (About(variant), about));
        }
        for variant in Variant::ALL {
            let shown = When::Choice(variant).on(on);
            let (label, rows) = (variant.info().label, choices(variant));
            spawn_dialog(&mut commands, shown, label, &rows, &places.choice());
        }
    }
}

/// These come and go with the light of their buttons.
fn show_abouts(buttons: Query<&Button>, mut abouts: Query<(&About, &mut TextColor)>) {
    for (&About(variant), mut color) in &mut abouts {
        // There is a button for each orientation, and only one of them can be lit.
        let light = (buttons.iter())
            .filter_map(|button| button.light_for(Action::Choose(variant)))
            .fold(0.0, f32::max);
        color.set_if_neq(TextColor(INK.with_alpha(light)));
    }
}

/// Beside the button to continue, show how far the saved game is.
fn show_saved_games(saved: Res<SavedGame>, mut notes: Notes) {
    notes.show(|action| match action {
        Action::Play(variant) => Some(
            saved
                .sim(variant)
                .map(variant.info().how_far)
                .unwrap_or_default(),
        ),
        _ => None,
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        ui::kit::LETTER,
        window::layout::{BOARD_SIZE, Orientation},
    };

    #[test]
    fn every_way_to_play_has_a_button_on_the_screen() {
        for (on, places) in Places::all() {
            let menu = places.title_menu();
            assert_eq!(cells().len(), COLUMNS * menu.per_column);
            for i in 0..cells().len() {
                let area = menu.area(i);
                assert!(on.view(0.0).contains(area.min) && on.view(0.0).contains(area.max));
            }
            let buttons = Variant::ALL.map(|variant| places.title_button(Action::Choose(variant)));
            assert!(buttons.iter().all(Option::is_some));
        }
    }

    #[test]
    fn what_each_is_about_fits_in_portrait() {
        let size = ABOUT * Places::of(Orientation::Portrait).scale;
        for variant in Variant::ALL {
            let letters = variant.info().about.chars().count() as f32;
            let width = letters * size * (LETTER + NOTE_SPACING);
            assert!(width <= BOARD_SIZE, "{variant:?}");
        }
    }
}
