# Development and verification

[Project guide](README.md) · [Architecture](architecture.md) · [Layout, graphics and sound](presentation.md)

Run commands from the repository root. [`Cargo.toml`](../Cargo.toml) defines a Rust 2024 binary using Bevy 0.20.1 with selected features. Use a stable Rust toolchain with Cargo and native build tools for your platform. The desktop build uses windowing, graphics and audio. [`build.rs`](../build.rs) embeds the executable icon when targeting Windows.

## Native build and tests

```sh
cargo run --locked
cargo build --release --locked
cargo test --locked
```

The default development build enables debug controls and the desktop demo. Release builds omit those controls. For a focused test run, pick a filter below.

| Area | Command | Where to look |
| --- | --- | --- |
| Live board | `cargo test --locked sim::tests` | [Simulation fixtures](../src/sim/tests.rs) |
| Each variant, and what all must do | `cargo test --locked sim::modes` | [Shared checks](../src/sim/modes/tests.rs) |
| Score calculations | `cargo test --locked sim::scoring` | [Award tests](../src/sim/scoring.rs) |
| Speed, ignition and streaks | `cargo test --locked sim::modes::speed` | [Speed tests](../src/sim/modes/speed.rs) |
| Hands, skulls and the coin | `cargo test --locked sim::modes::poker` | [Poker tests](../src/sim/modes/poker.rs) |
| Controls and screen states | `cargo test --locked game::tests` | [Game tests](../src/game/tests.rs) |
| Replay determinism | `cargo test --locked replays_reproduce_the_game_exactly` | [Replay tests](../src/game/replay.rs) |
| Save validation and round trips | `cargo test --locked game::save` | [Save tests](../src/game/save.rs) |
| Portrait and landscape selection | `cargo test --locked the_orientation_follows_the_window` | [Camera tests](../src/window/layout.rs) |

For an exact board, follow the `PLAIN` fixture in [`sim/tests.rs`](../src/sim/tests.rs). It encodes eight rows of color digits. Swapping `(7, 2)` with `(6, 2)` completes three zeros along the bottom. Step once at a time to inspect intermediate events, or use `settle` to collect the whole cascade. For a bug involving overlapping moves, preserve the seed, variant, input order and tick of each swap.

Some ignored tests are tools. `tuning` and `gilding` collect gameplay statistics, `save_sounds` exports WAV files and `draw_icons` rewrites icon assets. Run them individually when needed. For example, `cargo test --locked tuning -- --ignored --nocapture` prints compliment frequencies.

## Reproduce a situation while playing

In a debug build, press **G** to open the [setup dialog](../src/ui/debug.rs). Shift-click a setup to queue it and keep the dialog open. The [keyboard shortcuts](../src/game/controls.rs) also work directly during play.

| Key | Prepared situation |
| --- | --- |
| 1, 2, 3 | Flame, Lightning or Hypercube ready to use |
| Shift + 1 | Supernova ready to use |
| 4 through 8 | A line of that length |
| Shift + 3 through Shift + 8 | Intersecting lines of the chosen length and three |
| 9 or 0 | A falling gem extends a match to four or five |
| Shift + 0 | A falling gem extends a match to six |
| Shift + 9 | A board with no moves |

[`Sim::prepare`](../src/sim/setup.rs) changes a settled board and usually returns a swap to highlight. Waiting setups perform their swap automatically. A board without moves exercises Classic's ending or a timed recolor. Debug setups affect the live game, so use the scripted demo below to keep experiments separate from your saved games.

## Capture a desktop demo

The [demo driver](../src/demo/mod.rs) runs a native debug window with scripted pointer input, state checks and screenshots. It uses in-memory save slots and starts muted. Set `BEGILDED_DEMO` to an existing output folder. This PowerShell example runs the basic interaction checks in portrait.

```powershell
$folder = New-Item -ItemType Directory -Force -Path ./target/demo
$env:BEGILDED_DEMO = $folder.FullName
$env:BEGILDED_DEMO_PART = 'basics'
$env:BEGILDED_DEMO_SIZE = '450x900'
try {
    cargo run --locked
} finally {
    Remove-Item Env:BEGILDED_DEMO, Env:BEGILDED_DEMO_PART, Env:BEGILDED_DEMO_SIZE
}
```

Leave `BEGILDED_DEMO_PART` unset for the full script. [`script::steps`](../src/demo/script.rs) lists the parts, including `nova` for Supernovas, `counts` for the gem and cascade counts, `turn` for orientation, `level` for Classic progression `alchemy` for tiles and `poker` for its hands and the coin. The script checks for broken shader pipelines before exiting. A failed demo returns a failure exit code.

## Web build

The [Pages workflow](../.github/workflows/pages.yml) uses stable Rust, the WebAssembly target and Trunk 0.22.3. With Rustup and that Trunk version installed, use these commands to prepare the target and serve locally.

```sh
rustup target add wasm32-unknown-unknown
trunk serve
```

For the deployment build, run `trunk build --release --locked --public-url ./`. [`index.html`](../index.html) selects the `wasm-release` Cargo profile, copies web assets, shows a loading screen, handles browser audio startup and limits rendering resolution on high-density screens. Relative URLs let the output in `dist/` run below a repository path. The workflow publishes that directory from the default branch.

HTTPS enables the [service worker](../assets/web/sw.js). It requests the page from the network first and caches the page with its hashed build files for offline use. Local HTTP development skips registration.

The loading screen is part of the page, so it shows before anything else is downloaded. [`loading.mjs`](../assets/web/loading.mjs) fills its bar as the WebAssembly arrives. The [opening](../src/ui/intro.rs) removes it once the shaders are compiled.

Browser game saves use [separate storage](sessions.md).
