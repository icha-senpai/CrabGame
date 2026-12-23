# Parity development runner

[Parity plan](README.md) · [Coverage register](coverage.md) · [Rendered browser audit](later-ui-audit.md)

The original browser code is the reference implementation. This tool runs independent, versioned scenarios against it and compares selected before/after state and ordered events. It is development-only: it doesn't run a dev server, open a real player save, change the browser game, or run inside the native game.

## Run it

From the repository root with the original Node dependencies installed:

```sh
npm run parity
npm run parity -- verify clock
node scripts/run-parity.mjs list
```

`verify` is the default. It compares against the [reviewed reference output](baselines/behavior.json), based on Aetheria `e151ec8c96e3d72e7a4f1ccb127edc2590259d42` as preserved in CrabGame. `list`, `plan`, `capture`, and `verify` take an exact case ID or a dotted group prefix such as `economy`. Run `node` directly when writing JSON: npm adds a command banner to stdout.

```sh
node scripts/run-parity.mjs plan economy > economy-plan.json
node scripts/run-parity.mjs capture economy > original-economy.json
node scripts/run-parity.mjs compare original-economy.json native-economy.json
node scripts/run-parity.mjs content > original-content.json
node scripts/run-parity.mjs compare original-content.json candidate-content.json
```

`plan` exports inputs and checkpoints; `capture` executes them and exports actual observations. `compare` exits nonzero and gives exact JSON paths for missing, unexpected, changed or out-of-order results. It compares the selected fields exactly, including numbers and array order, but ignores the order of keys in a JSON object. An original scenario that hits an invalid fixture or fails an independent assertion aborts capture instead of writing a report that looks successful. Don't replace the reference output to make a mismatching port pass.

## What it covers

| Case group | Discriminating comparisons |
| --- | --- |
| `entry`, `save` | Empty slot and creation, profile defaults, failed write/reload of last valid state, backup rotation and the `before` recovery swap. |
| `clock` | 5-second resume cutoff and 60-second recap boundaries; multiple reopens, settings and Sleepless; a delayed live heartbeat; exact cap edge; live-secondary vs. return automation; Monday rollover in live and closed sessions. A recap's deferred achievements are checked separately from live events. |
| `economy`, `rng` | Zero/one/two sets of ingredients shared by a worker and hero, a worker producing the hero's missing ingredient on the same tick, blocked selection vs. toggle, pending queue skip and completion, locked vs. sold-last food, cooking failure vs. success. |
| `progress`, `world`, `town` | Hand-in readiness regressing and not paying twice on reopen, daily readiness/reward/rotation, rebirth reset vs. retained state, festival claim and calendar close, pet incubation and duplicate hatch. |
| `combat` | Charge and attack timers surviving reopen, weekly milestone retry, Mend broken by a due status pulse vs. allowed to heal, direct vs. DoT roaming-beast reward divergence. |
| `content` | Separate data projection of evaluated items (including generated variants), ordered actions, skill XP, areas, regions, bosses and progression. Verifies key references and produces field-level diffs for stats, kit, drops, recipes and initial definitions. This is not a JavaScript importer or a complete snapshot of arbitrary callable rules. |

Use the [real browser audit](later-ui-audit.md) for focus, layout and sound. A Node scenario can't verify PrimeVue or GPUI behavior, and browser handoff across actual tabs isn't part of this runner.

## Add a scenario or drive another implementation

Add a case in [cases.mjs](../../scripts/parity/cases.mjs). Give it a stable dotted ID, optional profile/calendar/feature overrides and steps. Use a single case per behavior partition, or generate a small family around a boundary. Prefer explicit assertions for critical outcomes such as “no extra payment,” then select enough related observations to diagnose a mismatch.

- **Arrange:** `fixture` writes an explicit starting field; `give`, `take`, `levels` and `due` are setup helpers. `due` means the actor is the specified number of seconds from its next completion, computed from that implementation's current duration so the contention case tests ordering rather than recipe speed. The elapsed-time cases independently check actual duration behavior. `draws` replaces subsequent gameplay draws using explicit values and fails at sequence exhaustion unless a fallback is declared. Initial generation uses a deterministic seed.
- **Drive:** `command` invokes a supported game action. `tick` drives the actual engine step. `heartbeat` invokes the real registered session callback for its interval (100 ms main, 2,000 ms secondary), with independent wall and monotonic elapsed values. `clock` advances clocks without doing work. `close`/`open` drive the original title and resume functions against in-memory storage. `settle` deliberately tests only the engine simulation and its returned report, not title or recap logic. Named combat `hook`s are for states that otherwise need a long random fight to reproduce; they are not player commands.
- **Observe:** `observe.select` maps stable field names to paths from `state`, `session`, `summary`, `recap`, `events`, `clock`, `slots`, `backups`, `result` or `rules`. Selected missing leaves are represented by `null`; nested objects keep their own key sets. `events` contains only explicitly selected events delivered to game listeners since the previous checkpoint; `recap.moments` is the separate recorded offline channel. `expect` is an independent assertion on named observed values. Comparison output keeps checkpoints and field names, not transient save encoding.

