# Behavior coverage and evidence register

[Parity plan](README.md) · [Source/output inventory](content.md) · [Executable reference cases](development-runner.md)

Parity is against the **set of reachable states and transitions**, not one “golden playthrough.” The original player order tells us where to begin building, not which branches we may omit. Use individual states and command sequences that can be combined, resumed and run out of order where the original allows it.

## State coverage method

For a transition, write down its input/state partition, gate/precedence, ordered post-state, resource deltas, timer changes, notification/UI effects and repeat behavior. A denied action can still carry a warning or other side effect; do not record “unchanged” without saying what remains unchanged. Mark invalid combinations and why unreachable instead of silently dropping them. Treat two distinct selected commands separately from replaying the *same* request.

| Axis | Include as applicable |
| --- | --- |
| Lifecycle and inputs | Missing/locked/available/active/paused/terminal/claimed, exact threshold−1/at/+1, valid/invalid/stale ID, first vs. repeat, cancel/stop vs. natural completion. |
| Time | Live step, absent settlement, post-return checks, exact expiry and just before/after, UTC/local window use, fractional remainder, budget checkpoint and retry. Record clock domain and inputs. |
| Random branches | Controlled draw immediately below/at/above threshold where meaningful, every outcome class, independently ordered rolls, cap/fallback, and probability-weight validation. Don't infer an odds table from a screenshot or a short sample. |
| Resource contention | No stock/last unit/adequate stock, same vs. different resource, input/output of another action in this tick, user versus automated selection, allowed concurrent jobs vs. mutually exclusive party/assignment. |
| Persistence | Fresh state, resumed state with partial progress, older applicable save shapes, week/life transition, duplicate/replayed claim, failed save/restore and cancel where offered. Use isolated synthetic saves. |
| Presentation | Actual view/subpanel, guard labels, no-op feedback, modal/cancel/focus, width/theme and legibility, audio/cue and notification, device vs. slot persistence. The rule contract decides game outcomes independent of the rendering. |

Cover each documented branch and interaction a feature actually has. Use pairwise or targeted higher-order cases for independent dimensions; explicitly exercise combinations where branches share clocks/resources or reorder effects. Don't multiply unrelated knobs just to inflate test counts. Existing tests are supporting evidence; a missing capture isn't necessarily a missing rule, and a linked test isn't proof that the linked branch is covered.

## Register

