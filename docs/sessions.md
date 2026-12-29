# Saves and replays

[Project guide](README.md)

Both rely on the [simulation](../src/sim/mod.rs) being deterministic, random numbers included. A save holds a settled board. A replay holds an exact past state and the inputs that followed.

## Saving

There is one saved game per variant. The game looks for changes every second, on exit and on returning to the main menu, as a web page is not told when it is closed.

- [`Sim::save`](../src/sim/saving.rs) runs a **copy** of the game until it settles and saves that. The save can include points not yet on screen, and later play can diverge from it.
- The copy follows the usual rules, so leaving avoids nothing. A timed game can lose a moment on the clock, and a full hand of poker has its coin flipped.
- Invalid saves are ignored. Without persistent storage, saves last until the game closes.
- A finished game clears its save.

When a stored field changes its meaning, raise `VERSION` in [`game/save.rs`](../src/game/save.rs). Older saves are then ignored, unless `parse` can still read them.

## Storage locations

| Platform | File or key |
| --- | --- |
| Windows | `%APPDATA%\begilded\<name>.ron` |
| macOS | `~/Library/Application Support/begilded/<name>.ron` |
| Other native targets | `$XDG_DATA_HOME/begilded/<name>.ron`, by default in `~/.local/share` |
| Browser | `localStorage` key `begilded.<name>` |

`<name>` is `classic`, `stratamax`, `poker`, `blitz`, `alchemy`, `settings` or `scores`. **Erase all data** in the settings removes them all.

## Statistics and leaderboard

[`Stats`](../src/sim/stats.rs) are part of `Sim`, so they are saved with the game, and replays do not count twice. The best move leaves out speed bonuses and the final hurrah.

The [leaderboard](../src/game/scores.rs) takes a game when it ends, and the save is cleared at the same moment so that it cannot be entered twice. Games given up for a new one are not entered. Games with debug setups are.

## Replays

[`Session`](../src/game/replay.rs) keeps recent snapshots and a log of inputs, each with the tick it follows. A replay runs a separate `Sim` from a snapshot while the live session waits. The board, the clock, the score and the level beside it show the copy through `visible_sim()`. `Game::level()` remains that of the live game, as the scenery and the level-up sound follow it.

**In Classic and Stratamax**, a move that earns [a high enough compliment](scoring.md#compliments) can be replayed once it and the moves overlapping it have finished. The offer expires after a few more swaps.

**In timed games**, the result offers the best move, if it was good enough for a replay in Classic. If it was not, there is no replay, even if a lesser move would have qualified. The replay is built when the move finishes, as the history does not reach back that far at the end. It is not saved, so a resumed game has none until a new move beats the saved best.
