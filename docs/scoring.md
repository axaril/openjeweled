# Scoring

[Project guide](README.md)

## Which move gets the points?

Moves overlap, so every match and hole carries a [`Cause`](../src/sim/event.rs): the move that led to it, and its depth in the cascade. Falling gems pass it on. When causes meet, the deeper one wins, then the newer move. A move is finished once no gem or hole carries its cause.

## Points

A match of `n` gems, the `k`th of its move, has a base award of

```text
50 × (k + max(n − 3, 0)) + 350 × max(n − 4, 0)
```

Every group counts towards `k`, also when several clear on the same tick. Explosions add points for each ordinary gem they hit. A special gem caught in one scores its own detonation instead. The points are awarded when the targets are chosen, even if lightning reaches them later. See [`scoring.rs`](../src/sim/scoring.rs) for the awards.

| Variant | Factor |
| --- | --- |
| Classic, Stratamax | Level. Progress towards the next level counts base points only. |
| Blitz | 5 × combo multiplier |
| Alchemy Blitz | 5 × board multiplier |
| Poker | Matches score nothing, only [hands](modes.md#poker) do |

Speed bonuses already include the 5, so only the multiplier applies to them. They go directly to the score and are not part of what `MoveFinished` reports, nor of the best move.

## Compliments

[`Tally::rating`](../src/sim/compliments.rs) rates the waves, gems and specials of a move. The ratings of all active moves are added up, and the highest tier newly reached is announced. The GEMS and CASCADES [counts](../src/ui/counts.rs) use the same tallies.

**Excellent!** or higher also qualifies a move for a [replay](sessions.md#replays).
