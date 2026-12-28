//! The tiles below the gems in alchemy blitz, drawn by `tiles.wesl`: stone, lead or gold. Each fades
//! smoothly into the next, spreading from what has flipped them. A board that is all gold lifts off towards
//! the player and fades away, which reveals the next one below it.

use crate::{
    Frame,
    game::{Game, Perform, SimEvent},
    graphics::{material::premultiplied_material, rehearsal},
    sim::{Event, Metal, Pos, SIZE, Variant, positions},
    window::layout::{BOARD, BOARD_SIZE, at, visible_if, z},
};
use bevy::{
    asset::embedded_asset,
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderType},
    sprite_render::Material2dPlugin,
};

/// How long a tile takes to fade into another metal, in seconds.
const FADE: f32 = 0.45;
/// How much later a tile changes for each cell between it and what flips it.
const STEP: f32 = 0.035;
/// How long the finished board is seen in gold before it lifts off, in seconds. Its last tiles still turn
/// to gold during that.
const ADMIRED: f32 = 0.75;
/// How long it takes to lift off, and how much larger it is by then.
const LIFT: f32 = 0.8;
const LIFT_GROWTH: f32 = 0.25;

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "tiles.wesl");
    app.add_plugins(Material2dPlugin::<TilesMaterial>::default())
        .add_systems(Startup, setup)
        .add_systems(Update, show.in_set(Frame::Draw));
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
struct TilesMaterial {
    #[uniform(0)]
    look: Look,
}

/// Must match `Look` in `tiles.wesl`, which explains it.
#[derive(Clone, Copy, PartialEq, ShaderType)]
struct Look {
    tiles: [Vec4; SIZE * SIZE],
}

premultiplied_material!(TilesMaterial, fragment "graphics/board/tiles.wesl");

/// A tile as it is shown, which lags behind the game.
#[derive(Clone, Copy, Default, Debug)]
struct Tile {
    /// What it is made of, or was before it began to fade.
    shown: Metal,
    /// What it fades into, and how far it has got, from 0 to 1.
    fading: Option<(Metal, f32)>,
    /// Seconds until it may begin to fade.
    delay: f32,
}

impl Tile {
    /// `metal` is what it is to become.
    fn advance(&mut self, metal: Metal, dt: f32) {
        self.delay = (self.delay - dt).max(0.0);
        if self.fading.is_none() && self.delay == 0.0 && self.shown != metal {
            self.fading = Some((metal, 0.0));
        }
        if let Some((to, progress)) = &mut self.fading {
            *progress += dt / FADE;
            if *progress >= 1.0 {
                self.shown = *to;
                self.fading = None;
            }
        }
    }

    /// `opacity` is that of the whole board.
    fn look(&self, opacity: f32) -> Vec4 {
        let (to, progress) = self.fading.unwrap_or((self.shown, 0.0));
        let faded = smooth(progress);
        Vec4::new(number(self.shown), number(to), faded, opacity)
    }
}

/// From 0 to 1, but slow at both ends.
fn smooth(x: f32) -> f32 {
    x * x * (3.0 - 2.0 * x)
}

/// As the shader knows it.
fn number(metal: Metal) -> f32 {
    match metal {
        Metal::Base => 0.0,
        Metal::Lead => 1.0,
        Metal::Gold => 2.0,
    }
}

/// All tiles of a board, row by row.
#[derive(Component, Clone)]
struct Tiles([Tile; SIZE * SIZE]);

impl Default for Tiles {
    fn default() -> Self {
        Self([Tile::default(); SIZE * SIZE])
    }
}

impl Tiles {
    fn at(&mut self, p: Pos) -> &mut Tile {
        &mut self.0[p.row * SIZE + p.col]
    }

    /// Have the tiles that something has flipped wait for their turn.
    fn flip(&mut self, from: Pos, flipped: &[Pos]) {
        for &p in flipped {
            let tile = self.at(p);
            // One that waits already is not held up again.
            if tile.delay == 0.0 {
                tile.delay = STEP * steps(from, p);
            }
        }
    }

    fn look(&self, opacity: f32) -> Look {
        Look {
            tiles: self.0.map(|tile| tile.look(opacity)),
        }
    }
}

/// The board that was finished last, above the one that is played on.
#[derive(Component)]
struct Finished {
    /// Seconds since it was finished.
    age: f32,
}

impl Finished {
    /// One that is out of sight.
    const GONE: Self = Self {
        age: ADMIRED + LIFT,
    };

    fn is_gone(&self) -> bool {
        self.age >= Self::GONE.age
    }

    /// How large it is and how opaque.
    fn lifted(&self) -> (f32, f32) {
        let progress = ((self.age - ADMIRED) / LIFT).clamp(0.0, 1.0);
        // It sets off slowly.
        let scale = 1.0 + LIFT_GROWTH * progress.powf(1.5);
        (scale, 1.0 - smooth(progress))
    }
}

