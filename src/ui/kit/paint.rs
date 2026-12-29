//! Spawns the parts of the interface.

use super::{
    accordion::Member,
    button::{Ink, Row, button, write_row},
    panel::{self, Panel},
    style::{
        ACCENT, BLEED, INSET, LABEL, LABEL_SPACING, LETTER, LINE, MUTED, NUMBER_SPACING, RULE,
        SQUARE, TITLE, TITLE_SPACING,
    },
    text::text,
};
use crate::{
    Frame,
    settings::Settings,
    ui::{
        places::{Dialog, Grid},
        shown::Shown,
    },
    window::layout::{MainCamera, at, z},
};
use bevy::{prelude::*, sprite::Anchor};

pub fn plugin(app: &mut App) {
    app.add_systems(Update, thicken_rules.in_set(Frame::Draw));
}

/// Spawns things that are on screen at the same time, at the same depth and scale.
pub struct Painter<'a, 'w, 's> {
    commands: &'a mut Commands<'w, 's>,
    pub shown: Shown,
    scale: f32,
    z: f32,
    /// The part of an accordion that everything belongs to from now on.
    pub member: Option<Member>,
}

impl<'a, 'w, 's> Painter<'a, 'w, 's> {
    /// Beside the board or on the main menu.
    pub fn new(commands: &'a mut Commands<'w, 's>, shown: Shown, scale: f32) -> Self {
        Self {
            commands,
            shown,
            scale,
            z: z::HUD,
            member: None,
        }
    }

    /// On the panel of a dialog, which it does not spawn.
    pub fn on_dialog(commands: &'a mut Commands<'w, 's>, shown: Shown, scale: f32) -> Self {
        Self {
            z: z::DIALOG + 2.0,
            ..Self::new(commands, shown, scale)
        }
    }

    /// The same at another depth.
    pub fn at_depth(self, z: f32) -> Self {
        Self { z, ..self }
    }

    /// For what follows.
    pub fn set_scale(&mut self, scale: f32) {
        self.scale = scale;
    }

    pub fn scale(&self) -> f32 {
        self.scale
    }

    /// Spawn anything with its middle, or its [`Anchor`], at a point in design space.
    pub fn spawn(&mut self, place: Vec2, bundle: impl Bundle) -> EntityCommands<'_> {
        self.spawn_above(0.0, place, bundle)
    }

    /// The same, but so much nearer than the rest.
    pub fn spawn_above(
        &mut self,
        nearer: f32,
        place: Vec2,
        bundle: impl Bundle,
    ) -> EntityCommands<'_> {
        let place = at(place, self.z + nearer);
        self.spawn_placed((place, bundle))
    }

    /// Panels have a place and a depth of their own.
    pub fn panel(&mut self, panel: (Panel, Transform)) -> EntityCommands<'_> {
        self.spawn_placed(panel)
    }

    /// Spawn what has a transform already.
    pub fn spawn_placed(&mut self, bundle: impl Bundle) -> EntityCommands<'_> {
        let mut entity = self.commands.spawn((self.shown, bundle));
        if let Some(member) = self.member {
            entity.insert(member);
        }
        entity
    }

    /// Text that begins at `left`. Its size is before scaling, as are those below.
    pub fn text_from(
        &mut self,
        left: Vec2,
        content: &str,
        size: f32,
        color: Color,
    ) -> EntityCommands<'_> {
        self.text_at(left, Anchor::CENTER_LEFT, content, size, color)
    }

    /// Text that ends at `right`.
    pub fn text_to(
        &mut self,
        right: Vec2,
        content: &str,
        size: f32,
        color: Color,
    ) -> EntityCommands<'_> {
        self.text_at(right, Anchor::CENTER_RIGHT, content, size, color)
    }

    fn text_at(
        &mut self,
        place: Vec2,
        anchor: Anchor,
        content: &str,
        size: f32,
        color: Color,
    ) -> EntityCommands<'_> {
        let text = text(content, size * self.scale, NUMBER_SPACING, color);
        self.spawn(place, (text, anchor))
    }

    /// A horizontal line.
    pub fn rule(&mut self, middle: Vec2, width: f32) {
        self.spawn(
            middle,
            (Rule, Sprite::from_color(RULE, Vec2::new(width, LINE))),
        );
    }

    /// A small square and a title. Returns how wide they are.
    pub fn label(&mut self, title: &str, left: Vec2) -> f32 {
        let scale = self.scale;
        self.spawn(left, square(scale));
        let start = 2.0 * SQUARE * scale;
        self.spawn(
            left + Vec2::X * start,
            (
                text(title, TITLE * scale, TITLE_SPACING, MUTED),
                Anchor::CENTER_LEFT,
            ),
        );
        start + title.len() as f32 * TITLE * scale * (LETTER + TITLE_SPACING)
    }

    /// The same with a line that fills the rest of the width.
    pub fn heading(&mut self, title: &str, left: Vec2, width: f32) {
        let end = self.label(title, left) + SQUARE * self.scale;
        let middle = Vec2::new(left.x + (end + width) / 2.0, left.y);
        self.rule(middle, width - end);
    }

    /// Buttons in one or more columns, with rules around them.
    pub fn rows(&mut self, rows: &[Row], grid: &Grid) {
        for (i, &row) in rows.iter().enumerate() {
            if i % grid.per_column == 0 {
                self.rule(grid.top(i), grid.size.x);
            }
            self.row(row, grid, i);
        }
    }

    /// One of those, with only the rule below it.
    pub fn row(&mut self, row: Row, grid: &Grid, i: usize) {
        let (size, scale) = (grid.size, grid.scale);
        self.rule(grid.bottom(i), size.x);
        let half = size.x / 2.0;
        let area = size + Vec2::new(2.0 * BLEED * scale, LINE);
        // Over the rules.
        self.spawn_above(1.0, grid.middle(i), button(row.action, area))
            .with_children(|button| write_row(button, row, -half, half, scale));
    }

    /// Buttons that are each a strip, with a square before the label.
    pub fn strips(&mut self, rows: &[Row], grid: &Grid) {
        for (i, &row) in rows.iter().enumerate() {
            self.strip(row, grid, i);
        }
    }

    /// One of those.
    pub fn strip(&mut self, row: Row, grid: &Grid, i: usize) {
        self.panel(panel::button(grid.area(i)));
        self.spawn(grid.middle(i), button(row.action, grid.size))
            .with_children(|strip| fill_strip(strip, row, grid));
    }

    /// In place of one of those, where there is no button yet.
    pub fn empty_strip(&mut self, label: &str, grid: &Grid, i: usize) {
        self.panel(panel::strip(grid.area(i)));
        let label = text(label, LABEL * grid.scale, LABEL_SPACING, MUTED);
        self.spawn(grid.middle(i), label);
    }

    /// What looks like the first of those, but cannot be pressed.
    pub fn caption(&mut self, row: Row, grid: &Grid) {
        let z = self.z;
        self.panel(panel::strip_at(grid.area(0), z))
            .with_children(|strip| fill_strip(strip, row, grid));
    }
}

