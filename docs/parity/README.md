# Aetheria parity comes first

The first deliverable is **the original game, one-for-one in Rust, GPUI and SpacetimeDB**. The true remake begins only after that port is built, documented and checked against Aetheria. Implementation has started; see the [native status](native-status.md). Intermediate checks establish correctness; they are not separate deliverables or approval stops.

**Reference baseline:** CrabGame commit `e151ec8c96e3d72e7a4f1ccb127edc2590259d42` (`1.0.0-beta.16`). Record any new baseline commit as a deliberate change and review the behavior it changes. The [game reference](../game/README.md) maps the systems; the contracts here say what must match before we mark them done. The [engine design](../remake-engine.md) distinguishes implementation choices from redesign ideas.

## What counts as a match

| Surface | Parity requirement |
| --- | --- |
| Gameplay and balance | Same available actions, gates, costs, formulas, modifiers, timers, rounding, option choices, RNG odds and eligibility for rewards. Compare the order of effects when it changes the result. “Both hunts give some reward” is not enough: tracking, boss victory and health milestones may each pay different currencies or no XP. |
| Content and presentation | Same definitions, unlock chains, screens, player flows, navigation, visual hierarchy and supported presentation features, using the original assets where their licenses permit. Native platform chrome and UI internals can differ; a missing screen, feature, cue or user-visible rule is not parity. |
| Persistence and time | Same player-visible results for starting, stopping, saving, resuming, restoring and progressing while closed. Test live and original catch-up separately where the browser deliberately or accidentally treats them differently. Preserve the original cap and bonuses, including its uncapped crown ranks. The native port starts with a fresh character in the local database; importing characters from browser Aetheria is out of scope. Native saves, backup recovery and catch-up remain in scope. |
| Architecture | Rust types, GPUI rendering, database tables, transaction handling and batching may differ internally. A faster implementation is welcome when the outputs agree; do not approve a changed outcome as an implementation detail. Use the browser checkout as development evidence, not a runtime dependency of the Rust game. |

If a browser quirk affects a player-visible outcome, preserve it or record a specific exception for approval. Do not copy a browser-specific storage or trust mechanism just because it exists in the original. Implement authority and safe persistence for the new platform; note any observable differences explicitly.

**Native scope exceptions:** The port is English-only; the browser language picker and translations are not required. Map parity still covers pointer and keyboard controls, but does not require verifying pinch on touch hardware. Portable native save files (export and re-import), desktop notifications, per-cue settings, audio, and Journal narration are not required. Local saves, in-database backup recovery, offline progress, in-game pop-ups, and readable Journal text remain in scope.

## Contract before implementation

For each feature, record **state and entry condition → trigger and order → state changes → exact reward or no reward → repeat/reset behavior → UI result**. Include units, rounding, modifier order and clock when they matter. A sequence may demonstrate a path; it is never the behavior specification. The [coverage register](coverage.md#state-coverage-method) defines how to cover branching states, shared resources, time, randomness, persistence and UI. Detailed examples should pin inputs and expected outputs, not calculate their expectations with the same code being tested.

1. **Trace the original.** Walk from the screen or timer to the mutating code. Include dependencies, negative paths, partial progress, concurrent activities and re-entry. A table of files or passing upstream tests is not enough.
2. **Capture behavior before porting it.** Use reviewed source for clear formulas and run the original when clock ordering, randomness, save restoration or UI behavior is ambiguous. Record the baseline commit, starting data, action sequence, relevant times, and resulting state/messages. For randomized rules, use controlled draws for representative cases and check real distributions separately; matching `Math.random()` internals is not necessary. Use local synthetic characters and avoid real player saves.
3. **Compare the Rust implementation.** Exercise the same scenarios in engine tests, then through SpacetimeDB for transactions/restore and through GPUI for player flows. Keep an explicit status: **mapped**, **contract drafted**, **original behavior captured**, **port verified**. A missing case is a gap, not a pass.
4. **Exit only on evidence.** Cover the full baseline catalog and progression, compare the documented edge cases and complete an end-to-end playthrough. Resolve or explicitly accept each platform difference. Keep future gameplay changes out of the port and record them separately.

Use the [development runner](development-runner.md) to capture original transition evidence and compare like-for-like case outputs across stacks. Use the [browser audit](later-ui-audit.md) for rendered, keyboard and audio behavior.

## Start at the title screen

Follow the [new-game contract](new-game.md) first: **launch → title screen → New Game → character creation → first save → welcome → first tutorial activity**. Continue in the order the original introduces gameplay: mining, smelting, inventory, first combat, then the wider systems. The Hunting Lodge contract records a later feature; having its rules written down does not move it to the front of the build. The [pre-build audits](pre-build-audit.md) record what we verified directly, what we traced in source, and what still needs a capture.

## Behavior specifications

| Area | Contract |
| --- | --- |
| Title, creator, first actions | [New game](new-game.md) |
| Slot lifecycle, saving, live ticks and time away | [Runtime](runtime.md) |
| Hero, inventory, gathering, crafting and progression rates | [Activities](activities.md) |
| Combat, bosses, Tower, weekly encounters and Slayer | [Encounters](encounters.md) · [Boss mechanics](boss-mechanics.md) · [Hunting Lodge](hunting-lodge.md) |
| Quests, collections, world time, rebirth and automation | [Progression systems](progression-systems.md) · [Quest, achievement and chapter predicates](progression-catalog.md) |
| Town, jobs, guilds, companions and tavern games | [Town systems](town-systems.md) |
| Screens, presentation and interactions | [Interface](interface.md) · [Screen transitions and control inventory](screen-transitions.md) · [Later-screen browser captures](later-ui-audit.md) |
| Canonical definitions, generators and IDs | [Content](content.md) |
| Evidence and remaining cases | [Coverage register](coverage.md) |

## Local deployment

This is a single-player desktop game. The GPUI client connects to an already-running SpacetimeDB instance on the same machine. No remote game server, multiplayer, cloud sync, database launcher or public distribution tooling is in scope.

**Closing the client is not shutting down the database.** Reopening the client uses the original catch-up rules against the saved state; leaving the database running does not extend the allowance. Playing without an internet connection is supported through the local database. Playing while that database is stopped is out of scope.

## Parked for the true remake

- [Slayer XP for roaming beasts and possible rewards for tracking](../remake-engine.md#slayer-xp-for-lodge-hunts). Parity keeps the original zero Slayer XP for those stages, while retaining bounty victory XP and craft-task XP.
- [Alternative cap progression, historical world clocks and revised speed semantics](../remake-engine.md#make-the-offline-rules-player-facing). The engine can be redesigned after parity, but these proposals do not change the baseline tests.
