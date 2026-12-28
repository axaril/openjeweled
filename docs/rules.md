# Game rules

[Project guide](README.md) · [Game modes](modes.md) · [Scoring](scoring.md)

The [board](../src/sim/mod.rs) has **8 rows, 8 columns and 7 colors**. [`Pos::new(row, col)`](../src/sim/board/grid.rs) counts from zero at the upper left. Rows increase downward. Only horizontal and vertical neighbors can trade places.

## What makes a swap work?

A player can move two ready gems while another part of the board is busy. [`Sim::can_swap`](../src/sim/board/swapping.rs) checks that the variant still allows moves, the positions are adjacent, and both gems are ready. Ready means resting at their destination, free of a fuse and outside a waiting match. [`Game`](../src/game/mod.rs) also requires active play and blocks board input during Lightning, Supernova and Hypercube strikes. A Flame blast alone leaves unrelated swaps available.

An ordinary swap takes 24 ticks at normal speed. The game checks for a line through either exchanged gem **when the swap completes**. If neither matches, `SwapRejected` signals the return journey, and whether the swap would have matched when it began. A gem already doomed by an explosion can finish the exchange without reversing. A swap that starts and later reverses still has a move ID. An attempt refused before it starts has none.

**Hints** use `available_moves` to find matching exchanges among ready gems and legal Hypercube swaps. `suggest_move` indexes that list using the current tick. A successful hint lasts up to four seconds and starts a 2.5-second cooldown. If a cascade leaves no suggestion right now, asking costs no cooldown.

## Lines and intersections

[Matching](../src/sim/board/matching.rs) finds maximal runs of at least three equal colors, scanning rows before columns. Lines that share a gem form one group. Adjacent parallel lines stay separate unless another line connects them. Hypercubes have no matching color.

| Shape | What remains |
| --- | --- |
| Three in a straight line | No special |
| Four in a straight line | One Flame |
| Five in a straight line | One Hypercube |
| Six or more in a straight line | One Supernova |
| Intersecting lines, including L, T and + | One Lightning, plus the usual special for each line of four or more |

For example, this T contains six red gems. Its arms share a single cell. It scores as one six-gem match and leaves both a Lightning and a Flame.

```text
R R R R
. R . .
. R . .
```

[Clearing](../src/sim/board/clearing.rs) chooses the first swapped cell in the group as its origin, then falls back to a crossing or the middle cell in row-major order. The first special appears at the origin. Additional ones use free cells near the centers of their lines. If an existing special occupies a cell that earns another, the old one fires and the new one survives that tick.

A [waiting match](../src/sim/board/waiting.rs) can grow. For example, a swap completes four reds while a visible fifth red is about to land at one end. The game can wait and award a Hypercube. A falling sixth gem can turn a five into a Supernova the same way. The predicted group must contain the current group, add gems and earn at least as many specials. The prediction is checked every tick. Holes and doomed gems below a falling candidate make its landing uncertain.

## Special gems in motion

| Special | How it fires | Effect |
| --- | --- | --- |
| Flame | Match its color or hit it with another special | Blasts a 3 × 3 area centered on itself on a stationary board. |
| Lightning | Match its color or trigger it in a chain | Strikes along its entire row and column, breaking targets outward from the center. |
| Supernova | Match its color or trigger it in a chain | Strikes three rows and three columns, its own and those on either side, outward from the center. |
| Hypercube | Swap with any ready neighbor | Both stay in place. The cube targets the partner's color. Two cubes together target all colors. |

A Hypercube hit by another blast takes the triggering color. [Explosions](../src/sim/specials/explosions.rs) use actual gem heights, so a falling gem can be hit on the way past. Gems above the visible edge and those already marked for destruction are skipped. New specials are spared on the creation tick and protected from Flame blasts for 0.25 seconds.

A Flame that lights another special holds new falls during its 0.15-second fuse. Lightning, Supernovas and Hypercubes select targets up front and break them later. [Hypercube leaps](../src/sim/specials/leaps.rs) schedule the individual strikes. During a hold, existing falls can continue toward assigned destinations.

## Cascades and new colors

A [gem](../src/sim/board/gem.rs) owns its destination cell while its height `y` catches up. `GemState::Free` therefore covers both falling and resting. Clearing gems support the column until they vanish. [Gravity](../src/sim/board/falling.rs) then assigns free gems to lower holes and fills openings at the top. New landings can make more matches for the same move.

[Generation](../src/sim/board/generation.rs) draws colors in batches. A whole-board draw seeks a playable board without existing matches. Refills allow cascades. Where a move is required, the first five attempts favor a move that earns a special, then any move suffices. A surviving Hypercube supplies a move. From Classic level 2 onward, refills accept the first draw even if it leaves no moves.

Generation has a retry limit. After 200 retries the last draw stands, so these preferences are not guarantees. [Game modes](modes.md) explains how each variant handles a settled board with no moves.