/// How far apart two places are, in cells, as the crow flies.
fn steps(a: Pos, b: Pos) -> f32 {
    let across = a.col.abs_diff(b.col) as f32;
    let down = a.row.abs_diff(b.row) as f32;
    across.hypot(down)
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<TilesMaterial>>,
) {
    let mesh = meshes.add(Rectangle::from_size(Vec2::splat(BOARD_SIZE)));
    let mut layer = |depth| {
        let look = Tiles::default().look(1.0);
        (
            Tiles::default(),
            Mesh2d(mesh.clone()),
            MeshMaterial2d(materials.add(TilesMaterial { look })),
            at(BOARD + BOARD_SIZE / 2.0, depth),
            Visibility::Hidden,
        )
    };
    let current = layer(z::TILES + 0.5);
    commands.spawn(rehearsal(&current.1.0, &current.2.0, 1.0));
    commands.spawn(current);
    // Below the gems, so that it does not get in the way of playing on.
    commands.spawn((layer(z::TILES + 1.0), Finished::GONE));
}

type Layer = (
    &'static mut Tiles,
    &'static MeshMaterial2d<TilesMaterial>,
    &'static mut Visibility,
);

fn show(
    game: Res<Game>,
    time: Res<Time>,
    mut events: MessageReader<SimEvent>,
    mut actions: MessageReader<Perform>,
    mut materials: ResMut<Assets<TilesMaterial>>,
    current: Single<Layer, Without<Finished>>,
    finished: Single<(Layer, &mut Finished, &mut Transform)>,
) {
    let (mut tiles, material, mut visibility) = current.into_inner();
    let ((mut old_tiles, old_material, mut old_visibility), mut finished, mut transform) =
        finished.into_inner();
    let sim = game.visible_sim();
    let is_shown = !game.is_at_title() && sim.variant() == Variant::Alchemy;
    visibility.set_if_neq(visible_if(is_shown));
    let is_new = actions.read().any(|Perform(action)| action.changes_scene());
    if is_new || !is_shown {
        // Another game starts with tiles that are at rest already.
        // Those of a saved game may have been turned.
        *tiles = Tiles::default();
        for p in positions() {
            tiles.at(p).shown = sim.metal(p).unwrap_or_default();
        }
        *finished = Finished::GONE;
    }
    for SimEvent(event) in events.read().filter(|_| is_shown) {
        match event {
            Event::Flipped { from, tiles: p, .. } => tiles.flip(*from, p),
            Event::BoardGilded { .. } => {
                *old_tiles = std::mem::take(&mut *tiles);
                *finished = Finished { age: 0.0 };
            }
            _ => {}
        }
    }
    old_visibility.set_if_neq(visible_if(!finished.is_gone()));
    if !is_shown {
        return;
    }
    let dt = if game.is_stopped() {
        0.0
    } else {
        time.delta_secs()
    };
    for p in positions() {
        tiles.at(p).advance(sim.metal(p).unwrap_or_default(), dt);
    }
    set_look(&mut materials, material, tiles.look(1.0));

    if !finished.is_gone() {
        finished.age += dt;
        for tile in &mut old_tiles.0 {
            tile.advance(Metal::Gold, dt);
        }
        let (scale, opacity) = finished.lifted();
        transform.scale = Vec2::splat(scale).extend(1.0);
        set_look(&mut materials, old_material, old_tiles.look(opacity));
    }
}

/// Sent to the graphics card only when something moves.
fn set_look(
    materials: &mut Assets<TilesMaterial>,
    material: &MeshMaterial2d<TilesMaterial>,
    look: Look,
) {
    if materials
        .get(&material.0)
        .is_some_and(|old| old.look != look)
        && let Some(mut material) = materials.get_mut(&material.0)
    {
        material.look = look;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    #[test]
    fn a_finished_board_is_all_gold_before_it_lifts_off() {
        let mut tiles = Tiles::default();
        for p in positions() {
            // The last row to change is still lead, and has only begun to be.
            let is_last = p.row == 7;
            let tile = tiles.at(p);
            tile.shown = if is_last { Metal::Base } else { Metal::Gold };
            tile.fading = is_last.then_some((Metal::Lead, 0.5));
        }
        let row: Vec<Pos> = positions().filter(|p| p.row == 7).collect();
        tiles.flip(Pos::new(7, 0), &row);
        for _ in 0..(ADMIRED / DT) as u32 {
            for tile in &mut tiles.0 {
                tile.advance(Metal::Gold, DT);
            }
        }
        assert!(tiles.0.iter().all(|tile| tile.shown == Metal::Gold
            || matches!(tile.fading, Some((Metal::Gold, progress)) if progress > 0.5)));
    }

    #[test]
    fn a_finished_board_grows_as_it_fades_away() {
        assert_eq!(Finished { age: ADMIRED }.lifted(), (1.0, 1.0));
        let (mut scale, mut opacity) = (1.0, 1.0);
        for tenth in 1..=10 {
            let age = ADMIRED + LIFT * tenth as f32 / 10.0;
            let (larger, fainter) = Finished { age }.lifted();
            assert!(larger > scale && fainter < opacity);
            (scale, opacity) = (larger, fainter);
        }
        assert!(opacity < 1e-3 && Finished::GONE.is_gone());
    }
}