For a native adapter, read the exported `plan`, map fixture fields to native setup and run the actual native actions and database operations. Emit `{ "schema": 1, "kind": "behavior", "results": { "<case-id>": { "<checkpoint-id>": { "<field>": "<observed value>" } } } }`, using the plan's checkpoint labels and field names. The exported plans are test inputs, **not** browser saves and not a requirement that the native game persist browser-shaped records. The baseline report defines exact outputs; an adapter must observe them from its own run, never echo the reference. The Rust tests compare selected checkpoints directly from `behavior.json`, including economy and quest state, but do not yet emit a complete report or verify ordered native events.

Each browser reference case loads its own engine module graph in a fresh worker, with in-memory browser storage and fake IndexedDB, UTC, and the default 23 June 2026 noon clock unless set per case. It uses the original save and backup functions with synthetic characters. Date, elapsed session time, and CPU slice budget remain distinct. Raw browser saves, private profiles and real clock data never go into the baseline. The runner doesn't exhaust all rule combinations or measure catch-up performance; cases are targeted evidence for their contracts.

## Windows scenario: confirm an unlocked rebirth

This focused UI Automation run creates a disposable hero at the payout checkpoint from `progress.rebirth-review`, with enough levels to ascend and a 79-shard reward. It searches for iron bars in the memento picker, selects the stack, cancels one review, then confirms the same 79 shards with Dwarf and Sleepless selected. It checks the return to Hero, the 1,000-bar carry-over, and reopening without a second payout.

Run from the repository root on an interactive Windows desktop. In one PowerShell terminal, start a separate local server:

```powershell
$data = Join-Path $env:TEMP ("crabgame-rebirth-db-" + [guid]::NewGuid())
spacetime start --non-interactive --listen-addr 127.0.0.1:3029 --data-dir $data --in-memory
```

In a second PowerShell terminal, build the regular desktop client and publish the fixture build only to that in-memory server:

```powershell
cargo build --locked --manifest-path remake/Cargo.toml -p crabgame-desktop
$target = Join-Path $env:TEMP ("crabgame-rebirth-build-" + [guid]::NewGuid())
cargo build --locked --manifest-path remake/Cargo.toml -p crabgame-module --release --target wasm32-unknown-unknown --target-dir $target --features rebirth-ui-fixture
$wasm = Join-Path $target 'wasm32-unknown-unknown/release/crabgame_module.wasm'
spacetime publish --server http://127.0.0.1:3029 --anonymous --yes=skip-login --no-config --bin-path $wasm parity-rebirth-ui
./scripts/check-native-ui.ps1 -Port 3029 -Database parity-rebirth-ui -Scenario Rebirth
```

The non-default `rebirth-ui-fixture` feature changes only initial state at hero creation; the scenario still uses the real confirmation, save and reopen paths. Keep the fixture WASM separate from the regular module and never publish it to a player database. `-CaptureDirectory` saves the review, Hero and life-history screenshots. Stop the in-memory server when done.

## Windows scenario: offline moments without replay

Use the same disposable local server and regular desktop build as above. Build a separate WASM with `--features recap-ui-fixture` in place of `rebirth-ui-fixture`, and publish it to `parity-recap-ui` instead of `parity-rebirth-ui`.

```powershell
./scripts/check-native-ui.ps1 -Port 3029 -Database parity-recap-ui -Scenario Recap
```

The fixture starts a fresh hero just below the first action-count achievement. The scenario starts mining, returns to title for 61 seconds, and verifies the achievement and 50 gold in the recap. It then dismisses the recap and immediately reopens the slot to verify neither the recap nor the achievement alert replays.

## Windows scenario: Guild News

Use the regular desktop build and a disposable local server as above. Build a separate WASM with `--features guild-news-ui-fixture` and publish it to `parity-guild-news-ui`.

```powershell
./scripts/check-native-ui.ps1 -Port 3029 -Database parity-guild-news-ui -Scenario GuildNews
```

The fixture runs the real guild update against the date and guild seed used by `town.guild-news`. The desktop scenario checks a defection rumour and a 295-renown league deal, then reopens the save and verifies it can still read the news.

