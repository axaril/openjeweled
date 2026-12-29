# Game rules

[Project guide](README.md)

The board has 8 rows, 8 columns and 7 colors. Rows count from zero at the top.

## Swaps

Two neighboring gems can be swapped while the rest of the board is busy, as long as both are at rest and not about to be destroyed. Lightning, Supernova and Hypercube strikes block all board input. A Flame blast does not.

Whether a swap matches is decided **when it completes**, not when it begins. Another move can therefore spoil it on the way, or help it. `SwapRejected` tells whether it would have matched at the start, because Blitz does not count a spoiled swap as a mistake. A swap that goes back still has a move ID.

## Matches

Lines that share a gem form one group. Adjacent parallel lines stay separate unless another line connects them.

| Shape | Special gem |
| --- | --- |
| Four in a line | Flame |
| Five in a line | Hypercube |
| Six or more in a line | Supernova |
| Crossing lines (L, T or +) | Lightning, plus the usual one for each line of four or more |

A match can [wait](../src/sim/board/waiting.rs) for a visible falling gem that would make it better, such as a fifth red about to land beside four. This is decided anew on every tick.

## Special gems

| Special | Set off by | Destroys |
| --- | --- | --- |
| Flame | A match or another special | 3 × 3 area |
| Lightning | A match or another special | Its row and column |
| Supernova | A match or another special | Three rows and three columns |
| Hypercube | A swap with any gem, or another special | All gems of that color. Two swapped with each other destroy all colors. |

- Explosions hit gems where they are drawn, so a gem falling past is caught.
- If a match earns a special where there already is one, the old one goes off and the new one stays.
- New specials are briefly safe from Flame blasts.
- Nothing starts to fall during strikes, or while a Flame is setting off another special. Gems already falling go on.

## Falling and new gems

A gem belongs to its destination cell from the moment it starts to fall, while its height `y` catches up. `GemState::Free` therefore covers both falling and resting.

New colors are drawn for a whole batch at once, and [drawn again](../src/sim/board/generation.rs) if the board has no move, preferring boards where a move earns a special. The number of draws is limited, so this is not a guarantee. From level 2 on, Classic takes the first draw, which is how its games end. The [modes](modes.md) differ in what happens to a board without moves.
