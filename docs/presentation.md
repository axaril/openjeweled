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

`Orientation::best_for` chooses the arrangement that fits the larger board in the window. Landscape wins ties. The camera fits a 1920 × 1224 minimum view in landscape, including margins for the bars and replay button. Portrait frames the same board with status above and controls below. `Headroom` adds room above for Poker, Blitz and Alchemy Blitz, which have more to show. Changing orientation moves the camera and changes which UI entities are visible. The board coordinates stay fixed.

## Changing the interface

| Change | Files to inspect |
| --- | --- |
| Panel position, button spacing or touch targets | [`Places` and `Grid`](../src/ui/places.rs), [`Painter`](../src/ui/kit/paint.rs) |
| Colors and text sizes | [Style](../src/ui/kit/style.rs) |
| Title options and saved progress | [Title](../src/ui/title.rs), [opening sequence](../src/ui/intro.rs) |
| Lettering of the name on the title | [Outlines](../src/ui/name.rs), [name shader](../src/ui/name.wesl) |
| Graphics settings | [Dialog](../src/ui/settings.rs), [settings](../src/settings.rs) |
| Pause and replay controls | [Menu](../src/ui/menu.rs), [replay](../src/ui/replay.rs), [dialog animation](../src/ui/dialog.rs) |
| Result, statistics and leaderboard | [Result](../src/ui/result.rs) |
| Panel borders and the glow around the pointer | [Panel logic](../src/ui/kit/panel.rs), [panel shader](../src/ui/kit/panel.wesl) |
| Score and values that follow the game | [Status](../src/ui/status.rs) |
| What only one variant shows, such as the level, the multiplier or the hand | [Panels of each variant](../src/ui/modes/mod.rs), [the multiplier panel](../src/ui/modes/tracker.rs) of both blitz modes |
| Gem and cascade counts | [Counts](../src/ui/counts.rs) |
| Progress and ignition bars, clock and speed bonus | [Meter logic](../src/ui/meter.rs), [meter shader](../src/ui/meter.wesl) |

The UI spawns separate arrangements for both orientations. `Shown` combines an orientation with a `When` condition. A dialog can remain visible while sliding away. Button input checks usability against the current game state. If a control looks right but misses clicks, compare its transform and hit area with `Places` and verify `Shown::usable`.

### Building blocks

[`ui/kit`](../src/ui/kit/mod.rs) has what the screens share. It does not know what is on them, apart from drawing the panel of the board and ignoring clicks until the opening is over.

| Block | Use |
| --- | --- |
| `Row` | What a button says and does: `Row::new("RESUME", Action::Resume).note("Esc")` |
| `Painter` | Spawns text, rules, headings, rows and strips that share a `Shown`, a scale and a depth |
| `spawn_dialog` | A whole dialog with a heading and rows |
| `Notes` | For a system that keeps the notes at the ends of buttons up to date, by action |
| `Accordion` | Sections of a dialog that unfold around its middle. Everything on it is a `Member`. |

To add a dialog, add a condition to [`When`](../src/ui/shown.rs) and to `GENERAL` in [`dialog.rs`](../src/ui/dialog.rs). Then give it a file with its rows, an `impl Places` for its size, and a `spawn_dialog` for each of `Places::all()`. [`menu.rs`](../src/ui/menu.rs) is the shortest example, and [`result.rs`](../src/ui/result.rs) shows an accordion.

Poker has neither of the bars along the board. The lower bar shows Classic level progress or how much is left of the time on the clock. That bar is full at the start and whenever Alchemy Blitz earns time, drains from there, and turns red at 10 seconds or less. The upper bar shows ignition charge, then remaining Blazing Speed. The Rust side smooths the displayed values. When editing the shader, keep its `Look` fields aligned with the Rust uniform and allow enough mesh margin for the glow.

## From board state to pixels

1. [Board drawing](../src/graphics/board/mod.rs) tracks entities by gem ID so the same entity can follow a gem between cells. [`Pose::of`](../src/graphics/board/pose.rs) translates height, swap progress and clear endings into position, size, opacity and depth.
2. [Gem rendering](../src/graphics/gem/mod.rs) builds meshes from cuts and facets. [`gem.wesl`](../src/graphics/gem/gem.wesl) handles turning, refraction and lighting. Flame and Lightning add auras, and a Supernova has both. A Hypercube replaces the normal gem view.
3. [Effects](../src/graphics/effects/mod.rs) read `SimEvent` messages. `stage.rs` creates shards, score popups and announcements. `motion.rs` animates and removes them. [Alchemy tiles](../src/graphics/board/tiles.rs) handle `Flipped` separately.

For layering, consult `layout::z`. Tiles sit behind gems, markers above them, then effects, status, popups and dialogs.

[Shared materials](../src/graphics/material/mod.rs) provide shader paths, shared WESL libraries and premultiplied blending. A new embedded material needs its shader registered with `embedded_asset!` and its material plugin installed. The [opening](../src/ui/intro.rs) briefly draws otherwise hidden materials while the window is kept black, so the browser can compile their pipelines before gameplay. They stay hidden afterwards, for when edge smoothing changes. The [desktop demo](development.md) checks the render pipeline cache for failures.

## Graphics settings

