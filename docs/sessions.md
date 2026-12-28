# Saves and replays

[Project guide](README.md) · [Architecture](architecture.md) · [Scoring](scoring.md)

Every variant can resume across sessions. Classic can also temporarily replay a move, and timed games the best one once they are over. Both features use the deterministic [simulation](../src/sim/mod.rs), including its [seeded random generator](../src/sim/rng.rs), but they preserve different moments.

| | Save | Instant replay |
| --- | --- | --- |
| Starting point | Future settled board if no more moves are made | Past snapshot just before the recorded moves |
| Contents | Colors, special kinds, random state and score. Classic adds level and progress. Poker adds the cards, the skulls and the rest of its state. Timed games add the clock and speed state, and Alchemy its tiles and completed boards. All have the [statistics](#statistics-and-leaderboard). | Full simulation clone and tick-stamped inputs |
| Lifetime | One saved game per variant, using persistent storage when available | Memory only, with a limited offer window |

## Saving and resuming

1. [`SavedGame::keep`](../src/game/save.rs) checks for changes every real second, on application exit and when returning to the main menu. Each variant has its own slot. The invisible game behind the title is never saved. A finished game clears its slot.
2. [`Sim::save`](../src/sim/saving.rs) clones the game and runs the copy until the board is settled, no moves are active and no gravity hold remains. It gives up if the copy is still busy after 100,000 ticks. A completed level advances on the copy before saving. A full hand of poker is settled on the copy, coin included, so leaving does not avoid a flip. A timed game's clock and Blazing Speed follow their usual rules on the copy, so leaving in the middle of a cascade can cost a moment of time.
3. Unchanged snapshots skip the write. The stored RON document wraps `SavedSim` with format version **3** and the `scenery`, a number from which the [backdrop](presentation.md#backdrops) of each level follows. Saves without one count as 0. Version 2, which only held Classic, can still be read. Native writes go through a `.new` file before renaming it to `.ron`.
4. Loading checks the format version, variant, colors, and the ranges of the variant's own fields. Invalid data is ignored. If persistent storage is unavailable, the game can still remember the slot in memory.
5. Selecting a variant with a saved game on the title opens a [dialog](../src/ui/title.rs) to continue it, with its level, hand or remaining time, start a new game in its place or go back. Without one, a new game starts at once. Continuing restores the gems in their places, without an opening drop, along with the random state. A timed game waits half a second and shows “Go!” before its clock and input start. If its time was already up, only the ending plays. Gestures, running animations and prior replay history start fresh. **New Game** in the pause menu also starts the current variant from scratch.

A save taken during a cascade may include points that have yet to appear on screen. Running the clone forward leaves the live game free to accept another swap, so later play can diverge from that snapshot.

### Storage locations

| Platform | File or key |
| --- | --- |
| Windows | `%APPDATA%\begilded\<name>.ron` |
| macOS | `$HOME/Library/Application Support/begilded/<name>.ron` |
| Other native targets | `$XDG_DATA_HOME/begilded/<name>.ron` or `$HOME/.local/share/begilded/<name>.ron` |
| Browser | `localStorage` key `begilded.<name>` |

`<name>` is `classic`, `poker`, `blitz` or `alchemy` for a game, `settings` for the [graphics settings](presentation.md#graphics-settings) and `scores` for the leaderboard. [`store.rs`](../src/store.rs) reads and writes them.

**Erase all data** in the settings removes every one of these and returns the settings to their defaults. It takes a second press, at least half a second after the first, and any other choice calls it off. See [`erase.rs`](../src/game/erase.rs).

[`SavedRules`](../src/sim/saving.rs) is the stored format of what only one variant has. Each variant fills in its own entry and checks it in [its own file](../src/sim/modes/mod.rs), with `saved` and `is_sound`. When changing the meaning of a saved field, review `VERSION` in [`game/save.rs`](../src/game/save.rs). Raising it makes older saves unreadable with the current parser. The round-trip and rejection tests live alongside the parser.

## Statistics and leaderboard

[`Stats`](../src/sim/stats.rs) is a part of `Sim`, so it is saved with the game and a replay does not count twice. Saves from before it existed start counting at 0.

| Statistic | What counts |
| --- | --- |
| Gems detonated, by kind | Every special gem that goes off, also in the final hurrah. Matches that explode during Blazing Speed are not Flame gems. If two Hypercubes are swapped, every Hypercube on the board counts. |
| Best move | The most points of one swap and its cascades, without [speed bonuses](scoring.md). The final hurrah is not a move. |
| Hands played, best hand, skulls busted, coins flipped | Only in Poker, in place of the best move. The best hand counts even if it was under a skull. |
| Best level, best multiplier | Those at the end, as they never fall. Only in Classic and in Alchemy Blitz. |

The [leaderboard](../src/game/scores.rs) has the ten best scores of each variant. A game is entered when it ends, and its save is cleared at the same moment so that it cannot be entered again. A game that is given up for a new one is not entered. In debug builds, games with prepared boards are entered like any other. The [result](../src/ui/result.rs) shows both as sections that unfold one at a time.

## Instant replay

[`Session`](../src/game/replay.rs) takes an initial snapshot and another every 120 ticks. It keeps roughly two simulation minutes of history. A log records accepted swaps and debug preparations against the tick they **follow**. Preparations can change the board even when they return no swap.

When [a compliment qualifies](scoring.md), [`Game::record`](../src/game/mod.rs) remembers the active move IDs and the oldest of them. After all those IDs finish, the game builds an offer. It takes a snapshot at or before the desired start, advances to the lead-in, and includes about half a second on either side of the action where history permits.

Playback runs a separate `Sim`. At tick `t` it applies logged inputs for `t` before stepping to `t + 1`. The live session waits. The board, the clock and its bar use `visible_sim()`, while `Game::score()` continues to report the live total. Virtual time runs at 75% speed and audio follows that pace.

Press **R** to watch again while the offer remains. A press anywhere or Esc skips playback. Three further accepted swaps expire the offer. Advancing a level resets the session history, but an already constructed replay owns its own data.

For a determinism check, see `replays_reproduce_the_game_exactly` in [the replay tests](../src/game/replay.rs). It compares complete simulation states at the same tick across all variants, even though only Classic offers replays during play.

### Replay of the best move

The result of a timed game has a **Watch Best Move** button, also on **R**, if the move behind the *Best move* statistic was good enough for a replay in Classic. Moves that overlap are rated together. If the best move falls short, there is no button, even if a lesser move would have qualified.

[`Game::keep_best`](../src/game/mod.rs) builds the replay when a move finishes with more points than any before, as the session history may not reach back that far at the end. It stays in memory only: after resuming a saved game, there is no replay unless a new move beats the saved best. `Mode::Replaying` remembers that the game is over, so playback leads back to the result and the finished game is not saved again.
