# CrabGame remake

A local single-player Windows port of Aetheria with a native GPUI client and a Rust module for SpacetimeDB 2.19.0. The first build targets [one-for-one parity](../docs/parity/README.md); redesign starts only once the port matches the original game. The original browser game stays in the repository root. The native game doesn't run Vue, use a webview, or require Node.js.

The **native port is playable** against local SpacetimeDB, from character creation through skills, combat and quests, and into weekly bosses, the Forge, omens, festivals and rebirth. The [port status](../docs/parity/native-status.md) distinguishes working flows, directly compared behavior, and missing systems. This is not full parity yet.

## Workspace layout

```text
remake/
├── Cargo.toml                 # Workspace for the native app, rules and module
├── Cargo.lock                 # Shared dependency lock
├── client/
│   └── src/
│       ├── main.rs            # Native window and app lifecycle
│       ├── assets.rs          # Embedded icons and images
│       ├── connection.rs      # Local SDK connection and authoritative snapshots
│       ├── module_bindings/   # Generated SpacetimeDB bindings
│       └── ui/                # GPUI title, creator and game screens
├── engine/                    # Pure Rust state, content, simulation and commands
└── spacetimedb/
    └── src/
        └── lib.rs             # Server module entry point; compiles to WebAssembly
```

The client renders subscribed state and sends commands. SpacetimeDB owns saves, elapsed time, random draws, and outcomes. It exposes identity-scoped views, not public save tables. The rules crate receives time and random draws explicitly, so browser reference cases can be compared without launching the desktop.

## Run on Windows

Use the MSVC Rust toolchain, Visual Studio Build Tools with the C++ tools and Windows SDK, and the `wasm32-unknown-unknown` target for the server. On the development machine Rust is under `C:\Rust`; use `cargo` and `rustup` from `PATH` rather than putting local paths in project config. Use the installed SpacetimeDB CLI **2.19.0**.

From the repository root, start a persistent local instance in one terminal:

```powershell
spacetime start --listen-addr 127.0.0.1:3000
```

In another terminal, publish to that instance and start GPUI:

```powershell
spacetime publish --server http://127.0.0.1:3000 --module-path remake/spacetimedb crabgame
cargo run --locked --manifest-path remake/Cargo.toml -p crabgame-desktop
```

Do not use `--in-memory` for a persistent hero or `--delete-data` to update an existing save database. For a separate local development database, set `CRABGAME_PORT` and `CRABGAME_DATABASE` before running the client. The client only connects to loopback; it saves the SDK's local identity per port and database in the current user's home directory. Do not delete that identity while you still need its saved heroes. `CRABGAME_EPHEMERAL=1` is for throwaway GUI testing; it intentionally does not keep the identity between launches.

The rotating-backup update changes the slot and recovery views. Close the old desktop client, publish with `--break-clients --delete-data=never` when upgrading from the previous native module, and run the matching client. This keeps existing heroes and their manual/pre-replacement snapshots; the client binaries are not interchangeable across the view change.

The server uses UTC for calendar rules by default. For a local installation using a different offset, set the database environment value `CRABGAME_UTC_OFFSET_MINUTES` when publishing, or update it with `--env-only`; automatic daylight-saving transitions are not implemented.

## Development checks

From the repository root:

```powershell
node scripts/export-native-content.mjs --check
cargo fmt --manifest-path remake/Cargo.toml --all -- --check
cargo test --locked --manifest-path remake/Cargo.toml --workspace
spacetime build --module-path remake/spacetimedb
```

Regenerate the data with `node scripts/export-native-content.mjs` when its browser definitions change. It requires Node only at development time. Regenerate bindings after a database schema change with `spacetime generate --yes --lang rust --module-path remake/spacetimedb --out-dir remake/client/src/module_bindings`.

To run the live database test, start a disposable loopback instance, publish the module to a disposable database, set `CRABGAME_PORT` and `CRABGAME_DATABASE`, then run `cargo test --locked --manifest-path remake/Cargo.toml -p crabgame-desktop -- --include-ignored`. The test uses synthetic characters and keeps its identities in memory.

On an interactive Windows desktop, use the same in-memory server with a database named `parity-*` and a debug client build:

```powershell
./scripts/check-native-ui.ps1 -Port 3027 -Database parity-smoke
```

The script uses Windows UI Automation and an ephemeral identity. An optional `-CaptureDirectory` saves the window captures as PNGs. Add `-CheckOfflineRecap` to leave a mining session closed for 61 seconds and exercise the real recap on return. This is a smoke test, not a pixel comparison of every route.

## UI and reused assets

The [original hero screen](../docs/screenshots/hero.png), [app shell](../src/App.vue) and [theme](../src/styles/main.css) guide the native desktop layout. The current styles, map, fonts, keyboard behavior and narrow layouts are not claimed as visual or accessibility parity.

Open Search from the in-game header, with `Ctrl+K`, or with `/` outside a text field. Use Up/Down to change the selection and Enter to open it. `?` lists the shortcuts; `A` returns to the current activity without restarting it. Search, the tracking board, and the expanded map can jump to a specific card without starting its activity. Display preferences and per-skill filter choices are local to the device and apply across save slots. The compact in-page map reserves ordinary scrolling for the surrounding page; use `Ctrl` + wheel to zoom it or use the expanded map for unmodified wheel zoom.

Inventory can open a catalog item even if the hero does not have it. Its source and recipe links open the corresponding card, and equipment previews use a reference opponent without modifying the save. On the skill page, set the batch size before selecting Queue. The dock's queue dialog edits only waiting batches; after stopping current work, use Start queue to continue the next available batch.

| Asset | Source in this repository | Use |
| --- | --- | --- |
| Game icons | [Original path catalog](../src/game/icons.json) | Embedded and rendered by GPUI as SVG. The desktop build does not regenerate this catalog or execute JavaScript. Icons are from [game-icons.net](https://game-icons.net) by Lorc, Delapouite and contributors, under [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/). Keep this attribution with distributions. |
| Crown image | [Original app icon](../public/icons/icon-192.png) | Embedded PNG used in the sidebar. |
| Fonts | [Marcellus SC and Alegreya Sans](client/assets/fonts/) | The original browser's display and body families, bundled with their SIL Open Font License notices. |
| Screenshots | [Browser screenshots](../docs/screenshots/) | Visual reference only, not runtime assets. |

Referencing the existing assets at compile time keeps one source of truth; the built client doesn't need the browser folders at runtime. Preserve the [original MIT notice](../LICENSE) and check the provenance of additional art, images and fonts before bundling them.

## Parity contract

The [first-run parity contract](../docs/parity/new-game.md) and [engine build order](../docs/remake-engine.md#build-order-engine-to-opening-region) define the original path. Browser-save imports and migration of existing browser characters remain out of scope. The [importer proposal](../docs/upstream-content-importer.md) is separate tooling, not a native game dependency.