/// A whole dialog: its panel, a heading and rows of buttons.
pub fn spawn_dialog(
    commands: &mut Commands,
    shown: Shown,
    title: &str,
    rows: &[Row],
    dialog: &Dialog,
) {
    let grid = &dialog.buttons;
    let mut painter = Painter::on_dialog(commands, shown, grid.scale);
    painter.panel(panel::dialog(dialog.area));
    painter.heading(title, dialog.heading, grid.size.x);
    painter.rows(rows, grid);
}

/// The small square before a title or a label, which begins twice its width further on.
fn square(scale: f32) -> impl Bundle {
    (
        Ink(MUTED),
        Sprite::from_color(MUTED, Vec2::splat(SQUARE * scale)),
        Anchor::CENTER_LEFT,
    )
}

fn fill_strip(strip: &mut ChildSpawnerCommands, row: Row, grid: &Grid) {
    let end = grid.size.x / 2.0 - INSET * grid.scale;
    strip.spawn((square(grid.scale), Transform::from_xyz(-end, 0.0, 1.0)));
    let left = 2.0 * SQUARE * grid.scale - end;
    write_row(strip, row, left, end, grid.scale);
}

/// A line that is as wide as a pixel at least, or else it may fall between two of them.
#[derive(Component)]
struct Rule;

/// The picture may have fewer pixels than the window, see [`Settings::resolution`].
fn thicken_rules(
    settings: Res<Settings>,
    window: Single<&Window>,
    camera: Single<&Projection, With<MainCamera>>,
    mut rules: Query<&mut Transform, With<Rule>>,
) {
    let Projection::Orthographic(projection) = *camera else {
        return;
    };
    let pixels = window.physical_height() as f32 * settings.resolution.part();
    if pixels < 1.0 {
        return;
    }
    // A little more, for rounding.
    let pixel = 1.01 * projection.area.height() / pixels;
    let scale = (pixel / LINE).max(1.0);
    for mut place in &mut rules {
        if place.scale.y != scale {
            place.scale.y = scale;
        }
    }
}

/// What fills `area` from the left, see [`Filling::fill`].
#[derive(Component)]
pub struct Filling(Vec2);

pub fn filling(area: Rect, z: f32) -> impl Bundle {
    (
        Filling(area.size()),
        Sprite::from_color(ACCENT, Vec2::new(0.0, area.height())),
        Anchor::CENTER_LEFT,
        at(Vec2::new(area.min.x, area.center().y), z),
    )
}

impl Filling {
    /// `part` of the area, from 0 to 1.
    pub fn fill(&self, sprite: &mut Mut<Sprite>, part: f32, color: Color) {
        let size = Some(self.0 * Vec2::new(part, 1.0));
        if sprite.custom_size != size || sprite.color != color {
            sprite.custom_size = size;
            sprite.color = color;
        }
    }
}
