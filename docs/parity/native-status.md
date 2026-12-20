# Native implementation status

[Parity plan](README.md) · [Windows setup](../../remake/README.md) · [Opening contract](new-game.md) · [Verification runner](development-runner.md)

The GPUI client runs against a local SpacetimeDB module. **Full one-for-one UI and gameplay parity is not complete.** This page separates what can be played from what was actually compared. Having a definition in the catalog or a matching route name is not parity.

| System | Implemented | Still missing or not compared |
| --- | --- | --- |
| Entry, creator and slots | Four slots; full creator inputs; native Continue/Load; typed delete confirmation; manual/pre-overwrite recovery; shared fonts and light/dark/system theme controls. | Browser language selector and translations, complete transitions/appearance UX, scheduled backups and recovery messaging, native file export and re-import. Browser-save migration is excluded by design. |
| Saving and time away | Private native saves, one active writer, server-owned time, catch-up and non-claimable recap. Mining matches selected 5-second and 60-second browser checkpoints. | Full recap, notifications, backup schedules, and all concurrent/calendar cases. Settlement still runs in a single database transaction. |
| Hero, skills and bag | Fourteen base noncombat skills, XP, mastery, prestige, equipment sets, skill actions, queue, crop plots, supplies and containers. Hero Overview/Attributes/Talents tabs; grouped navigation and a narrow layout. | Advanced farm, fishing and thieving systems, full item grid interactions, visual world art, and the complete modifier/drop stack. |
| Tavern and shop | Hiring board, staff assignments/wages/growth, mixed expeditions with recall/repeat, daily orders, drinks and patrons; ten playable tables; shop shelves, seeded market, locked stock and bulk sales. | All random draw sequences, festival guests, exact prices and rewards across stacked modifiers, full controls and animation comparison. Four worker/hero stock checkpoints are compared directly. |
| Pets, house and church | Eggs, pet care/gifts/bonuses; rooms, trophies, stored work and resting company; daily offerings, blessings, holy water, prayers and Grace. | Festival/omen pet sources, full page interactions and modifier/event comparisons. The browser's idle pet-bond shortcut is retained and tested. |
| Combat and progression | Ordinary encounters, world bosses and dungeons, skills/supplies and ability bars, tactics and loadouts, regular hires and story companions, Slayer offers/perks and Tower checkpoints, quests, mainline Journal/Crown and a subset of achievements. | Close combat trace comparison, remaining boss tactics, Tower rivals, hunt/omen/weekly/festival encounters, complete quest and achievements coverage, ascension and trial systems. |
| Other routed screens | Compendium creature studies, item pages, masterworks and mythic collection; basic statistics and settings with manual save/back-to-title. | Guilds, forge, omens, festivals, weekly, routines and ascension need full native implementation; the Compendium Legends tab, detailed statistics, settings, maps, journal memories and audio/accessibility still need work. |

The original browser gameplay is unchanged (the native exporter shares its existing name syllables and content definitions). `npm run parity` checks the **browser** reference. Native tests consume selected reference checkpoints; they do not implement all 41 scenario adapters.

## Verified on Windows

- Windows UI Automation drove the native client from New Game through the creator and Welcome, started Copper rock, verified the first ore in Inventory, then used Save and return to title → Continue. The inventory capture showed one copper ore, the original 25 shrimp and six potato seeds, and the starter equipment still equipped.
- The local database integration test created a hero, left mining running while closed, reopened after the catch-up threshold, and checked that an immediate second reopen did not pay again. It also verified identity isolation, rejection of writes from the old connection, stale overwrite rejection, and restoration of the overwritten hero.
- The engine compares browser checkpoints for the profile, mining reopen timing, denied-versus-toggle start, and a queue that skips a newly unavailable recipe. These compare the relevant state fields; they do not establish native event or notification parity.
- The town engine tests additionally compare the three worker/hero ingredient races and the worker-produced ingredient case against the saved browser baseline. They check a dated market/order capture, table payouts, reopen behavior, and stock-safe purchases. Separate engine tests cover egg timing, blessings, house caps, Slayer task completion, Tower guardian rewards, loadouts and Crown cooldowns.
- `scripts/check-native-ui.ps1` drove the native window against a disposable database: it created an Artisan, mined copper, opened the Items and Masterworks tabs, bought a seed, made a Morris move and verified it persisted after returning to the title, rolled dice, opened Pets, Housing and Church, and switched to the light theme. This was a flow check rather than a screenshot diff or accessibility audit.

## Runtime boundaries

- `engine/` resolves commands and simulates progress without GPUI, network calls, or a database. The module supplies time and random draws. Weather uses the return-time wall clock during catch-up, like the browser; a configured fixed UTC offset substitutes for browser timezone detection.
- The database commits a character and its simulation cursor together. A foreground reducer that fails cannot commit a partial result. Reopening a slot replaces the previous active writer; the server rejects commands from the old connection instead of letting it overwrite the replacement.
- GPUI sends intent and renders committed snapshots. It never computes or claims elapsed time. The module currently catches up in one transaction. Measure and split that work before relying on longer or heavily concurrent endgame sessions.