## Windows scenario: cleanse Dawn Meadows

Use the regular desktop build and a disposable local server as above. Build a separate WASM with `--features realm-ui-fixture` and publish it to `parity-realm-ui`.

```powershell
./scripts/check-native-ui.ps1 -Port 3029 -Database parity-realm-ui -Scenario Realm
```

The fixture starts Dawn Meadows as previously overrun, just above the cleansing threshold. The scenario checks the bounty in the region view, starts an ordinary fight to bring threat down, and verifies that the bounty and alert do not replay when the save reopens.

## Windows scenario: combat company

Use the regular desktop build and a disposable local server as above. Build a separate WASM with `--features company-ui-fixture` and publish it to `parity-company-ui`.

```powershell
./scripts/check-native-ui.ps1 -Port 3029 -Database parity-company-ui -Scenario Company
```

The fixture provides funds and the War Banner. The scenario hires three mercenaries from the region’s Company panel, verifies the wage quote, compares the waiting roster on an outdoor hunt with the deployed roster in Goblin Warren, and checks that changing the next party leaves the current fight roster alone. The new selection persists after reopening the save.

## Windows scenario: Hero page

Use the regular desktop build and disposable local server. Build a separate WASM with `--features hero-ui-fixture` and publish it to `parity-hero-ui`.

```powershell
./scripts/check-native-ui.ps1 -Port 3029 -Database parity-hero-ui -Scenario Hero
```

The fixture starts at hero level 4 with 3,000 gold. The scenario opens the Hero card preview, spends five attribute points and learns Diligence, cancels the first reset and confirms the second, then verifies that canceling pickaxe removal preserves mining. Confirming removal stops mining and the tool remains unequipped when the save reopens. Clipboard and file-picker integration are not driven by the script.

## Windows scenario: Create a Hero

Use the regular client and module builds. Publish the module to the disposable `parity-creator` database.

```powershell
./scripts/check-native-ui.ps1 -Port 3029 -Database parity-creator -Scenario Creator
```

The scenario measures the 1600×900 logical client area on a display with enough room, exercises all six steps, tests the name field and its Enter shortcut, changes portrait and colour, independently toggles starting options, and resizes to the compact character sheet. It cancels without creating a save, then creates a separate hero and reopens it. The Edge audit captures the same first draft at 1600×900 and 880×900.

Both runners hover the Random name button, a talent chip, a starting-kit item, and an origin reward, then move away to check dismissal. The item previews use a neutral new-hero baseline rather than the last save's gear, buffs, or market.

The keyboard comparison checks Tab order on each step, reverse traversal with Shift+Tab, the name field's Enter guard, and Space on the starting options. The compact Windows case checks that the chooser and character sheet share one page scroll, and that Tab brings a late origin card, footer button, or colour swatch into view. Standalone Edge also measures the sheet and chooser moving together on the compact Origin step: the CSS declares a sticky preview, but it does not pin when the document scrolls.

The Edge audit loads the desktop's bundled fonts locally and measures the wizard and sheet. The Windows runner captures the client area, excluding OS chrome, and writes `creator-layout.json` alongside the images. At 100% display scaling and a 1600×900 start size, compare the matched clean drafts with:

```sh
node scripts/compare-creator-layout.mjs <edge-output>/observations.json <windows-output>/creator-layout.json
```

The layout check enforces the same viewport, panel widths, horizontal positions, and desktop top edges within 2 px. It reports panel heights and compact top edges separately.

For exact RGB comparison, use paired creator PNGs from the same two runs:

```powershell
./scripts/compare-creator-pixels.ps1 -EdgeDirectory <edge-output> -NativeDirectory <windows-output>
```

The pixel check requires the same capture dimensions and rejects **any** different RGB value. It reports mismatched pixel counts and absolute channel error (0–255). Clean Edge frames start at the top of the page, with the pointer away from controls and decorative embers paused. Tooltip and keyboard-focus captures are interaction evidence, not part of this clean-frame comparison. Use `-CreatorCapturesOnly` with `-Scenario Creator -CaptureDirectory <windows-output>` to collect the same states independently of the Windows Tab-order assertions; this does not certify the keyboard flow.

Pixel parity is not established. In the latest 10 paired captures, the desktop panel tops differed by about 0.1 px and the sheet heights by at most 3 px, but none of the frames matched exactly. The two renderers handle text, backdrop blur, grain, and antialiasing differently, and browser-only entry controls are still visible above the creator. The comparator also detects tiny variations between otherwise settled Edge captures; it does not mask those pixels or apply a tolerance.
