# Begilded project guide

Begilded is a live match-3 game written in Rust with Bevy. You can start a second swap while the first move is still clearing gems elsewhere. That overlap explains several design choices, from tracking the cause of each empty cell to recording the exact tick of each replay input.

These guides cover behavior that spans several files, the reasons behind it, and how to make common changes. Exact numbers and the details of each part are in the code and its comments.

| Guide | Contents |
| --- | --- |
| [Game rules](rules.md) | Swaps, matches, special gems and cascades |
| [Game modes](modes.md) | Classic, Stratamax, Poker, Blitz and Alchemy Blitz, and how to add a mode |
| [Scoring](scoring.md) | Which move gets the points, multipliers and compliments |
| [Architecture](architecture.md) | Modules, frame order and the simulation tick |
| [Saves and replays](sessions.md) | What is stored, and how replays work |
| [Layout, graphics and sound](presentation.md) | Interface, rendering, settings and music |
| [Development](development.md) | Building, testing, debug setups and the demo |

## Controls

Run `cargo run --locked` from the repository root. Click two neighboring gems or drag one to swap.

| Input | Result |
| --- | --- |
| Arrow keys or WASD | Swap the gem under the pointer in that direction |
| Ctrl | Hint |
| Esc | Pause or resume, skip a replay, or close a dialog or the result |
| Enter | Choose Classic at the title, continue a saved game when asked, or play again from the result |
| R | Watch an offered replay |
| M | Toggle sound |
