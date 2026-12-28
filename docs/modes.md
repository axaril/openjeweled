# Game modes

[Project guide](README.md) · [Game rules](rules.md) · [Scoring](scoring.md)

Choose a variant on the [title screen](../src/ui/title.rs). [`ModeInfo`](../src/modes.rs) has its label, storage key and result lines. [`Rules`](../src/sim/modes/variant.rs) holds the state of the one being played. Each has its own file, which says where its rules differ by implementing [`ModeRules`](../src/sim/modes/mod.rs). The table leaves out [Poker](#poker), which scores by hands instead of matches.

| | Classic | Blitz | Alchemy Blitz |
| --- | --- | --- | --- |
| Goal | Advance through levels | Score before time runs out | Score and turn every tile gold to earn more time |
| Starting time | Unlimited | 1:00 | 2:30 |
| Base point factor | Current level | ×5 × combo multiplier | ×5 × board multiplier |
| No moves left | Ends play unless the level is complete | Recolor while time remains | Same as Blitz |
| Resume | Yes | Yes | Yes |
| Instant replay | Yes | No | No |
| [Replay of the best move](sessions.md#replay-of-the-best-move), with the result | No | Yes | Yes |

## Classic

[Classic](../src/sim/modes/classic.rs) starts at level 1. Each award adds its **base points** to progress and its level-adjusted points to the score. The target is `2,500 + 750 × (level − 1)`. The first three levels need 2,500, 3,250 and 4,000 base points respectively.

Reaching the target immediately closes input. Cascades still score at the old level. When the board is idle, `LevelDone` begins a 0.75-second display period. The game then requests `NextLevel` and [shuffles](../src/sim/board/shuffle.rs) behind the transition. The shuffle moves existing gems, preserving colors and specials, and tries to leave several moves in the lower half. The score carries forward and progress resets to zero.

Completion takes precedence over running out of moves. Otherwise an idle board without a move triggers `NoMoves`, followed by `GameOver` after about two seconds.

## Poker

In [Poker](../src/sim/modes/poker.rs) each swap that matches deals one card, and five cards make a hand. Only hands score. The game has no clock and ends when the skull coin comes up with a skull. A settled board without a move gets new colors.

| Swap | Card |
| --- | --- |
| One match | Its color |
| Two matches of different colors at once | Either color |
| A match that makes a Hypercube, or two Hypercubes | Wild |
| A Hypercube and a gem | The color of the gem |

Cascades deal nothing. The fifth card settles the hand at once as the best that its cards allow. The board takes no swaps while the hand is shown, for 1.6 seconds. If another swap was still under way, its card goes to the next hand.

| Hand | Points | Skull eliminator | Countdown cost |
| --- | --- | --- | --- |
| Pair | 2,500 | 10% | 0.50 |
| Spectrum, five colors | 5,000 | 15% | 0.45 |
| Two Pair | 7,500 | 20% | 0.30 |
| Three of a Kind | 10,000 | 35% | 0.25 |
| Full House | 15,000 | 50% | 0.20 |
| Four of a Kind | 30,000 | 75% | 0.10 |
| Flush | 50,000 | 100% | 0 |

A card adds 100 points for each Flame that its match made and 250 for each Lightning or Supernova.

**Skulls.** Each hand costs `cost × (1 + 0.1 × hands played before)`. When these add up to 1, a skull covers the lowest hand that is still free, up to Four of a Kind, and the countdown starts over. The length of 1 is a choice of this version, as the [notes on the original](../old_assets/poker.md) do not give it. While there is a skull, hands that score fill the eliminator. A full one removes the highest skull and starts over at 0.

**The coin.** A hand under a skull scores nothing, and a coin is flipped. A clover keeps the game going, and the skulls stay. The first flip of a game has a chance of 1 in 2, the second 1 in 3, and the third none. The first flip ever goes well, which is stored with the [leaderboard](sessions.md#statistics-and-leaderboard).

[`ui/modes/poker.rs`](../src/ui/modes/poker.rs) shows all of this beside the board, or above it in portrait.

## Blitz and Alchemy Blitz

[Blitz](../src/sim/modes/blitz.rs) and Alchemy each hold a [`Timed`](../src/sim/modes/timed.rs) part with the clock, the speed bonus and the ending. Neither builds on the other. The timed rules hold back both the clock and board input until the board has been settled for half a second, after the opening drop or on resuming a saved game. `Started` then shows “Go!”, and both begin together. The menu works throughout. A settled board with no move while play continues gets new colors and emits `Shuffled`. This differs from Classic's level shuffle, which rearranges the gems.

### The combo multiplier

Only Blitz has the [combo multiplier](../src/sim/modes/combo.rs). It starts at ×1 and rises with matches made without a mistake, up to ×10. [Its panel](../src/ui/modes/blitz.rs), below the score or above it in portrait, shows how many matches it takes to the next.

| Multiplier | ×1 | ×2 | ×3 | ×4 to ×10 |
| --- | --- | --- | --- | --- |
| Matches to fill it | 4 | 8 | 16 | 32 |

- Every match counts, cascades included. Setting off a Hypercube is neither a match nor a mistake.
- A mistake is a swap that goes back because it matches nothing. If it would have matched when it began, but something else changed the board meanwhile, it does not count as one. The first one resets the progress to 0 at the same multiplier. Each further one without a match in between lowers the multiplier by one, but never below ×1.
- A new multiplier applies from the next tick, to the speed bonus as well. After `TimeUp` it no longer changes, but still multiplies the last moves and the final hurrah.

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

When every tile is gold, the game waits for matching and destruction to finish. All tiles go back to Base, the board multiplier rises by one from its initial ×1, and time is awarded before that tick's clock update. `MultiplierRaised` reports the new multiplier, as in Blitz, and `BoardGilded` the time.

| Board completed | 1 | 2 | 3 | 4 | 5 | 6 and later |
| --- | --- | --- | --- | --- | --- | --- |
| Time earned | 105 s | 60 s | 30 s | 25 s | 20 s | 15 s |

[Its panel](../src/ui/modes/alchemy.rs) shows the multiplier and how many tiles are gold. Gold fills the bar over a gray layer for the tiles that are at least Lead.

The clock caps at **5:00**. Completing a board after `TimeUp` can still increase the multiplier, but earns no time. The new multiplier applies to later awards. Points already earned on the finishing tick keep the old multiplier.

## Add a mode

A mode is a `Variant`. Work through these in order. The compiler asks for most of the later ones once the variant exists.

1. **Rules.** Create `src/sim/modes/<mode>.rs` with a struct for the state that only this mode has, and implement [`ModeRules`](../src/sim/modes/mod.rs) for it. `stage`, `step`, `saved` and `is_sound` are required. `step` and `after_swaps` can change the [`Board`](../src/sim/board/mod.rs) and the mode's own state, which are apart. The rest have defaults: a match scores its base points, a board without a move gets new gems, and no replays are offered. [Classic](../src/sim/modes/classic.rs) is a short example.
2. **What it shares.** A game against the clock holds a [`Timed`](../src/sim/modes/timed.rs) and passes calls on to it, as [Blitz](../src/sim/modes/blitz.rs) does. If two modes need the same thing, make it a part that both hold, instead of having one refer to the other.
3. **The list.** Add it to `Variant`, `Variant::ALL` and `Rules` in [`variant.rs`](../src/sim/modes/variant.rs). `ALL` is also the order on the title screen, and must be that of the enum.
4. **Saves.** Add an entry to `SavedRules` in [`saving.rs`](../src/sim/saving.rs) and read it in `Rules::restore`. Leave the other entries as they are, because players have files like them.
5. **Menus and screen.** Describe it in [`src/modes.rs`](../src/modes.rs): its label, storage key, result lines, and whether it has the bar and the counts. Add a file to [`src/ui/modes/`](../src/ui/modes/mod.rs) that spawns its score panel and whatever else it shows, with `When::Playing(variant)`.
6. **Leaderboard.** Add a list to `Scores` in [`scores.rs`](../src/game/scores.rs).
7. **Tests.** Every mode in `Variant::ALL` goes through the [shared tests](../src/sim/modes/tests.rs) and those of saves and replays. Put tests of its own rules in its file, with the helpers of [`sim/tests.rs`](../src/sim/tests.rs), and a damaged save in [`save.rs`](../src/game/save.rs).

New events need graphics and sound, see [Architecture](architecture.md#example-change-paths). Then describe the mode above.
