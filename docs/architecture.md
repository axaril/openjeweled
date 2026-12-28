# Architecture

[Project guide](README.md) · [Game rules](rules.md) · [Saves and replays](sessions.md)

Begilded builds one executable. [`main.rs`](../src/main.rs) sets up Bevy, a 1280 × 720 initial window, the ordered frame systems and the application plugins. The board can run independently in a Rust test with a seed, a variant and calls to `Sim::step`.

## Ownership

| Module | Responsibility | Start reading here |
| --- | --- | --- |
| `sim` | Board, random draws, pending effects, score, variant state and tick counter | [`Sim`](../src/sim/mod.rs), which holds a [`Board`](../src/sim/board/mod.rs) and the rules of the variant, and [`Event`](../src/sim/event.rs) |
| `game` | Bevy resource for the live session, player actions, hints, pause, playback, saves and the leaderboard | [`Game`](../src/game/mod.rs) and [`Session`](../src/game/replay.rs) |
| `window` | Camera, design coordinates, orientation, pointer and native icon | [Plugin](../src/window/mod.rs) |
| `ui` | Title, status, buttons, meters, dialogs and visibility | [Overview](../src/ui/mod.rs), [`When` and `Shown`](../src/ui/shown.rs) |
| `graphics` | Board views, gem meshes, materials, background and effects | [Plugin](../src/graphics/mod.rs) |
| `sound` | Synthesized clips and playback in response to events and actions | [Plugin](../src/sound/mod.rs) |
| `settings` | The graphics settings of the player | [`Settings`](../src/settings.rs) |
| `store` | Texts kept from one session to the next, in files or in the browser | [`Store`](../src/store.rs) |
| `threads` | How few threads share the work of a frame | [Plugin](../src/threads.rs) |
| `demo` | Scripted interaction, checks and screenshots in native debug builds | [Driver](../src/demo/mod.rs) |

Three enums answer different questions. [`Variant`](../src/sim/modes/variant.rs) selects the rules for the whole game. [`Mode`](../src/game/mod.rs) identifies the current screen or activity. [`Stage`](../src/sim/modes/mod.rs) says what the game itself is up to: `Starting`, `Playing`, an `Interlude` such as the end of a level or a hand of Poker, or `Ending`. Swaps are only accepted while `Playing`. Input, music, debug setups and saving all go by the stage, so that they need not know the variant. A Classic game can move through `Playing`, `Paused` and `Replaying` while keeping the same live session.

## From input to feedback

Bevy's `Update` schedule chains four sets in this order.

1. **Read** combines mouse and touch into a [`Pointer`](../src/window/input.rs) in design coordinates.
2. **Buttons** lets [buttons](../src/ui/kit/button.rs) claim a press by clearing `just_pressed`. Buttons and [keyboard shortcuts](../src/game/controls.rs) send `Action` messages.
3. **Act** checks for a completed level, routes actions through `direct`, handles `Perform` messages, then processes board gestures and direction keys. A board swap goes through `Session::swap` so accepted attempts enter the replay log.
4. **Draw** updates the board, interface, effects and sound from game state and messages. Systems within a set only have the ordering their own registrations specify.

[Transitions](../src/game/transition.rs) defer `Play`, `NewGame`, `MainMenu` and `NextLevel` until the old scene is covered. Other actions normally become `Perform` immediately. While closing, the transition ignores further choices. When its coverage exceeds 0.3, board gestures and the fixed game step wait.

## Threads

[`threads.rs`](../src/threads.rs) has systems run one after the other. A frame has so little work that waking other cores for it costs more than it saves. Drawing, sound and shader compilation still have their own threads.

## One simulation tick

`FixedUpdate` runs separately at **120 ticks per simulation second**. A rendered frame can have zero or several fixed steps. Playing advances the live session. Replaying advances a copy. Title, pause, debugging and results leave the simulation still.

[`Sim::step`](../src/sim/mod.rs) increments the tick and performs the following operations in order.

| Phase | What changes |
| --- | --- |
| Advance clears and swaps | Completed clears leave holes. Completed swaps exchange gems and may start a return trip. |
| Gravity and refill | Reassign destinations and spawn gems, or count down a hold. Gems already falling can still advance toward their destinations. |
| Move falling gems | Update heights and velocities, then report landings. |
| Find matches | Burn fuses, group lines, postpone eligible matches, clear groups, trigger specials and report what swaps did to the mode, which credits speed or deals cards. |
| Finish and rate moves | Retire moves whose causes have disappeared, then rate the remaining active moves together. |
| Apply the variant | Handle Classic progress or timed play. Alchemy processes this tick's events before the clock advances. |

The returned `Vec<Event>` is ordered. [`Game::step_live`](../src/game/mod.rs) uses it to manage gestures, replay offers and game over. The fixed system wraps events from live play or playback in `SimEvent` messages for presentation. Read `Game::visible_sim()` for the board currently on screen. Use events for one-time effects such as a burst or a landing sound.

## Example change paths

- **Add a game variant.** Follow [the steps in the guide to the modes](modes.md#add-a-mode).
- **Add a gameplay effect.** Decide the result and timing in `sim`. Describe it in [`Event`](../src/sim/event.rs), then handle the relevant messages in [graphics](../src/graphics/effects/mod.rs) and [sound](../src/sound/mod.rs). Check Alchemy if the effect destroys gems.
- **Add a menu command.** Define an [`Action`](../src/game/controls.rs), specify whether it changes scenes, and wire a visible button to it. Exercise the same action through the [demo script](../src/demo/script.rs).
