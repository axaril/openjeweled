# Begilded project guide

Begilded is a live match-3 game written in Rust with Bevy. You can start a second swap while the first move is still clearing gems elsewhere. That overlap explains several design choices, from tracking the cause of each empty cell to recording the exact tick of each replay input.

## Find a topic

| Guide | Questions it answers |
| --- | --- |
| [Game rules](rules.md) | Which swaps work? How do falling gems, specials and cascades interact? |
| [Game modes](modes.md) | What changes between Classic, Poker, Blitz and Alchemy Blitz? When does the clock stop? |
| [Scoring](scoring.md) | How much is a match worth? Which multipliers apply? What earns an instant replay? |
| [Architecture](architecture.md) | Who owns the board? How does a press become a simulation event? |
| [Saves and replays](sessions.md) | What survives a restart? How can a replay show an earlier board without changing the score? |
| [Layout, graphics and sound](presentation.md) | Where do controls, shaders, effects and audio cues come from? |
| [Development](development.md) | How do I build, test, reproduce a board or capture a demo? |

## First game

From the repository root, run `cargo run --locked` with a Rust toolchain and the native build dependencies available. Choose **Classic** for untimed play. Match three gems of one color in a row or column. Try a line of four to create a Flame gem, then match it to clear nearby gems.

| Input | Result |
| --- | --- |
| Click or tap two neighboring gems | Swap them. Select the same gem twice to put it down. |
| Drag a gem | Swap along the dominant axis after moving more than 40% of a cell. |
| Arrow keys or WASD | Swap the gem under the pointer in that direction. |
| Ctrl or Hint | Mark a possible move. |
| Esc | Pause or resume, skip a replay, close the debug, settings or saved game dialog, or return from results to the title. |
| Enter | Choose Classic at the title, continue the saved game when asked, or play the same variant again from results. |
| R, Instant Replay or Watch Best Move | Watch an offered replay, or that of the best move in the result of a timed game. Press anywhere to skip it. |
| M | Toggle sound. |

## First code change

Start with [`main.rs`](../src/main.rs) for plugin registration. For gameplay, read [`Sim::step`](../src/sim/mod.rs) alongside [the simulation tests](../src/sim/tests.rs). For a screen change, start with [`Places`](../src/ui/places.rs) and [`Orientation`](../src/window/layout.rs). The guides describe the behavior in this checkout and link to the code that defines it.
