# Architecture

[Project guide](README.md)

| Module | Responsibility |
| --- | --- |
| [`sim`](../src/sim/mod.rs) | The rules: board, random draws, score, variant state. Runs without the rest of the game, so tests only need a seed, a variant and calls to `Sim::step`. |
| [`game`](../src/game/mod.rs) | The live session, player actions, hints, pause, replays, saves and the leaderboard |
| [`window`](../src/window/mod.rs) | Camera, design coordinates, orientation and pointer |
| [`ui`](../src/ui/mod.rs) | Title, status, buttons, meters and dialogs |
| [`graphics`](../src/graphics/mod.rs) | Gems, tiles, backdrops and effects |
| [`sound`](../src/sound/mod.rs) | Synthesized clips and music |
| [`settings`](../src/settings.rs), [`store`](../src/store.rs) | Graphics settings, and texts kept between sessions |
| [`threads`](../src/threads.rs) | Runs systems one after the other, which costs less than waking other cores |
| [`demo`](../src/demo/mod.rs) | Scripted checks and screenshots in native debug builds |

Three enums are easy to confuse:

- [`Variant`](../src/sim/modes/variant.rs) selects the rules for the whole game.
- [`Mode`](../src/game/mod.rs) is the current screen or activity, such as `Paused` or `Replaying`.
- [`Stage`](../src/sim/modes/mod.rs) is what the game itself is up to. Swaps are only accepted while `Playing`. Input, music, debug setups and saving go by the stage, so that they need not know the variant.

## A frame

`Update` chains four sets: **Read** (pointer), **Buttons**, **Act** and **Draw**. A button claims a press by clearing `just_pressed`, so that the board does not see it, and acts when it is released, if the pointer is still over it. Buttons and keys send `Action` messages. [Transitions](../src/game/transition.rs) hold back actions that change the scene until the old one is covered. The others become `Perform` at once.

The simulation runs in `FixedUpdate` at 120 ticks per second, so a frame can have none or several. Playing advances the live session, replaying advances a copy, and all other modes leave it still.

[`Sim::step`](../src/sim/mod.rs) returns ordered events, which become `SimEvent` messages, whether from live play or a replay. For presentation, read `Game::visible_sim()` for the board on screen, and use events for one-time effects such as a burst or a sound.

## Common changes

- **A game mode.** See [Add a mode](modes.md#add-a-mode).
- **A gameplay effect.** Decide the result and timing in `sim` and describe it in [`Event`](../src/sim/event.rs). Then handle it in [graphics](../src/graphics/effects/mod.rs) and [sound](../src/sound/mod.rs). If it destroys gems, check that Alchemy flips the tiles behind them.
- **A menu command.** Define an [`Action`](../src/game/controls.rs), specify whether it changes scenes, and add a button for it. Exercise it in the [demo script](../src/demo/script.rs).
