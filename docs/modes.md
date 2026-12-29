# Game modes

[Project guide](README.md)

Each variant has a file in [`sim/modes`](../src/sim/modes/mod.rs) that implements `ModeRules`.

| | Classic | Stratamax | Poker | Blitz | Alchemy Blitz |
| --- | --- | --- | --- | --- | --- |
| Goal | Advance through levels | Score before the bank runs dry | Make the best hands | Score before time runs out | Turn all tiles gold to earn time |
| Ends | No moves left | The bank is empty | The coin shows a skull | Time is up | Time is up |
| No moves left | Game over, unless the level is complete | New colors | New colors | New colors | New colors |
| Replays | During play | During play | No | Best move, with the result | Best move, with the result |

## Classic

Reaching the target closes input at once, but cascades still score at the old level. The next level [shuffles](../src/sim/board/shuffle.rs) the gems that are there, keeping their colors and specials, and tries to leave several moves in the lower half.

## Stratamax

[Stratamax](../src/sim/modes/stratamax.rs) shares its [levels](../src/sim/modes/levels.rs) with Classic, but the board stays exactly as it is between them. Each valid move costs 3 gems plus the level from a **bank**, and gets one back for each gem it clears. A gem that becomes a special counts then, and not again if the same move also sets it off.

Moves can overlap, so the bank is settled only once the whole board has come to rest. That adds the reward for a completed level, and then ends the game if nothing is left. Before that, the bank can be below zero, which only keeps new moves from being made.

The bank has no limit. Its bar is full at the most the bank has held on this level, so it starts each level full, and passing that peak raises it.

## Poker

Each swap that matches deals one card of its color, and five cards make a hand. Cascades deal nothing. Two matches of different colors at once make a card that can be either, and making a Hypercube or swapping two makes a wild one. Swapping a Hypercube with a gem deals the color of the gem. The hand is settled as the best its cards allow.

Every hand but a Flush uses up part of a countdown, low hands and later hands more. When it runs out, a **skull** covers the lowest hand still free, up to Four of a Kind. While there are skulls, hands that score fill an eliminator that removes the highest one.

A hand under a skull scores nothing and flips a **coin**, which ends the game on a skull. The chances are 1 in 2 for the first flip of a game, 1 in 3 for the second, and none for the third. The first flip ever always goes well, which is remembered with the leaderboard.

The original's length of the countdown is unknown. The one here is our own choice.

## Blitz and Alchemy Blitz

Both hold a [`Timed`](../src/sim/modes/timed.rs) part with the clock, the [speed bonus](../src/sim/modes/speed.rs) and the ending. Neither builds on the other. The clock and board input start together, once the board has settled.

Quick swaps in a row earn a speed bonus, and later charge a meter that makes the board faster. At full charge, **Blazing Speed** makes direct matches explode. Cascades do not count for any of this.

Three timers run separately:

| Timer | Stands still during |
| --- | --- |
| Game clock | Matching and destruction, but not falling. Blazing Speed keeps it running. |
| Streak | Falling, matching and destruction. Strikes of lightning start its patience over. |
| Blazing Speed | Matching and destruction, even while the game clock runs |

At zero, Blazing Speed is played out first, with swaps still allowed. Then input closes, the last moves finish, and the [final hurrah](../src/sim/modes/hurrah.rs) sets off all remaining specials. All of it scores.

### The combo multiplier

Only Blitz has the [combo multiplier](../src/sim/modes/combo.rs), which rises with matches made without a mistake, cascades included. A mistake is a swap that matches nothing. The first resets the progress to the next multiplier, and each further one without a match in between lowers the multiplier. It no longer changes once time is up.

### Alchemy tiles

[Tiles](../src/sim/modes/alchemy.rs) belong to board positions, not gems, and go from Base to Lead to Gold. A match flips every tile in the rows and columns of its lines. Explosions flip the tiles behind the gems they destroy.

When all are gold and nothing is matching or exploding, the tiles start over, the board multiplier rises, and time is added, less for each board. A board finished after time is up earns no time. Points of the finishing tick still have the old multiplier.

## Add a mode

The compiler asks for most of the later steps once the variant exists.

1. **Rules.** Create `src/sim/modes/<mode>.rs` with a struct for the state only this mode has, and implement [`ModeRules`](../src/sim/modes/mod.rs). [Classic](../src/sim/modes/classic.rs) is a short example.
2. **What it shares.** A game against the clock holds a `Timed` and passes calls on to it, as [Blitz](../src/sim/modes/blitz.rs) does. If two modes need the same thing, make it a part that both hold, instead of having one refer to the other.
3. **The list.** Add it to `Variant`, `Variant::ALL` and `Rules` in [`variant.rs`](../src/sim/modes/variant.rs). `ALL` must have the order of the enum.
4. **Saves.** Add an entry to `SavedRules` in [`saving.rs`](../src/sim/saving.rs) and read it in `Rules::restore`. Leave the other entries as they are, because players have files like them.
5. **Menus and screen.** Describe it in [`src/modes.rs`](../src/modes.rs), give it a cell of the menu in [`title.rs`](../src/ui/title.rs), where one is still free, and add a file to [`src/ui/modes/`](../src/ui/modes/mod.rs) for its panels.
6. **Leaderboard.** Add a list to `Scores` in [`scores.rs`](../src/game/scores.rs).
7. **Tests.** The [shared tests](../src/sim/modes/tests.rs) and those of saves and replays cover every mode in `Variant::ALL`. Test its own rules in its file, and a damaged save in [`save.rs`](../src/game/save.rs).

New events need [graphics and sound](architecture.md#common-changes). Then describe the mode above.
