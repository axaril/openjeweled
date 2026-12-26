# Saves and replays

[Project guide](README.md) · [Architecture](architecture.md) · [Scoring](scoring.md)

Classic can resume across sessions and temporarily replay a move. Both features use the deterministic [simulation](../src/sim/mod.rs), including its [seeded random generator](../src/sim/rng.rs), but they preserve different moments.

| | Classic save | Instant replay |
| --- | --- | --- |
| Starting point | Future settled board if no more moves are made | Past snapshot just before the recorded moves |
| Contents | Colors, special kinds, random state, score, level and progress | Full simulation clone and tick-stamped inputs |
| Lifetime | One saved Classic game, using persistent storage when available | Memory only, with a limited offer window |

## Saving and resuming

1. [`SavedGame::keep`](../src/game/save.rs) checks for changes every real second, on application exit and when returning to the main menu. Timed games and the invisible game behind the title leave the Classic slot alone. A finished Classic game clears it.
2. [`Sim::save`](../src/sim/saving.rs) clones Classic and runs the copy until the board is settled, no moves are active and no gravity hold remains. It gives up if the copy is still busy after 100,000 ticks. A completed level advances on the copy before saving.
3. Unchanged snapshots skip the write. The stored RON document wraps `SavedSim` with format version **2**. Native writes go through `classic.new` before renaming it to `classic.ron`.
4. Loading checks the format version, colors, positive level and progress below the level target. Invalid data is ignored. If persistent storage is unavailable, the game can still remember the slot in memory.
5. The title displays the saved level beside Classic. Selecting Classic restores the gems with a new opening drop and restores the random state. Gestures, running animations and prior replay history start fresh. **New Game** starts the current variant from scratch.

A save taken during a cascade may include points that have yet to appear on screen. Running the clone forward leaves the live game free to accept another swap, so later play can diverge from that snapshot.

### Storage locations

| Platform | File or key |
| --- | --- |
| Windows | `%APPDATA%\openjeweled\classic.ron` |
| macOS | `$HOME/Library/Application Support/openjeweled/classic.ron` |
| Other native targets | `$XDG_DATA_HOME/openjeweled/classic.ron` or `$HOME/.local/share/openjeweled/classic.ron` |
| Browser | `localStorage` key `openjeweled.classic` |

When changing the meaning of a saved field, review `VERSION` in [`game/save.rs`](../src/game/save.rs). Raising it makes older saves unreadable with the current parser. The round-trip and rejection tests live alongside the parser.

## Instant replay

[`Session`](../src/game/replay.rs) takes an initial snapshot and another every 120 ticks. It keeps roughly two simulation minutes of history. A log records accepted swaps and debug preparations against the tick they **follow**. Preparations can change the board even when they return no swap.

When [a compliment qualifies](scoring.md), [`Game::record`](../src/game/mod.rs) remembers the active move IDs and the oldest of them. After all those IDs finish, the game builds an offer. It takes a snapshot at or before the desired start, advances to the lead-in, and includes about half a second on either side of the action where history permits.

Playback runs a separate `Sim`. At tick `t` it applies logged inputs for `t` before stepping to `t + 1`. The live session waits. The board uses `visible_sim()`, while `Game::score()` continues to report the live total. Virtual time runs at 75% speed and audio follows that pace.

Press **R** to watch again while the offer remains. A press anywhere or Esc skips playback. Three further accepted swaps expire the offer. Advancing a level resets the session history, but an already constructed replay owns its own data.

For a determinism check, see `replays_reproduce_the_game_exactly` in [the replay tests](../src/game/replay.rs). It compares complete simulation states at the same tick across all three variants, even though only Classic exposes the replay button.