| ID and surface | Source authority | Contract and evidence state | Unfinished verification/detail |
| --- | --- | --- | --- |
| `ENTRY` Title, creator, welcome, guide | [Title](../../src/components/TitleScreen.vue), [creator](../../src/components/CharacterCreation.vue), [tutorial](../../src/game/tutorial.js) | [Entry](new-game.md): clean first-run observed; isolated opening calculations checked. | Alternate role/flags/slot/overwrites through actual UI; guide and save/restore after first ore. |
| `CLOCK` Lifecycle, persistence, time | [Engine](../../src/game/engine.js), [loop](../../src/game/loop.js), [recap](../../src/components/OfflineSummary.vue), [backups](../../src/game/backup.js) | [Runtime](runtime.md) and [runner](development-runner.md): resume/recap/cap cutoffs, Monday live vs. return, real session entry, simulated storage refusal, recovery swap and backup rotation. Browser character import is excluded. | Browser tab handoff, more clock/window variants and the native recovery interface. |
| `ACT` Hero, items, skills, economy | [Inventory](../../src/game/inventory.js), [skilling](../../src/game/skilling.js), [farm](../../src/game/farm.js), [techniques](../../src/game/techniques.js), [thieving](../../src/game/thief.js) | [Activity rules](activities.md): state, progress and consumption/reward branches traced. The [stacked-smithing scenario](baselines/behavior.json) compares native and browser timing, input retention, doubled output, XP, mastery and momentum expiry. | Per-action/effect catalog comparison, complex producer-chain ties/end conditions, individual container RNG outcomes and season/yard transitions. |
| `FIGHT` Combat, styles, abilities, rolls | [Combat](../../src/game/combat.js), [fighting](../../src/game/fighting.js), [weekly](../../src/game/weekly.js), [Tower data](../../src/game/data/tower.js) | [Encounter rules](encounters.md) and [boss mechanics](boss-mechanics.md): kind dispatch, per-ID move/trait bindings, charged transitions and six weekly controllers documented. | Controlled comparisons for variant outcome rolls, status kill vs. reaction/companion and weekly timing; not every encounter variant is runtime-captured. |
| `HUNT` Slayer and Lodge | [Slayer](../../src/game/slayer.js), [hunt](../../src/game/hunt.js) | [Regular Slayer](encounters.md#encounter-dispatch-and-payouts) and [Hunting Lodge](hunting-lodge.md): separate stage payouts traced; controlled tracking overlap and direct/DoT lethal paths checked. | Expired poster in flight, other tier crossings, post-return craft payment UI and modifiers. |
| `PROG` Story, quests, tasks, collections, lives | [Progress](../../src/game/progress.js), [journal](../../src/game/journal.js), [Crown](../../src/game/crown.js), [ascension](../../src/game/ascension.js), [Aether tree](../../src/game/aetherTree.js) | [Progression rules](progression-systems.md) and [predicate catalog](progression-catalog.md): per-ID quest records and chapter/achievement predicates. Native checks compare selected quest, rebirth and legacy modifier outcomes. | Compare extended retention across multiple lives and exercise the remaining authored predicates at their boundaries. |
| `WORLD` Weather, realm, events | [Weather](../../src/game/data/weather.js), [realm](../../src/game/realm.js), [omens](../../src/game/omens.js), [festivals](../../src/game/festivals.js) | [World rules](progression-systems.md#weather-omens-and-festivals): branch and clock semantics traced. | All event-specific outcomes/currency and legacy window edges, DST/week transitions and overlap ownership in runtime. |
| `TOWN` Staff, trips, games, guilds, home, church and pets | [Systems](../../src/game/systems.js), [guilds](../../src/game/guilds.js), [tavern games](../../src/game/tavernGames.js), [companions](../../src/game/companions.js) | [Town rules](town-systems.md): background/claim/economy branches traced. | Formalized per-enigma and per-table state spaces, expedition trade/event details, all challenge/job/care variants and exact threshold fixtures. |
| `UI` Layout, input and presentation | [Router](../../src/router.js), [shell](../../src/App.vue), [screens](../../src/views/), [themes](../../src/styles/main.css) | [Interface](interface.md) and [screen transitions](screen-transitions.md): route-local state and control ownership. [Later-screen audit](later-ui-audit.md): 47 original captures across all routes and selected alternate modes/states; representative key/focus paths and live mixer output checked. | Remaining branch/viewport and widget cases, screen readers, background/OS audio paths, native comparison and decisions about browser-only behaviors. |
| `DATA` Definitions and assets | [57 data modules](../../src/game/data/), [icon paths](../../src/game/icons.json), [locales](../../src/i18n/locales/) | [Content contract](content.md): evaluated inventory and canonical-vs-derived ownership. | Complete normalized import manifest/schema, field-by-field and ID-by-ID comparison, per-asset provenance for native packaging. |

No row is exhaustively verified on native. Stage statuses track documentation and evidence, not implementation. The decisions to use local single-player SpacetimeDB and build to complete parity without intermediate approvals are already settled.

## Controlled branch evidence

Re-ran the original suites: **681 passed in 91 suites**. The following were checked directly in a separate Node process using the original rule methods, not by navigating the UI. Each branch starts with a fresh default Warrior/Human/Normal/Wanderer, uses no real save storage, turns weather/festival effects off, and fixes random draws at `.99` **after** character setup. These are evidence for specific differences, not a sequence that all heroes are expected to follow.

| Transition partition | Setup and calls | Observed result |
| --- | --- | --- |
| Unavailable vs. identical selection | Start `mining/copper_ore`; select `mining/iron_ore` on level 1, then select copper again. | Iron does not replace the activity. Second deliberate copper selection stops it. |
| Delivery loses readiness vs. repeat payout | Accept `first_steps`, add ten copper and ten tin, remove one tin; try turn-in, restore the tin, turn in twice. | Ineligible turn-in leaves copper and gold intact. Successful turn-in consumes both stacks, pays exactly 400 Mining XP without difficulty scaling, one bag sword and 150 gold; second call refused. |
| Worker and hero compete over last recipe input | One common level-1 smithing worker due to finish `bronze_bar` and hero also due to finish it. Two tin, either one or two copper, auto-chain disabled. Advance `G.update(.1)`. | With one copper, worker gets the only bar and hero stops. With two, both produce a bar and the hero remains on the recipe. Both cases recorded exactly one worker completion. |
| Earned time vs. no allowance | Start copper, simulate six seconds with active Sleepless off/on. | Ordinary run credits six seconds and awards two ore; Sleepless credits zero, marks capped and awards no ore. Both retain the selected activity. This checks engine settlement, not the UI's resume threshold. |
| Tracking vs. overlapping regular Slayer | Put a one-star Chicken poster at 9/10 tracks and resolve a normal Chicken kill. Compare no task to separate matching Standard task at 10 kills remaining. | Both reveal the lair. No task gets `0` Slayer XP; matching task gets `1.3824` Slayer XP and decrements to 9. Both get zero Slayer points from the kill. |
| Direct vs. damage-over-time lethal roamer | Roamer found, 1 HP and two reward tiers already paid. In separate sessions resolve a lethal ordinary hit with one max hit and assured accuracy, or a due Bleed pulse in `updateCombat(.1)`. | Direct hit pays third tier + kill: 600 points, five gem chests, one shard. Bleed pays kill only: 400 points, three chests, one shard. Both mark slain and give zero Slayer XP. Do not merge those dispatch paths in the parity specification. |

## Detailed contract checks

The [read-only report](../../scripts/report-parity.mjs) ran in all three modes against the pinned checkout: `progression` (32 quests, 170 achievements, 49 chapters), `bosses` (7 world, 6 dungeon, 7 Echo, 6 weekly), `ui` (26 routed views plus shell/title/creator, 118 Vue files and 6,271 template elements). The evaluated achievement, chapter, world boss, dungeon boss and weekly boss IDs were also checked against the written rows and rule families. These are inventory checks, not runtime assertions. Quest relationships and mechanic references are checked by the report; the visible rules are specified in their linked contracts above.

Controlled checks with the original engine, using a fresh Normal Warrior for each partition:

| Surface | Inputs and observed output |
| --- | --- |
| Quests | Accept Goblin Trouble at 15 past kills: displayed 0; current 29 is not ready, 30 is ready. Accept Tower Climber at best 25: ready immediately. |
| Achievements | `goldEarned=900` and skill XP for level 5: `total_50` and then `gold_1000` stamp in one scan; another scan adds no gold. `quests_21` false with the first 21 marked done and true with all 32. |
| Chapters | With one lifetime Necromancer kill, 149 Ruins kills doesn't qualify for Queen of Bones; 150 stamps unread. With controlled festival reader, Spring II false at Spring 799, true at Spring 800, false at Summer 800. |
| Charge / phases | Echo Goblin King and base share Slam; only base returns `evasive, stuns`. At 400 max HP and 101 current, Mend heals to 121 with 9 credited and stays at 101 with 10. A due Slam leaves later Mend timer unchanged. Checking phase at exactly 25% advances to Desperate; healing to 75% doesn't reverse it. |
| Weekly | Hardened Colossus takes 3 from 20 melee; a one-HP thrall intercepts all 20. Hydra with 101 recent heals 20 and clears recent without erasing progress. Leviathan reflection at 3 hero HP from 20 credited ends the fight before slain flag despite shared HP becoming zero. |

Original headless Edge at 1440×900, disposable profile and a new synthetic hero (state seeded through the original API, then controls exercised in the rendered Vue app):

| Screen | Observed |
| --- | --- |
| Quests | Clicked Accept on First Steps. Complete disabled initially, enabled at 10 copper + 10 tin, disabled again after removing tin. Restored stock and clicked Complete: both stacks spent, +150 gold, thanks visible and done card removed by Open filter. |
| Inventory | Navigated to unowned Bronze Helm via Item query: dossier visible, no Equip. Giving a helm made Equip visible; losing last helm cleared selection. |
| Achievements | 170 cards, no card buttons. Stamping a late achievement moved it above locked cards. This verifies presentation, not how that stamp is earned. |

`npm test -- --reporter=dot` passed all 681 original tests in 91 suites after the review. These checks exercise selected transitions, not all rendered layouts, browser/platform affordances or the future native game.
