//! The tiles below the gems in alchemy blitz, drawn by `tiles.wesl`: stone, lead or gold. Each fades
//! smoothly into the next, spreading from what has flipped them. A board that is all gold flares up from where it
//! was finished, and fades back to stone.

use crate::{
    Frame,
    game::{Game, Perform, SimEvent},
    layout::{BOARD, BOARD_SIZE, at, visible_if, z},
    material::premultiplied_material,
    sim::{Event, Metal, Pos, SIZE, positions},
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
/// How long the finished board is seen in gold before the first tile fades back, and how much later
/// each does for each cell between it and the last one.
const ADMIRED: f32 = 0.55;
const WAVE_STEP: f32 = 0.075;
/// How long before that a tile flares up, and how long it takes to die down again.
const FLARE_RISE: f32 = 0.2;
const FLARE_FALL: f32 = 0.6;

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

premultiplied_material!(TilesMaterial, fragment "board/tiles.wesl");

/// A tile as it is shown, which lags behind the game.
#[derive(Clone, Copy, Default, Debug)]
struct Tile {
    /// What it is made of, or was before it began to fade.
    shown: Metal,
    /// What it fades into, and how far it has got, from 0 to 1.
    fading: Option<(Metal, f32)>,
    /// Seconds until it may begin to fade.
    delay: f32,
    /// Seconds for which it belongs to a finished board, and stays gold.
    gilded: f32,
    /// How brightly it flares, from 0 to 1.
    flare: f32,
}

impl Tile {
    /// `metal` is what it is made of in the game.
    fn advance(&mut self, metal: Metal, dt: f32) {
        self.delay = (self.delay - dt).max(0.0);
        let was_gilded = self.gilded > 0.0;
        self.gilded = (self.gilded - dt).max(0.0);
        let is_rising = was_gilded && self.gilded < FLARE_RISE;
        self.flare = if is_rising {
            (self.flare + dt / FLARE_RISE).min(1.0)
        } else {
            (self.flare - dt / FLARE_FALL).max(0.0)
        };
        let wanted = if self.gilded > 0.0 {
            Metal::Gold
        } else {
            metal
        };
        if self.fading.is_none() && self.delay == 0.0 && self.shown != wanted {
            self.fading = Some((wanted, 0.0));
        }
        if let Some((to, progress)) = &mut self.fading {
            *progress += dt / FADE;
            if *progress >= 1.0 {
                self.shown = *to;
                self.fading = None;
            }
        }
    }

    fn look(&self) -> Vec4 {
        let (to, progress) = self.fading.unwrap_or((self.shown, 0.0));
        // Slow at both ends.
        let faded = progress * progress * (3.0 - 2.0 * progress);
        Vec4::new(number(self.shown), number(to), faded, self.flare)
    }
}

/// As the shader knows it.
fn number(metal: Metal) -> f32 {
    match metal {
        Metal::Base => 0.0,
        Metal::Lead => 1.0,
        Metal::Gold => 2.0,
    }
}

/// All tiles, row by row.
#[derive(Component)]
struct Tiles([Tile; SIZE * SIZE]);

impl Tiles {
    fn at(&mut self, p: Pos) -> &mut Tile {
        &mut self.0[p.row * SIZE + p.col]
    }

    /// Have the tiles that something has flipped wait for their turn.
    fn answer(&mut self, event: &Event) {
        match event {
            Event::Flipped { from, tiles, .. } => {
                for &p in tiles {
                    let tile = self.at(p);
                    // One that waits already is not held up again.
                    if tile.delay == 0.0 {
                        tile.delay = STEP * steps(*from, p);
                    }
                }
            }
            Event::BoardGilded { from, .. } => {
                for p in positions() {
                    let tile = self.at(p);
                    tile.gilded = ADMIRED + WAVE_STEP * steps(*from, p);
                }
            }
            _ => {}
        }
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
    let look = Look {
        tiles: [Vec4::ZERO; SIZE * SIZE],
    };
    commands.spawn((
        Tiles([Tile::default(); SIZE * SIZE]),
        Mesh2d(meshes.add(Rectangle::from_size(Vec2::splat(BOARD_SIZE)))),
        MeshMaterial2d(materials.add(TilesMaterial { look })),
        at(BOARD + BOARD_SIZE / 2.0, z::TILES + 0.5),
        Visibility::Hidden,
    ));
}

fn show(
    game: Res<Game>,
    time: Res<Time>,
    mut events: MessageReader<SimEvent>,
    mut actions: MessageReader<Perform>,
    mut materials: ResMut<Assets<TilesMaterial>>,
    tiles: Single<(&mut Tiles, &MeshMaterial2d<TilesMaterial>, &mut Visibility)>,
) {
    let (mut tiles, material, mut visibility) = tiles.into_inner();
    let sim = game.visible_sim();
    let is_shown = !game.is_at_title() && sim.multiplier().is_some();
    visibility.set_if_neq(visible_if(is_shown));
    let is_new = actions.read().any(|Perform(action)| action.changes_scene());
    if is_new || !is_shown {
        // Another game starts with tiles that are at rest already.
        tiles.0 = [Tile::default(); SIZE * SIZE];
    }
    for SimEvent(event) in events.read().filter(|_| is_shown) {
        tiles.answer(event);
    }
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
    let look = Look {
        tiles: tiles.0.map(|tile| tile.look()),
    };
    // Sent to the graphics card only when something moves.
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
    fn a_finished_board_is_all_gold_before_it_fades_back() {
        let mut tiles = Tiles([Tile::default(); SIZE * SIZE]);
        let from = Pos::new(7, 0);
        for p in positions() {
            tiles.at(p).shown = Metal::Gold;
        }
        // The last row to change is still lead.
        let row: Vec<Pos> = positions().filter(|p| p.row == 7).collect();
        for &p in &row {
            tiles.at(p).shown = Metal::Lead;
        }
        tiles.answer(&Event::Flipped {
            from,
            tiles: row,
            makes_gold: true,
        });
        tiles.answer(&Event::BoardGilded {
            from,
            multiplier: 2,
            reward: 0,
        });
        let (mut was_all_gold, mut brightest) = (false, 0.0_f32);
        for _ in 0..(3.0 / DT) as u32 {
            for tile in &mut tiles.0 {
                tile.advance(Metal::Base, DT);
                brightest = brightest.max(tile.flare);
            }
            let is_gold = |tile: &Tile| tile.shown == Metal::Gold && tile.fading.is_none();
            was_all_gold |= tiles.0.iter().filter(|tile| is_gold(tile)).count() >= 60;
        }
        assert!(was_all_gold && brightest > 0.9);
        let is_at_rest = |tile: &Tile| tile.look() == Vec4::ZERO;
        assert!(tiles.0.iter().all(is_at_rest));
    }
}
