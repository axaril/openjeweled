# Development

[Project guide](README.md)

Run commands from the repository root with a stable Rust toolchain and the native build tools of your platform.

```sh
cargo run --locked
cargo build --release --locked
cargo test --locked
```

Development builds have debug controls and the desktop demo. Release builds omit both.

## Tests

Tests are beside the code they check, so a module path works as a filter, such as `cargo test --locked sim::modes::poker`. For an exact board, follow the `PLAIN` fixture in [`sim/tests.rs`](../src/sim/tests.rs). To reproduce a bug with overlapping moves, keep the seed, variant, input order and tick of each swap.

Some ignored tests are tools. Run them one at a time with `cargo test --locked <name> -- --ignored --nocapture`.

| Name | Result |
| --- | --- |
| `tuning`, `gilding` | Print how often moves earn compliments, and how a bot does in Alchemy Blitz |
| `save_sounds` | Exports the sound effects as WAV files |
| `save_menu_music`, `save_classic_music`, `save_speed_music`, `save_poker_music`, `save_stratamax_music` | Render the music to `target/sounds`, including its loops and endings |
| `draw_icons` | Rewrites the icon assets |

## Debug setups

In a debug build, **G** opens a [dialog](../src/ui/debug.rs) of prepared situations, such as a special gem ready to use or a board without moves. Shift-click queues one and keeps the dialog open. The number keys [prepare them directly](../src/game/controls.rs). **B** shows the next backdrop.

Setups change the live game, including its save and leaderboard entry. Use the demo to keep experiments apart.

## Desktop demo

The [demo](../src/demo/mod.rs) plays by itself with a scripted pointer, checks states and shader pipelines, and saves screenshots. It keeps its saves in memory, starts muted and exits with a failure code if a check fails. In PowerShell:

```powershell
$folder = New-Item -ItemType Directory -Force -Path ./target/demo
$env:BEGILDED_DEMO = $folder.FullName      # must exist
$env:BEGILDED_DEMO_PART = 'basics'         # leave out for the full script
$env:BEGILDED_DEMO_SIZE = '450x900'        # portrait
try {
    cargo run --locked
} finally {
    Remove-Item Env:BEGILDED_DEMO, Env:BEGILDED_DEMO_PART, Env:BEGILDED_DEMO_SIZE
}
```

The parts are listed at the top of [`demo/mod.rs`](../src/demo/mod.rs). They do not depend on each other, so they can run at the same time.

## Web build

Install the Trunk version that the [Pages workflow](../.github/workflows/pages.yml) uses, then:

```sh
rustup target add wasm32-unknown-unknown
trunk serve
```

The workflow builds with `trunk build --release --locked --public-url ./` and publishes `dist/` from the default branch. The relative URL lets it run below a repository path.

- The [service worker](../assets/web/sw.js) needs HTTPS, so local development runs without offline support.
- The loading screen is part of [`index.html`](../index.html), so that it shows before anything else is downloaded. The [opening](../src/ui/intro.rs) removes it once the shaders are compiled.
