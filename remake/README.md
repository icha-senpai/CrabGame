# CrabGame remake

A local single-player Windows port of Aetheria with a native GPUI client and a Rust module for SpacetimeDB 2.19.0. The first build targets [one-for-one parity](../docs/parity/README.md); redesign starts only once the port matches the original game. The original browser game stays in the repository root. The native game doesn't run Vue, use a webview, or require Node.js.

The current client is a **layout preview**: the sidebar navigates between Hero, Inventory, World map and Quests. The hero card and skill tiles demonstrate the UI; the other screens show empty states. No server connection or gameplay is wired up. The database module builds separately and does not define game tables.

## Workspace layout

```text
remake/
├── Cargo.toml                 # Workspace for the two build targets
├── Cargo.lock                 # Shared dependency lock
├── client/
│   └── src/
│       ├── main.rs            # Native window and app lifecycle
│       ├── assets.rs          # Embedded icons and images
│       └── ui/
│           ├── mod.rs         # Desktop shell, navigation and preview screens
│           └── theme.rs       # Shared palette based on the browser game
└── spacetimedb/
    └── src/
        └── lib.rs             # Server module entry point; compiles to WebAssembly
```

The client will connect to an already-running SpacetimeDB instance on the same machine. It will render subscribed state and send player actions; tables and reducers will own persistent state and validate those actions. Generate Rust client bindings from the module once the first gameplay schema exists. Add separate crates or folders for game rules and content tooling only when they have code and a clear owner.

## Run on Windows

Use the MSVC Rust toolchain, Visual Studio Build Tools with the C++ tools and Windows SDK, and the `wasm32-unknown-unknown` target for the server. On the development machine Rust is under `C:\Rust`; use `cargo` and `rustup` from `PATH` rather than putting local paths in project config. Use the installed SpacetimeDB CLI **2.19.0**.

From the repository root:

```powershell
cd remake
cargo run --locked -p crabgame-desktop
```

From `remake/`, run the independent checks:

```powershell
cargo fmt --all -- --check
cargo test --locked -p crabgame-desktop
spacetime build --module-path spacetimedb
```

`spacetime build` compiles the module without publishing it. Opening the desktop preview does not need a running database.

## UI and reused assets

The [original hero screen](../docs/screenshots/hero.png), [app shell](../src/App.vue) and [theme](../src/styles/main.css) guide the desktop layout: left navigation, top status bar, hero and skill panels, and an activity dock. GPUI draws those elements natively. The preview does not yet reproduce every screen, the original fonts, the world map or the mobile layout.

| Asset | Source in this repository | Use |
| --- | --- | --- |
| Game icons | [Original path catalog](../src/game/icons.json) | Embedded and rendered by GPUI as SVG. The desktop build does not regenerate this catalog or execute JavaScript. Icons are from [game-icons.net](https://game-icons.net) by Lorc, Delapouite and contributors, under [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/). Keep this attribution with distributions. |
| Crown image | [Original app icon](../public/icons/icon-192.png) | Embedded PNG used in the sidebar. |
| Screenshots | [Browser screenshots](../docs/screenshots/) | Visual reference only, not runtime assets. |

Referencing the existing assets at compile time keeps one source of truth; the built client doesn't need the browser folders at runtime. Preserve the [original MIT notice](../LICENSE) and check the provenance of additional art, images and fonts before bundling them.

## What we build first

Start with the [first-run parity contract](../docs/parity/new-game.md): the title screen, New Game, character creation, first save, and the first tutorial activity. The [engine build order](../docs/remake-engine.md#build-order-engine-to-opening-region) follows the original opening from there. This is the beginning of the full port, not a separate demo. The [importer proposal](../docs/upstream-content-importer.md) is separate tooling, not a native game dependency.