**Settings** in the main menu opens a [dialog](../src/ui/settings.rs) where each click goes on to the next choice. [`settings.rs`](../src/settings.rs) holds the choices and stores them at every change. They take effect at once. The last row [erases all stored data](sessions.md#storage-locations).

| Setting | Choices | How it works |
| --- | --- | --- |
| Frame limit | Off, 120, 60, 30 fps | Bevy waits between frames, and input does not add any. While another window is used, the limit is at most 60. |
| Edge smoothing | On, off | 4x multisampling. Every pipeline depends on it, so [`smoothing.rs`](../src/graphics/smoothing.rs) first has a second camera draw everything into a small image. The main camera changes once those pipelines are ready. |
| Render resolution | 100, 90, 80, 75% | [`resolution.rs`](../src/graphics/resolution.rs) draws a smaller picture, which is enlarged to fill the window. Small text gets softer. |
| Distortion | On, off | Whether explosions bend the picture, see [`warp.rs`](../src/graphics/effects/screen/warp.rs). |
| Vsync | On, off | Left out in the browser, which decides about that itself. |

Since there can be a second camera, systems that need the camera of the window ask for `MainCamera`. The demo starts with the default settings and does not store any.

## Backdrops

A line drawing is behind everything. The main menu has Dial, flat circles and squares. Every game gets Astrolabe, Quadrature, Armillary, Rose or Shaft at random, and each level of Classic another one than the level before. A saved game keeps its own, see [saves](sessions.md). The backdrop changes while a transition covers the picture. In a debug build, **B** shows the next one.

[`figures.rs`](../src/graphics/background/figures.rs) describes them with rings, polygons, curves and marks in space. Each ends with a `View`, which has its tilt, focus, blur, brightness, two colors and place on screen. [`linework.rs`](../src/graphics/background/linework.rs) turns a drawing into one mesh when it is chosen. The [shader](../src/graphics/background/linework.wesl) turns the parts, adds perspective, and widens and softens each line by how far it is out of focus. There is no blur pass, and the pixels between the lines cost nothing. Large blurs are what costs the most, since wide lines overlap.

To add one, add a variant to [`Backdrop`](../src/graphics/background/mod.rs) and its `LEVELS`, and a function in `figures.rs`. The demo part `backdrops` saves all of them in landscape and in portrait.

## Sound

[`sound/mod.rs`](../src/sound/mod.rs) builds clips at startup from [recipes](../src/sound/recipes.rs) and [synthesis code](../src/sound/synth.rs). Playback combines simulation events, actions and changes such as selecting a gem. A voice limit and a minimum gap between repeats control overlapping sounds.

For a missing cue, check the event mapping, the `LOUDNESS` table and the recipe. **M** toggles mute. The browser page also tries to resume audio contexts on the first user interaction. During replays, game sounds slow with playback while button clicks retain their usual speed.

## Music

The [music player](../src/sound/music/mod.rs) streams the [main menu](../src/sound/music/menu.rs), [Classic](../src/sound/music/classic.rs) and [Speed](../src/sound/music/speed.rs) arrangements through one stereo source. The scores are Rust data, and the [instruments](../src/sound/music/instruments.rs) use synthesized waveforms and percussion. The original tracker file is only a reference for the arrangements.

The menu theme starts on the title screen once the opening ends or is skipped, fades as the screen closes and starts from the beginning on return. The in-game pause menu suspends the current game music.

Classic starts as the board appears. Its opening lasts about 26 seconds. The complete first pass lasts 9 minutes 36 seconds, moving through 112, 104 and 122 BPM before returning to 112. Level changes keep the current musical position. Starting a new game restarts the intro. Poker plays the Classic music. Blitz and Alchemy Blitz both start Speed at GO.

| Cue | Tracker orders | Timing |
| --- | --- | --- |
| Main menu | 4, then 5–10 on repeat | 120 BPM with four ticks per row. The opening lasts 10.66 seconds and the loop lasts 85.26 seconds. |
| Classic | 45, then 46–82 on repeat | Patterns range from 1 to 256 rows. All 20 channels play at their written volumes. |
| Classic break | No moves left | Switches to the ending on the next row divisible by four. |
| Speed | 12–13, then 14–20 on repeat | 125 BPM, 120 ms per row. Short saves skip the intro if it would overlap the urgency cue. |
| Panic | Channels 17–20 of orders 14–20 | Fades in from 17 to 5 seconds remaining. Extra time from a gold board brings it back down. |
| Speed break | Next eligible row after time runs out | Rows 1, 5, then every fourth row from 8 to 124. Blazing Speed can keep play going at zero. |
| Shared ending | 22, then 23–25 on repeat | Slows to 112 BPM at row 4. The results loop starts after row 85 and doubles the row length. |

The music keeps its beat during cascades and replays. The pause and debug dialogs suspend playback. **M** mutes the music along with the effects.

Run `cargo test --locked save_menu_music -- --ignored` to render the full menu theme and the return to the loop in `target/sounds/Menu.wav`. In the same folder, `cargo test --locked save_classic_music -- --ignored` renders `Classic.wav` including a simulated no-moves ending, and `cargo test --locked save_speed_music -- --ignored` renders `Blitz.wav` and `AlchemyBlitz.wav`.
