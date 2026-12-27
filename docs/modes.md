# Game modes

[Project guide](README.md) · [Game rules](rules.md) · [Scoring](scoring.md)

Choose a variant on the [title screen](../src/ui/title.rs). [`Rules`](../src/sim/modes/variant.rs) holds either Classic state or a shared timed game with optional Alchemy tiles.

| | Classic | Blitz | Alchemy Blitz |
| --- | --- | --- | --- |
| Goal | Advance through levels | Score before time runs out | Score and turn every tile gold to earn more time |
| Starting time | Unlimited | 1:00 | 2:30 |
| Base point factor | Current level | ×5 | ×5 × board multiplier |
| No moves left | Ends play unless the level is complete | Recolor while time remains | Same as Blitz |
| Resume | Yes | Yes | Yes |
| Instant replay | Yes | No | No |
| [Replay of the best move](sessions.md#replay-of-the-best-move), with the result | No | Yes | Yes |

## Classic

[Classic](../src/sim/modes/classic.rs) starts at level 1. Each award adds its **base points** to progress and its level-adjusted points to the score. The target is `2,500 + 750 × (level − 1)`. The first three levels need 2,500, 3,250 and 4,000 base points respectively.

Reaching the target immediately closes input. Cascades still score at the old level. When the board is idle, `LevelDone` begins a 0.75-second display period. The game then requests `NextLevel` and [shuffles](../src/sim/board/shuffle.rs) behind the transition. The shuffle moves existing gems, preserving colors and specials, and tries to leave several moves in the lower half. The score carries forward and progress resets to zero.

Completion takes precedence over running out of moves. Otherwise an idle board without a move triggers `NoMoves`, followed by `GameOver` after about two seconds.

## Blitz and Alchemy Blitz

The [timed rules](../src/sim/modes/blitz.rs) hold back both the clock and board input until the board has been settled for half a second, after the opening drop or on resuming a saved game. `Started` then shows “Go!”, and both begin together. The menu works throughout. A settled board with no move while play continues gets new colors and emits `Shuffled`. This differs from Classic's level shuffle, which rearranges the gems.

### Three kinds of time

| Timer | When it advances |
| --- | --- |
| Game clock | Counts down during ordinary play, including falling. Pauses during waiting matches, destruction and gravity holds, except that it keeps running during Blazing Speed. |
| Streak clock | Runs on a ready board, including swaps. Falling, clearing and waiting pause it. Lightning, Supernova and Hypercube strikes refresh the active streak's grace period. |
| Blazing Speed | Burns for eight seconds of non-matching time. It pauses during matching and destruction, even if the game clock is still counting down. |

[Speed bonuses](../src/sim/modes/speed.rs) begin with three qualifying swaps in three seconds of streak time. Each must directly make a match. Cascades can add points without advancing the streak. The eleventh consecutive qualifying swap reaches the maximum bonus and unlocks ignition. Later swaps charge the meter. A second match from the same swap can repeat its charge without paying another bonus.

Charge speeds up swaps, the start of a clear, the pull into a new special and gravity. Waiting too long drains charge and eventually resets the streak. At full charge, **Blazing Speed** makes subsequent direct matches blast like Flame gems at their origins, unless a special is already firing there. The match that fills the meter gets no extra blast.

### When the display reaches zero

Blazing Speed can continue at zero, with swaps still available. Once time is zero and the blaze has ended, `TimeUp` closes input. The remaining moves and their cascades still score.

If specials remain, the [final hurrah](../src/sim/modes/hurrah.rs) waits for a settled board, no active moves and at least 1.25 seconds since time ran out. It schedules specials from top left in row order at quarter-second intervals. A Hypercube chooses a random adjacent partner, preferring a non-cube. New specials from cascades get another pass. After 1.5 seconds at rest with no specials left, `GameOver` shows the final score.

## Alchemy Blitz

[Alchemy](../src/sim/modes/alchemy.rs) tracks the metal of each board position independently of the gem above it. A flip advances **Base → Lead → Gold**. Gold stays gold until the entire board is complete.

- A match flips every tile in each row or column containing one of its lines. A T flips 15 tiles on this board. The intersection flips once for that match.
- Flame blasts flip the tiles behind their immediate victims and the center unless the center was already matched. Lightning, Supernovas and Hypercubes flip tiles as individual strikes break gems.
- Different events can advance the same tile again. A falling victim counts at its rounded visible height.

When every tile is gold, the game waits for matching and destruction to finish. `BoardGilded` resets all tiles to Base, raises the board multiplier by one from its initial ×1 and awards time before that tick's clock update.

| Board completed | 1 | 2 | 3 | 4 | 5 | 6 and later |
| --- | --- | --- | --- | --- | --- | --- |
| Time earned | 105 s | 60 s | 30 s | 25 s | 20 s | 15 s |

The clock caps at **5:00**. Completing a board after `TimeUp` can still increase the multiplier, but earns no time. The new multiplier applies to later awards. Points already earned on the finishing tick keep the old multiplier.
