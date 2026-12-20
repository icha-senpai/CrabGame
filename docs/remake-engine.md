# Remake engine: source review and design

**Status:** Design notes, not implemented. The source review is against the Aetheria code in this checkout at `e151ec8c96e3d72e7a4f1ccb127edc2590259d42` (`1.0.0-beta.16`). The [remake workspace](../remake/README.md) currently contains a GPUI preview and a starter SpacetimeDB module. The [parity plan](parity/README.md) governs the first build; later gameplay proposals below do not change the baseline.

**Recommendation:** Build from the engine up. Put gameplay rules in a plain Rust crate and call them from SpacetimeDB reducers. Share the rules between live and closed-client play while preserving where Aetheria deliberately or accidentally differs. Implementation can change; the observable cadence, order and results must match during parity.

## What the original actually does

| Area | Behavior in the browser game | What to carry forward |
| --- | --- | --- |
| State and rules | [`newState()`](../src/game/engine.js#L110-L188) combines character state, inventory, equipment, progression and subsystem defaults. One reactive `state` is shared through `G.s`; [`Object.assign`](../src/game/engine.js#L830) attaches the domain methods to `G`. | Keep domain modules, but make dependencies explicit. UI state, persistence and a character's gameplay state should not share a mutable singleton. |
| Live updates | [`loop.js`](../src/game/loop.js#L58-L83) passes elapsed seconds to `G.update()` on a 100 ms browser interval. [`tickOnce()`](../src/game/engine.js#L736-L773) expires buffs, advances farming, workers, expeditions and companions, runs skilling or combat, and regenerates HP. Another interval runs achievements, journal, routines and other periodic rules. | Preserve interactions driven by those intervals. A native client need not repaint or poll at those intervals to achieve the same outcome. |
| Skilling | [`updateSkill()`](../src/game/skilling.js#L224-L244) accrues time, recalculates the current action duration each update, checks requirements as each attempt comes due, and handles chaining, queues and running out of supplies. [`completeAction()`](../src/game/skilling.js#L96-L172) spends or preserves materials, rolls outcomes, and awards items, mastery and XP. | An activity is a repeatable state machine, not a timer with a payout at the end. Re-evaluate requirements and outcomes at each completion. |
| Combat | [`updateCombat()`](../src/game/combat.js#L182-L262) resolves status effects, tactics, boss moves, hero attacks, company actions and enemy attacks in an order that affects survival. [Combat XP](../src/game/fighting.js#L56-L63) comes from damage and spell use; [kills](../src/game/combat.js#L264-L369) have separate consequences such as loot, Slayer and respawns. | Preserve the fight, not just its average kills per hour. A kill on the same boundary as an enemy swing, a potion running out, or the last piece of food can change the whole run. |
| Closed-game progression | [`continueGame()`](../src/game/loop.js#L89-L99) loads the slot and computes elapsed time from `lastTick`. [`simulateAsync()`](../src/game/engine.js#L775-L826) caps it, uses the same update on raw state in 0.5-second steps (with combat substeps no larger than 0.1 seconds), and yields in slices to keep the browser responsive. [`catchUp()`](../src/game/loop.js#L40-L55) runs selected follow-up checks and saves the result. Nothing runs in the browser while it's closed. | Retain actual closed-client progression and the “what happened while I was away?” summary. Replace browser batching with bounded server transactions, not simplified fixed payouts. |

## Parity-sensitive behavior

These are things to characterize, not automatically fix during the first build.

- **Two clocks mixed together.** Buffs and actions consume simulated `dt`, while [weather](../src/game/engine.js#L611-L620), [festival windows](../src/game/festivals.js#L22-L53) and [pet feeding/gifts](../src/game/companions.js#L163-L198) consult the real wall clock. Catch-up advances counters without advancing `Date.now()` through the missed interval. For example, a festival bonus can reflect the time of return rather than when a simulated action finished.
- **“Idle” doesn't mean all rules can skip ahead.** The [idle shortcut](../src/game/engine.js#L803-L814) checks activity, HP, crops, buffs and a subset of [passive systems](../src/game/systems.js#L721-L730). It does not check [companion training at home](../src/game/home.js#L128-L148) or [pet bonding](../src/game/companions.js#L188-L198), even though the update advances them. Under those conditions, catch-up can end after one step while there is still time-dependent work. This is distinct from [room production](../src/game/home.js#L89-L108), which is calculated from timestamps on collection.
- **Some rules intentionally run only live, or only on return.** [Routines](../src/game/routines.js#L124-L150) run on the secondary browser interval, not during catch-up. New minute-based omen rolls are gated on the document being visible, while an [existing omen advances](../src/game/omens.js#L82-L90) with the simulation. Achievements, journal checks and some unlocks are checked once after catch-up. Keep that division for parity.
- **The original cache and save flow are browser optimizations.** [`mod()`](../src/game/engine.js#L559-L609) caches totals for an update, while the separate source breakdown doesn't enumerate every modifier used by `modNow()`. Catch-up [mutates the raw state and folds UI events into a tracker](../src/game/engine.js#L236-L252), then copies the result back into reactive state. The port can avoid the reactive swap and store separate database tables, but compare effective totals and the displayed breakdown before calling a different calculation equivalent.

## The Rust design

### One rules crate, two adapters

Add `remake/engine/` when implementing the engine. Keep it free of GPUI, database APIs, global timers and network calls. Start with modules for character progression, items/equipment, activities and combat, and a small simulation coordinator. Keep state and transition logic together; don't introduce an ECS, general-purpose event bus, or scripting engine to model one hero's idle RPG.

- **Engine:** Take character state, versioned definitions, explicit times and a server-supplied random source. Resolve typed commands and advance the character to a requested horizon within a work budget. Produce state changes, outcome events and a stop or continuation reason. The same inputs and random stream should produce the same result regardless of how the work is split.
- **SpacetimeDB:** Resolve ownership, server time and the character's saved cursor. Run the rules and commit the cursor, consumed inputs, loot, XP and report together. In 2.19.0 reducers get a server `timestamp` and failures roll back the current transaction. Keep gameplay state and random state server-side. A retry of the *same request* must not execute twice; a deliberate second click can still toggle an action off when that's what Aetheria does.
- **GPUI:** Send intent and render committed state. Interpolate progress bars and attack animations from server timing, but never invent loot, mutate authoritative inventory, or send elapsed play time as a reward claim. The “while away” report is a view of gains already applied, not a claim button that pays them again.

The adapter must serialize commands and due effects, and characterize cases near a tick before deciding which action wins a race. A reducer error rolls back that transaction. Store current state and bounded summaries; don't make every swing an ever-growing event-store row.

### Advance to the next thing that can change the outcome

**Proposed optimization:** Use integer time units and a persisted cursor so the engine can advance without waiting between events. Jump to the next relevant deadline only when that produces the same result as the original updates. Start parity with the original live and catch-up semantics (including 0.5-second catch-up steps and combat substeps of at most 0.1 seconds); a deadline-driven internal loop is not permission to move a reward or change how a timer boundary resolves.

**After parity:** Consider crediting work up to a deadline at the previous rate, then resolving due outcomes and applying any new rate. That differs from the browser recalculating duration against elapsed seconds; it can change when an action completes or whether a payout sees a buff. Leave this change out of baseline tests.

For coincident combat events, capture Aetheria's ordering instead of adding new tie-breakers. Ordinary PvE resolves status damage and resulting defeat before normal attacks, then hero, companions and enemy; special encounters may end the step earlier. Capture ordering at the old game's tick boundaries as well as same-time events. A checkpoint must not mark a timestamp settled while it still has unresolved events.

Client refresh, reducer scheduling and simulation deadlines are separate. GPUI can draw a smooth timer between authoritative results. A scheduled reducer can wake late without moving the original deadline (subject to the offline policy). Don't inherit Aetheria's 100 ms browser interval as a universal tick. If a specific encounter needs a fixed step for its mechanics, keep it local to that encounter and anchor it to its saved clock so batch boundaries don't change the result.

Only batch work if it produces the same result as processing the individual boundaries. An hour of cooking is not `actions × average output`: burns spend ingredients, mastery can change the next attempt, and gaining XP can unlock a queue entry.

### Catch-up runs as fast as the work allows

The simulation clock jumps forward; the server never sleeps between simulated events. Use the same engine in a headless catch-up runner, with two ways to advance:

| Path | When it applies | How it advances |
| --- | --- | --- |
| **Exact batch** | The rules for a stretch are stable and no per-attempt outcome can change what happens next. | Count completions or accrue passive production in one calculation. Stop at the earliest relevant change: e.g. enough XP for a level, new mastery, inputs running out, a buff expiring, a store filling, or another activity reaching a deadline on the same inventory. Preserve fractional progress for the next stretch. |
| **Resolve due events** | An outcome can affect the next result, as in combat, or the engine can't prove the batch is equivalent. | Jump to each relevant attack, expiry, completion or other transition and resolve it in order. Keep the same roll sequence for gameplay-affecting randomness. Don't replace a fight with average damage or award `chance × attempts` rare drops. |

For example, one week is 6,048,000 intervals at 100 ms. A three-second action with a stable rate would have 201,600 completion opportunities in that week, or 9,600 under an eight-hour allowance, before accounting for resources or rule changes. A stable batch can reduce that further; variable fights still cost work per meaningful event. These are operation counts, not speed benchmarks. The [original cap](../src/game/engine.js#L670-L672) starts from eight hours before bonuses and difficulty, but how much time we credit is a **game design decision**, not a replacement for fast catch-up.

Open the client shell immediately. Settle the affected character server-side in bounded transactions, accumulating one recap instead of sending every swing and item gain individually. If settlement needs more than one transaction, show its progress and hold commands that depend on the unsettled state. Commit each checkpoint and continue toward the **same** cutoff, including on reconnect. Don't skip unresolved time, grant more time by reconnecting, or run periodic reducers just to keep idle characters' clocks moving.

Performance targets should come from release-mode measurements through the actual SpacetimeDB module. Measure capped and seven-day absences for steady gathering, shared inventory with concurrent jobs, and combat dominated by resources and status effects. Track time to first usable UI, time until the character can act, and worst transaction cost separately. Check each optimized batch against ordinary event resolution with the same inputs and random stream.

### Make the offline rules player-facing

1. **Preserve closed-client progression against local SpacetimeDB.** Settle from a saved timestamp on return; an already-running local database does not require a continuously running fight or change the cap. No remote server or database-free gameplay mode is required. See [local deployment](parity/README.md#local-deployment).
2. **Match the original cap and wall-clock/elapsed-time split.** Determine the credited time from the original cap at settlement start; don't recalculate the allowance per transaction. Retain the original distinction between live, simulated and return-only rules. Compare award and stop behavior across caps and skipped time, not just total durations.
3. **Match the recap's contents and timing.** The browser has activity/time/setting conditions for showing the recap and runs some follow-up checks once on return. Closing the report isn't a second claim.
4. **After parity:** Consider using the simulated event's timestamp for calendar windows and explicit first-eligible-time cutoffs. Those are gameplay policy choices, not optimization defaults. Keep proposals for new recap fields or offline routines out of the parity port.

#### Aetheria's actual cap progression

[`offlineCapHours()`](../src/game/engine.js#L670-L672) is `(8 + 2 × bedroom level + offline bonuses) × difficulty multiplier`, floored at zero, or zero while the Sleepless trial is active. With no bonuses, the [difficulty table](../src/game/data/character.js#L11-L17) gives **8h on Easy/Normal, 6h on Hard and 4h on Legend**. The multiplier applies to the upgrades too.

| Source | Hours before difficulty |
| --- | ---: |
| Base and [level-4 Bedroom](../src/game/data/progression.js#L248-L249) | 16 |
| [Frostborn](../src/game/data/races.js#L29-L33) and maxed Dreamer / Cold Patience ([talents](../src/game/data/character.js#L130-L181)) | +9 |
| [Graceful set](../src/game/data/sets.js#L47-L51), [Sun Mask trophy](../src/game/data/home.js#L24-L25) and [completed Sleepless trial](../src/game/data/trials.js#L17) | +5 |
| Maxed [Long Dreams and Timeless](../src/game/data/aether.js#L46-L52), plus the [Sage's Patience oath](../src/game/data/aether.js#L63-L82) | +20 |
| Mage's [Chronomancer ascendancy](../src/game/data/aether.js#L166-L169) | +6 |
| Four distinct max-roll legendary Chronos gems, one per [open branch socket](../src/game/aetherTree.js#L155-L201): `1.5 × 1.7` from the [affix](../src/game/data/aether.js#L89-L95) and `+3` from the [unique effect](../src/game/data/aether.js#L96-L104) per gem | +22.2 |
| **Maximum from finite bonuses, before crown ranks** | **78.2** |

**There is no coded maximum rank or offline ceiling.** The [Time branch's Eternal Hour crown](../src/game/data/aether.js#L55-L61) adds **0.5h per rank** before difficulty. The [purchase rule](../src/game/aetherTree.js#L105-L115) requires the branch to be unlocked and charges more shards each rank, but has no rank limit. On an optimized Normal build, rank 180 gives `78.2 + 180 × 0.5 = 168.2h` (7 days, 12 minutes). That is a theoretical build with the best rolls in all four sockets, not a typical endgame result; the crown ranks alone cost 168,300 shards, excluding other upgrades.

**After parity only:** A capped alternative would start at **8h**, unlock **16–24h** through ordinary early progression, **48h** by midgame and **72h** for a developed character, with **168h** as a possible explicit vacation milestone. This remains a proposal. The parity game keeps Aetheria's existing upgrade paths and uncapped crown ranks; benchmark long absences without using a benchmark horizon as a gameplay cap.

### Slayer XP for lodge hunts

**After parity only:** The true remake should award Slayer XP for both wanted bounties and roaming beasts. The [parity contract](parity/hunting-lodge.md) keeps the [browser game's](game/combat.md#slayer-and-the-hunting-lodge) bounty victory XP and zero roaming-beast Slayer XP. Keep this progression separate from ordinary combat XP and Slayer points.

Keep the bounty's XP on completion. For the roamer, award XP at its existing health milestones and on the final defeat, not on every hit or every attempt. This gives partial progress a payoff even if the fight takes multiple attempts. Commit each milestone's XP with its reward and the week's progress, so retrying or catching up cannot pay it again.

Tracking before the fight is a separate phase: in Aetheria it has no Slayer XP reward of its own, even when a tracking kill also earns XP from a regular task. Whether tracking itself should grant XP in the remake, and how much XP each fight milestone should pay, remain design decisions.

## Build order: engine to opening region

Implementation is on hold until explicitly authorized. The order below follows dependencies and the original player flow, not separate slices to deliver or approval gates. Once authorized, keep building and verifying the actual game until full parity. Tests belong alongside the production rules.

1. **Start where the player starts.** Build the production title screen, slots, creator, initial character state and welcome flow. Use the [new-game contract](parity/new-game.md) to drive the required Rust rules and local persistence. The first connected activity is tutorial mining.
2. **Follow the original onboarding.** Add smelting, the inventory screen and opening-region combat in the order the original introduces them. Extend the skill, item and combat rules as each player action needs them, keeping exact costs, XP and reward timing.
3. **Verify save and return on that same path.** As soon as activities exist, cover save/reopen and closed-client progress for those activities, including resource shortages and the recap. Use the original's time semantics and verify that repeats can't pay an outcome twice.
4. **Extend to the rest of the baseline.** Continue through tutorial and progression into the wider systems. Verify their dependencies, clocks and payouts as they become reachable. Having a later feature documented, such as the Hunting Lodge, doesn't make it a starting milestone.

The existing [offline tests](../tests/save.test.js#L81-L114), [speed tests](../tests/speed.test.js#L33-L68), [combat tests](../tests/combat.test.js) and [old-save fixtures](../tests/oldSaves.test.js) are useful behavior references. The high-value new checks are one-shot vs. interrupted catch-up equivalence, expiry and same-time ordering, offline cap across reconnects, and a real opening-region playthrough. No browser engine or new Rust engine was run for this source review.
