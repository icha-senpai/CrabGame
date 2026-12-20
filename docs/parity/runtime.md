# Runtime, slots and time: parity rules

[Parity plan](README.md) · [State and sources](../game/engine.md) · [First run](new-game.md)

**Evidence:** Source traced against the pinned baseline. Existing browser and Node checks are recorded in the [audit](pre-build-audit.md); rows below are specifications, not claims that every combination was exercised.

## State and commands

| State | Owner / lifetime | Rule |
| --- | --- | --- |
| Slot | Four independently saved characters; active slot is nullable. | Title “Continue” chooses the last readable slot; loading does not grant the starting kit again. New state, replacement and migration are distinct operations. |
| Session | Not part of the character save. | `inGame`, `welcome`, `catching`, `offline` recap and `elsewhere` are independent flags, not a single persisted phase. A failed load returns to/remains at title rather than starting timers against an empty slot. |
| Foreground activity | Saved per hero. | One skill action, one combat encounter, or none. Changing screens does not change activity. A stopped foreground activity does not stop workers, plots, home work or expeditions. |
| Derived work | Scope matters. | `tickCache` lasts one `update`; UI memoization lasts one task; weather totals cache by wall-clock minute. Changes to modifiers or selected gear can affect future tick boundaries; do not persist these caches as character state. |
| Notifications | Ephemeral event listeners; capped persistent hero log; transient catch-up report. | `emit` normally notifies listeners. When `tracker` exists, it suppresses the normal stream and records allowlisted moments (up to 400). Currencies/XP/inventory are changed by the rules, not by accepting the notification. |

