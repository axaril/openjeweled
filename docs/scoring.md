# Scoring and compliments

[Project guide](README.md) · [Game modes](modes.md) · [Saves and replays](sessions.md)

A single swap can produce several matches, including simultaneous ones. To check a score, group the matches by move, calculate their base awards in order, add the explosions, then apply the mode's factor. Timed play can also pay a separate speed bonus.

## Which move gets the points?

[`Cause`](../src/sim/event.rs) pairs a move ID with its cascade depth. Swaps start at depth zero. A clearing gem leaves a hole one level deeper, and [falling gems](../src/sim/board/falling.rs) carry the cause forward. When causes compete, the deeper one wins. A tie goes to the newer move.

[`ActiveMove`](../src/sim/scoring.rs) counts matches for its own move. Each group increments the count, even when several groups clear on one tick. `MoveFinished` reports the accumulated points once no gem or hole carries that move's cause.

## Base awards

For a group of `n` distinct gems at position `k` in its move, starting at 1, [`match_points`](../src/sim/scoring.rs) computes

```text
50 × (k + max(n − 3, 0)) + 350 × max(n − 4, 0)
```

| Gems in group | 3 | 4 | 5 | 6 | 7 | 8 |
| --- | --- | --- | --- | --- | --- | --- |
| First match | 50 | 100 | 500 | 900 | 1,300 | 1,700 |
| Second match | 100 | 150 | 550 | 950 | 1,350 | 1,750 |

Crossing lines share their intersection and count as one group. Creating a special pays the match award. Detonating it can add these points.

| Explosion | Base award |
| --- | --- |
| Flame | 20 for firing, plus 20 per ordinary gem hit |
| Blazing Speed blast | 20 per ordinary gem hit |
| Lightning or Hypercube | 50 per ordinary gem hit |
| Supernova | 20 for firing, plus 20 per ordinary gem hit in the 3 × 3 area around it and 50 per ordinary gem hit elsewhere |

A Supernova combines a Lightning and a Flame, and each gem pays for only one of them. In the middle of a full board of ordinary gems it reaches 39 cells. If a triple along its row sets it off from the middle, 6 other gems around it burn and 30 are struck, for `20 + 6 × 20 + 30 × 50 = 1,640`, besides the match.

An explosion that triggers another special lets that special score its own detonation. Targets already marked for destruction cannot pay again. [`explode`](../src/sim/specials/explosions.rs) awards the points when it selects targets, even when individual strikes arrive later.

## From base points to the scoreboard

| Variant | Match and explosion awards | Speed bonus |
| --- | --- | --- |
| Classic | Base × level | None |
| Poker | None. Only [hands](modes.md#poker) score. | None |
| Blitz | Base × 5 × [combo multiplier](modes.md#the-combo-multiplier) | Listed bonus × combo multiplier |
| Alchemy Blitz | Base × 5 × board multiplier | Listed bonus × board multiplier |

**Classic example.** A move makes two triples and then a five. The base sum is `50 + 100 + 600 = 750`. At level 3, this adds **2,250 points** and **750 level progress**. The two triples count separately even if they happened on the same tick.

**Alchemy example.** At board multiplier ×2, a first triple that starts a speed streak pays `50 × 5 × 2 = 500` plus `200 × 2 = 400`. The score increases by **900**. With no further matches or explosions, `MoveFinished` reports **500** because [`credit_swaps`](../src/sim/modes/timed.rs) adds the bonus directly to the score. The listed bonus rises by 100 per qualifying swap from 200 to 1,000.

## Gem and cascade counts

While moves run, [two counts](../src/ui/counts.rs) can come up below the score, or inside its strip in portrait. Both use the same tallies as the compliments. Poker leaves them out.

| Count | Appears at | Meaning |
| --- | --- | --- |
| GEMS | 10 | Gems cleared by all active moves together, explosions included |
| CASCADES | 3 | Waves of matches, counting the first. With several active moves, the highest of them |

A count that rises is shown anew. Otherwise it fades after 1.6 seconds, even if its move is over by then.

## Compliments and replay eligibility

[`Tally::rating`](../src/sim/compliments.rs) rewards waves, gems cleared, the largest group, and specials created or detonated. A Supernova counts as both a Flame and a Lightning. Multiple matches by one move on one tick count as one wave. The game sums ratings across active moves and announces the highest newly reached tier. A one-tier dip alone does not reset the announcement.

| Minimum rating | 3 | 6 | 12 | 20 | 30 | 45 |
| --- | --- | --- | --- | --- | --- | --- |
| [On-screen text](../src/graphics/effects/mod.rs) | Good! | Excellent! | Awesome! | Spectacular! | Extraordinary! | Unbelievable! |

In Classic, **Excellent!** or higher can earn a replay. For example, four successive waves of triples rate 5 and earn Good! Five waves rate 9 and earn Excellent! The [replay offer](sessions.md) waits for the contributing moves to finish. In timed games, the same rating decides whether the [best move](sessions.md#replay-of-the-best-move) has a replay.
