# Engine, state and time

[Game reference](README.md) · [Local build and test commands](../architecture.md)

## Runtime boundaries

[main.js](../../src/main.js) starts Vue, PrimeVue, localization, the router and error handling. [App.vue](../../src/App.vue) selects the title screen or active game from the [session object](../../src/game/loop.js#L9-L12). The game isn't running merely because a route rendered; the player must open or create a slot. The app and engine are in one browser process, and each slot is independent. There is no remote authoritative server or shared player world in this version.

[`newState()`](../../src/game/engine.js#L110-L188) creates the fresh character and combines the defaults from the subsystem state builders. `state` is Vue-reactive; `G.s` points at it in normal play. [`Object.assign(G, …)`](../../src/game/engine.js#L830) composes domain modules; `this` in a subsystem method is the whole engine, not a separately stored subsystem. [Mixins tests](../../tests/mixins.test.js) check for method name collisions.

| Kind of state | Examples and ownership |
| --- | --- |
| **Definitions** | Item and skill IDs, recipe templates, area monsters, quests and balancing constants in [`game/data`](../../src/game/data/). Some exports are computed and some contain functions or localized getters. They are not player rows. |
| **Saved character** | `skills`, `hero`, `inventory`, `equipment`, `activity`, settings and subsystem records from `newState()`. `replaceState()` fills fields from defaults while retaining the same outer Vue proxy. `migrateState()` repairs older shapes and calls subsystem initialization. |
| **Current session** | Active slot, title/game mode, time-away progress and summary, tab handoff, and event listeners. These are not interchangeable with the character's saved state. |
| **Derived or cached** | Skill levels recomputed from XP; modifiers, weather lookups and combat estimates cached at specific scopes. Don't treat a cached calculation as durable character state. |
| **Presentation** | Active locale, screen selection, toasts, cooldown/progress visuals, cue playback, scroll and focus. The UI reads engine state and can issue commands; it does not run a separate simulation. |

[`loadSlot()`](../../src/game/engine.js#L304-L320) reads and migrates the slot. [`newGame()`](../../src/game/engine.js#L321-L338) builds the character, opens initial systems, sets tutorial state and saves. [`save()`](../../src/game/engine.js#L346-L362) updates `lastTick`, checks numbers and writes the slot. The backup and transfer paths are documented under [persistence](platform.md#persistence-backups-and-transfer).

## One foreground activity, several ongoing systems

The hero has one active `activity`: skill work or combat, or no activity. Skill state includes the skill and action ID plus elapsed progress and optional queue/chaining fields. Combat serializes the encounter, timers, health, effects and encounter-specific state. Farm plots, tavern workers, expeditions, home training and pet care can advance alongside either. They can contend for the same materials or gold; processing order has consequences.

| Driver | Cadence and responsibility |
| --- | --- |
| [`startLoop()`](../../src/game/loop.js#L58-L86) | A 100 ms browser interval measures elapsed time via `performance.now()`. A gap greater than five seconds takes the catch-up path rather than one large live update. |
| [`G.tickOnce(dt)`](../../src/game/engine.js#L741-L773) | Adds elapsed play time, expires blessings and buffs, advances farm, tavern systems, companions, home and daily task setup, advances the current activity, then handles health recovery and `lastTick`. Combat runs on substeps of at most 0.1 seconds. |
| Secondary interval | Every two seconds checks achievements, journal, contracts, guild contests, hunt and tavern setup, realm, routines, menu unlocks and records; paused during catch-up. Separate intervals perform visible-tab omen attempts, history snapshots, saves and backups. |
| Slot handoff | [`BroadcastChannel`](../../src/game/loop.js#L14-L31), where available, asks another tab playing the *same* slot to save and stop. It is a browser-tab protocol, not multiplayer or a database transaction. |

## Closed browser and catch-up

1. `continueGame()` claims and loads the slot. It calculates time away from `Date.now() - state.lastTick`; more than five seconds runs catch-up before starting the main loop.
2. [`simStart()` and `simStep()`](../../src/game/engine.js#L792-L818) apply the character's cap and advance the real gameplay rules in 0.5-second slices on the non-reactive state. The async wrapper yields periodically to keep the browser responsive. If the engine's idle predicate passes, it can skip the remaining steps.
3. During simulation, collections of XP, items, gold, kills, important events and the stop reason feed a summary instead of emitting the normal UI event stream. Selected follow-up checks run once after the simulation. The game saves the result; the recap itself does not give a second payout.
4. [`catchUp()`](../../src/game/loop.js#L39-L55) presents the welcome-back summary only if its initial activity predicate passes, the absence is at least one minute, and the setting permits it. Crops and workers count toward that predicate; not every passive system does.

The [offline cap breakdown](../remake-engine.md#aetherias-actual-cap-progression) traces the original eight-hour Normal base, difficulty, housing, race, talents, rebirth and uncapped Eternal Hour crown ranks. “Offline” here means calculate when the slot resumes, not keep a browser process running after exit.

### Time is not uniform

| Time input | Examples | Consequence |
| --- | --- | --- |
| Elapsed simulation seconds (`dt`) | Active skilling, combat steps, blessing duration, farm plot growth, worker progress and expedition countdowns. | Can advance quickly when resuming. |
| Current wall clock (`Date.now()` / `Date`) | Weather and festival windows, real week resets, some home production and pet feeding, cooldowns and timestamps. | A catch-up run does not replay the browser's clock through historical weather or festival windows. |
| Live-only callbacks | Routine evaluations and new random omen attempts; the latter requires a visible tab. | A routine is not automatically evaluated every two simulated seconds; existing omen timers can advance through the ordinary tick. |

The idle shortcut in `simStep()` does not consider every subsystem advanced by `tickOnce()` (for example, home companion training and pet bonding). This is a source-observed discrepancy, not a guarantee of a specific repro across all save states. See [parity-sensitive engine behavior](../remake-engine.md#parity-sensitive-behavior).

## Rules shared by domains

- **Progression feeds back into rates.** An action can give skill XP, hero XP, companion progress, mastery and modifiers that affect the next attempt; elapsed time alone cannot determine the payout.
- **Modifier layers combine.** [`modNow()`](../../src/game/engine.js#L586-L620) sums sources including role, race, attributes, talents, equipment sets, companions, world state, guilds and rebirth. `mod()` can cache that sum for the current update; `modSources()` is an explanatory view and is not identical in coverage. [`speedSources()`](../../src/game/engine.js#L638-L668) reconciles its breakdown with the effective speed.
- **Events are notifications, not the state store.** `G.emit()` drives UI and summary events; the action itself performs the mutation. The character log stores a capped list of timestamped message keys/parameters; the recap stores selected noteworthy events and aggregates instead of every swing.
- **Independent clocks and counters use named units.** Action duration is in seconds, timestamps and many cooldown definitions in milliseconds, and some duration modifiers specifically in hours. Currency and XP can also follow different rounding rules in different paths.

Evidence: [save and offline tests](../../tests/save.test.js#L81-L114), [offline recap](../../tests/offlineSummary.test.js), [old saves](../../tests/oldSaves.test.js), [stat and speed formulas](../../tests/stats.test.js), [mixins](../../tests/mixins.test.js), [tracking](../../tests/tracker.test.js).