Sources: [state, restoration and events](../../src/game/engine.js#L110-L258), [slots](../../src/game/engine.js#L273-L401), [modifier cache and weather](../../src/game/engine.js#L559-L622), [tick cache](../../src/game/engine.js#L729-L740).

| Command or condition | Preconditions → behavior |
| --- | --- |
| Create | Character creator and slot selection supply the profile. Apply fresh state and setup once; request before-copy of the old slot before replacing it. The original starts `keepBefore` asynchronously on new game, while the import placement path awaits it. Do not take a new backup of the replacement and label it the old save. |
| Continue | Reject while catching up → optional tab claim → load and migrate slot → calculate away time from persisted `lastTick` → settle if strictly above 5 s → mark session active and start loop. |
| Active same-slot handoff | In the browser, a different tab's claim for the same slot causes the active tab to save, stop timers and show the elsewhere overlay. Continuing claims and reopens; absent `BroadcastChannel`, this browser protocol doesn't run. In the native local app, apply the one-active-owner invariant without requiring browser tabs. |
| Exit to title | With keep enabled and not displaced, save and request a backup. Always stop timers, clear active session and recap, and clear slot selection. Deletion flow can exit without saving. |
| Import vs. load | Original UI decodes and validates before choosing/writing the destination; it asks for confirmation for occupied slots. Browser character import is out of scope. Native save and restore must still validate the replacement and confirm before overwriting. |
| Migrate | The browser repairs missing fields and invalid numbers and accounts for older starter tools, fishing progress and deleted IDs. This explains original load behavior, not a requirement to port browser save migrations. Native data evolves from its own schema. |

Sources: [loop entry points](../../src/game/loop.js#L14-L31), [load, create and exit](../../src/game/loop.js#L89-L120), [state repair](../../src/game/engine.js#L190-L213), [migration](../../src/game/engine.js#L430-L469), [title transfer](../../src/components/TitleScreen.vue#L82-L132), [backup tiers](../../src/game/backup.js#L14-L23).

### Recovery state, not just a file format

| Distinct operation | Original visible behavior to match or scope explicitly |
| --- | --- |
| Normal save | Keep the active slot/last-selected distinction. Save updates the elapsed-time reference, repairs applicable invalid numbers and updates the last-slot pointer only on success. Failure warns on its own rate limit; existing copy isn't equivalent to a successful new save. |
| Rotating backup | Each slot has recent/hour/day copies kept in independent storage. Rotation moves prior snapshots outward when due instead of putting the **same current snapshot** in every tier. The independent `before` snapshot is an overwrite safety net, not part of timed rotation. Display saved timestamp and hero summary from that copy. |
| Recover from title | Recovery can appear for an empty **or unreadable** slot if some backup exists. Selecting the suggested backup writes that saved character back to its slot and refreshes menu state; it does not silently create a new hero nor enter combat on restore. Discard clears backup options; deleting a slot requires different confirmation and clears its copies. |
| Restore during a game | Settings confirm with target backup timestamp/name, **read that snapshot first**, save the current character, await the `before` copy, then apply the replacement through `loadSave` (replace, migrate, save). Restoring `before` therefore swaps it with the current hero. A failed read warns and does not replace. This path does not call `continueGame` or settle away time. Import uses the same active replacement path after validation and confirmation. |
| External save | The original transfer view rejects invalid shape, gives file/copy/link paths, and chooses the newest readable save in a supported rescue bundle. These are browser reference flows. The port does not read or write browser save formats; native backup and recovery use the port's own state. |

[Backup rotation](../../src/game/backup.js#L51-L86) · [title recovery and removal](../../src/components/TitleScreen.vue#L55-L78) · [settings saves](../../src/components/SaveSettings.vue) · [transfer entry and validation](../../src/game/transfer.js#L32-L72).

The native module stores **recent, hourly, daily, before-replacement, and manual** snapshots in a private backup table. A new save, open, or close requests a recent copy; active save commits check the five-minute cadence. Hourly and daily promotions move the earlier snapshot itself, not a new copy of the current hero. An in-place update can still read the old manual and before fields and promotes them to the new table without dropping the save table. This is recovery within the same local database, not an external or independent backup.

The owner-only backup view exposes timestamps and hero summaries, not raw backup state. Confirmation identifies both the slot generation and the selected snapshot timestamp: a copy that rotated or a hero replaced by another window must be reviewed again. Restore validates the selected copy, preserves the current readable hero for undo, and records the restored hero at the current time. A title restore does not enter the game; an in-game restore requires the active writer and keeps the session and current screen open without simulating the age of the snapshot. Deleting a slot removes its copies.

## Clock domains and ordering

Time steps are in **seconds**. Calendar timestamps, tab handoff and many feature deadlines are in **milliseconds**. Track the following separate dispatch modes instead of treating all tick methods as one event.

| Mode | Schedule and ordered effects |
| --- | --- |
| Live main | Browser calls every 100 ms and measures `dt` with `performance.now()`. If `dt > 5`, use catch-up; otherwise `update(dt)`. Elapsed of exactly `5` takes the ordinary live path. |
| Main update | Clear tick cache → increase `playTime` → expire blessings and potion/elixir → farm → workers, trips, drink expiry, omens, prayer → pet companion update → home company update → ensure daily/weekly tasks → skill update **or** auto-drink and combat substeps (each ≤0.1 s) → HP recovery/clamp → write wall-time `lastTick`. The foreground activity is read after the background updates. |
| Live secondary | Approximately every 2 s, skipped while settling: achievements → journal/Crown → guild contracts/affairs → forge duel → league rollover/news → rival/forge → shard peak → fallen rumours → posters → roamer → craft task payment → patrons → realm → routines → unlocks → records. Follow the order, especially if different features can react to this update's gains. |
| Other live | Omen attempt every 60 s when tab visible; snapshot on entry and every five minutes; save every ten seconds; request backup on entry and every five minutes. Hiding schedules save/backup and unload attempts save. Backup reminder is a distinct delayed event. |
| Wall-time readers | Weather, local calendar, expiry clocks, patron arrivals, pet food/gifts, cooldowns, home storage and other readers use current wall time unless supplied another `now`. They are not stepped through past timestamps during ordinary catch-up. |

[`tickOnce`](../../src/game/engine.js#L736-L773) · [background system order](../../src/game/systems.js#L721-L729) · [live intervals](../../src/game/loop.js#L58-L86).

## Settlement transition

1. Save/restore the pre-settlement hero; distinguish an explicit `exitToTitle` from a suspended window. Decide time away from the persisted slot timestamp on reopen, not the last render. `save()` updates `lastTick` even when reporting storage failure.
2. Snapshot `hadActivity = activity || farmBusy() || workersBusy()` **before** simulating. The original cap comes from [the full formula](../remake-engine.md#aetherias-actual-cap-progression), including the active Sleepless override and all learned bonuses; `total = min(seconds, cap × 3600)`. Keep actual away seconds separately from credited seconds.
3. Capture starting levels and activity for the recap. Run the normal update with `min(0.5, remaining)` on raw saved state. The async runner yields to the browser in slices; the time budget of the UI loop isn't extra game time. Preserve substep ordering. Its early-out is conditional on no activity, full HP, no busy farm, no potion, no elixir, no positive blessing and no `systemsBusy()`. The latter checks workers, drink and current event—not all systems the main tick calls. Do not silently “fix” that during parity.
4. After the main simulation, run **only** achievements → journal/Crown → realm → unlocks → records with tracking enabled. The live-secondary craft-task payment and routines are not in this list. Show a recap only if `hadActivity`, actual away is at least 60 seconds and `offlineSummary` isn't false. Save, clear catch-up progress, then resume the normal loop. Dismissing the recap can surface noteworthy finds already earned, not grant them again.
5. HP accrues only while `0 < hp < maxHp`; increment per elapsed recovery interval (6 s in combat, 3 s otherwise, with the Sap modifier outside combat). At full health or non-positive HP clear the recovery accumulator; clamp over-max health. Death/retreat rules belong to the [combat contract](encounters.md).

The native recap uses the same eligibility threshold and preference. It reports elapsed time and cap, the activity at departure, completed level increases, earned gold and XP, item deltas, defeats, food eaten, Tower tokens and expeditions. It also captures a bounded stream of notable events: Mythics and other rare finds appear first, then successes and warnings, with occurrence order preserved in each group. Repeats are counted together, achievements are grouped, and each action keeps only its last mastery milestone. Eight rows are shown initially. The stream does not include every original event source or ordinary live notices.

A sleeping live window that crosses Monday can show the retired weekly fight and why it ended. A closed save normalizes its expired weekly fight first; if it has no other eligible work, there is no recap. Turning the recap off skips the snapshots and moment collection, not the simulation or the earned rewards.

Sources: [simulation and cutoff](../../src/game/engine.js#L775-L826), [HP timing](../../src/game/engine.js#L765-L772), [save and backup](../../src/game/engine.js#L346-L375), [settlement](../../src/game/loop.js#L39-L55), [recap](../../src/components/OfflineSummary.vue#L29-L106).

## State coverage, not a sample run

| Mix of conditions | Compare these branches |
| --- | --- |
| Reopen × first/occupied/corrupt slot × short/long gap | Missing or unreadable slot must not create a hero; distinguish 5 s cutoff, 60 s recap boundary, no activity and recap disabled. Check loading vs. creating with identical hero name. |
| Cap × activity × time-domain effect | Fit/exceed cap; no positive allowance during active Sleepless; seasonal weather during live versus a calendar transition while closed; distinguish absolute cooldown from duration spent only in simulation. |
| Shared resources × update order | Worker consumes last input before hero recipe vs. farm harvest supplying it before worker; pay only successful effects, capture stop/queue branch and net item recap. |
| `hadActivity` × baseline idle predicate | No foreground plus busy farm or worker; home/pet work only; active activity stops mid-run. Compare both elapsed processed and whether a recap is shown. |
| Retry × already-applied result | Close recap, save, reopen, or retry a native request. A retry is not a deliberate second click that toggles an action. No second copy of an award. |

Original evidence: [saves and simulation](../../tests/save.test.js), [historic saves](../../tests/oldSaves.test.js), [recap](../../tests/offlineSummary.test.js), [backup](../../tests/backup.test.js), [weather](../../tests/weather.test.js), [home](../../tests/home.test.js). Browser timing combinations and native adapter behavior are not all captured.
