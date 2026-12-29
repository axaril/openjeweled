# Layout, graphics and sound

[Project guide](README.md)

## Coordinates and orientation

The board and interface share one 2D camera. Positions are in design coordinates: 1920 × 1080 with the origin at the upper left and y downward. [`layout.rs`](../src/window/layout.rs) converts between these, cells and Bevy's world space, and `layout::z` has the order of the layers.

The orientation is whichever fits the larger board in the window. Changing it moves the camera and shows other UI entities, while the board stays where it is.

## Interface

[`Places`](../src/ui/places.rs) has the positions of panels and controls. The UI spawns separate arrangements for both orientations. [`Shown`](../src/ui/shown.rs) says in which one, and `When`, an entity is visible. If a control looks right but misses clicks, compare its transform and hit area with `Places` and check `Shown::usable`.

[`ui/kit`](../src/ui/kit/mod.rs) has the building blocks that screens share, such as `Painter`, `Row`, `spawn_dialog` and `Accordion`. What only one variant shows is in [`ui/modes`](../src/ui/modes/mod.rs).

To add a dialog, add a condition to `When` and to `GENERAL` in [`dialog.rs`](../src/ui/dialog.rs). Then give it a file with its rows, an `impl Places` for its size, and a `spawn_dialog` for each of `Places::all()`. [`menu.rs`](../src/ui/menu.rs) is the shortest example.

## Graphics

[Board drawing](../src/graphics/board/mod.rs) tracks entities by gem ID, so an entity follows its gem between cells. [Effects](../src/graphics/effects/mod.rs) come from `SimEvent` messages instead.

- A new embedded material needs its shader registered with `embedded_asset!` and its material plugin installed.
- When editing a shader, keep its uniform struct aligned with the Rust one, and leave enough margin in the mesh for any glow.
- The [opening](../src/ui/intro.rs) draws otherwise hidden materials while the window is black, so that browsers compile their pipelines before play.
- [Edge smoothing](../src/graphics/smoothing.rs) needs every pipeline compiled again, so a second camera draws out of sight until they are ready. Systems that need the camera of the window must therefore ask for `MainCamera`.

[Settings](../src/settings.rs) take effect and are stored at every change.

### Backdrops

The main menu has its own line drawing. Games get one of the others at random, another for each level of Classic and Stratamax, and keep it when saved.

[`figures.rs`](../src/graphics/background/figures.rs) describes them, and each becomes one mesh. The shader softens each line by how far it is out of focus, instead of a blur pass. The cost is in overlapping wide lines, so large blurs are the most expensive.

To add one, add a variant to [`Backdrop`](../src/graphics/background/mod.rs) and its `LEVELS`, and a function in `figures.rs`. The demo part `backdrops` saves pictures of them all.

## Sound

Clips are [synthesized](../src/sound/synth.rs) at startup from [recipes](../src/sound/recipes.rs). For a missing cue, check the event mapping and the `LOUDNESS` table in [`sound/mod.rs`](../src/sound/mod.rs), then the recipe. During replays, game sounds slow down with the picture, but button clicks and music do not.

## Music

The [music](../src/sound/music/mod.rs) is Rust data arranged from tracker scores by Peter Hajba and Alexander Brandon, and played on synthesized instruments. Comments refer to patterns by their order number in the original.

| Theme | Plays | Changes |
| --- | --- | --- |
| Menu | On the title, once the opening is over | Starts from the beginning on each return |
| Classic | In Classic | Keeps its place across levels, and goes to the ending when no more moves can be made |
| Stratamax | In Stratamax, from the turn-based quests of the original | As Classic, but its ending is short and followed by silence |
| Poker | In Poker | Likewise |
| Speed | In both blitz modes, from GO | Adds an urgent layer as time runs out, which recedes if time is earned, and goes to the ending when play stops |

Changes wait for a fitting row, so that the beat holds. Within a held note, `Fade` entries change the level, such as for the pulsing chords of Poker. The pause and debug dialogs suspend the music.
