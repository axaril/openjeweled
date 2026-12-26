# Layout, graphics and sound

[Project guide](README.md) · [Architecture](architecture.md) · [Development](development.md)

The board and interface share one 2D camera. Most layout work starts in [`window/layout.rs`](../src/window/layout.rs) for the camera and board, or [`ui/places.rs`](../src/ui/places.rs) for the panels and controls.

## Coordinates and orientation

| Space | Convention | Conversion |
| --- | --- | --- |
| Simulation | `(row, col)` with row 0 at the top. Falling height can be fractional. | `pos_center` for a cell, `cell_center` for fractional positions |
| Design | 1920 × 1080 reference, origin at upper left, positive y downward | `at(point, z)` places an entity in Bevy world space |
| Window | Mouse or first touch in viewport coordinates | [`read_pointer`](../src/window/input.rs) uses the camera, then `to_design` |

Each cell spans 128 design units. The board is 1,024 units square, with its top left at `(688, 46)`. For example, the center of row 0, column 0 is `(752, 110)`. [`cell_at`](../src/game/mod.rs) subtracts the board origin, divides by the cell size, floors and checks bounds.

`Orientation::best_for` chooses the arrangement that fits the larger board in the window. Landscape wins ties. The camera fits a 1920 × 1224 minimum view in landscape, including margins for the bars and replay button. Portrait frames the same board with status above and controls below. Changing orientation moves the camera and changes which UI entities are visible. The board coordinates stay fixed.

## Changing the interface

| Change | Files to inspect |
| --- | --- |
| Panel position, button spacing or touch targets | [`Places` and `Grid`](../src/ui/places.rs), [widgets](../src/ui/widgets.rs) |
| Title options and saved progress | [Title](../src/ui/title.rs), [opening sequence](../src/ui/intro.rs) |
| Pause, result and replay controls | [UI setup](../src/ui/mod.rs), [dialog animation](../src/ui/dialog.rs) |
| Score, clock, bonus or multiplier labels | [Status](../src/ui/status.rs) |
| Progress and ignition bars | [Meter logic](../src/ui/meter.rs), [meter shader](../src/ui/meter.wesl) |

The UI spawns separate arrangements for both orientations. `Shown` combines an orientation with a `When` condition. A dialog can remain visible while sliding away. Button input checks usability against the current game state. If a control looks right but misses clicks, compare its transform and hit area with `Places` and verify `Shown::usable`.

The lower bar shows Classic level progress or the remaining fraction of the last minute. It stays full above 60 seconds and turns red at 10 seconds or less. The upper bar shows ignition charge, then remaining Blazing Speed. The Rust side smooths the displayed values. When editing the shader, keep its `Look` fields aligned with the Rust uniform and allow enough mesh margin for the glow.

## From board state to pixels

1. [Board drawing](../src/graphics/board/mod.rs) tracks entities by gem ID so the same entity can follow a gem between cells. [`Pose::of`](../src/graphics/board/pose.rs) translates height, swap progress and clear endings into position, size, opacity and depth.
2. [Gem rendering](../src/graphics/gem/mod.rs) builds meshes from cuts and facets. [`gem.wesl`](../src/graphics/gem/gem.wesl) handles turning, refraction and lighting. Flame and Lightning add auras. A Hypercube replaces the normal gem view.
3. [Effects](../src/graphics/effects/mod.rs) read `SimEvent` messages. `stage.rs` creates shards, score popups and announcements. `motion.rs` animates and removes them. [Alchemy tiles](../src/graphics/board/tiles.rs) handle `Flipped` separately.

For layering, consult `layout::z`. Tiles sit behind gems, markers above them, then effects, status, popups, dialogs and the opening curtain.

[Shared materials](../src/graphics/material/mod.rs) provide shader paths, shared WESL libraries and premultiplied blending. A new embedded material needs its shader registered with `embedded_asset!` and its material plugin installed. The [opening](../src/ui/intro.rs) briefly draws otherwise hidden materials behind the curtain so the browser can compile their pipelines before gameplay. The [desktop demo](development.md) checks the render pipeline cache for failures.

## Sound

[`sound/mod.rs`](../src/sound/mod.rs) builds clips at startup from [recipes](../src/sound/recipes.rs) and [synthesis code](../src/sound/synth.rs). Playback combines simulation events, actions, opening cues and changes such as selecting a gem. A voice limit and a minimum gap between repeats control overlapping sounds.

For a missing cue, check the event mapping, the `LOUDNESS` table and the recipe. **M** toggles mute. The browser page also tries to resume audio contexts on the first user interaction. During replays, game sounds slow with playback while button clicks retain their usual speed.
