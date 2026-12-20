# Quest, achievement and chapter predicates

[Transition rules](progression-systems.md) · [Coverage](coverage.md)

These are the rules for the pinned browser game. IDs are save keys, not labels. The [baseline report](../../scripts/report-parity.mjs) (`node scripts/report-parity.mjs progression`) emits all 32 exact quest records, and the ordered IDs, metadata and gold for all 170 achievements and 49 chapters. Use the report for exact item quantities, XP, gold, icons and localization keys rather than maintaining a second balance table. Use the rules below to implement the executable predicates; text and icons alone are not predicates.

## Quests

Read each report row as `all req.quests done AND all req.levels met → Accept → all obj ready → Complete`. The report retains every objective, its type, quantity and source order, plus the full reward object. Empty prerequisites allow accepting immediately, not completing immediately. See [objective evaluation and payout](../../src/game/progress.js#L11-L57). Only inventory hand-ins consume the listed items. They read the bag **now**; earlier inventory is not snapshotted. `level`, `tower` and `reach` are absolute. `kill`, `stat` and `slayer` are deltas since acceptance; a kill uses `killsBy` by monster ID, not the lifetime Bestiary or total-kill statistic. Only the `stat` display floors negative progress to zero. Completion needs active status and every goal simultaneously; loss of inventory or a level reset can undo readiness. After payout the quest is done and the reward cannot repeat in this life.

| Quest IDs using non-obvious readers | Input to the objective |
| --- | --- |
| `guild_initiation` | `reach(guildRank)` = zero-based best guild rank (including former memberships) + 1; `stat(contracts)` = guild contracts **claimed** since accepting. |
| `angler_tales`, `full_house`, `superior_hunt` | Delta of `stats.fish`, `stats.patrons`, `stats.superiors` respectively; not current fish stacks, tavern orders or ordinary task kills. |
| `third_crop`, `the_fence` | Delta of `stats.bountiful` and sum of `thief.done` counts respectively; `third_crop` also reads absolute hybrids known. A failed heist doesn't increment the sum. |
| `tower_guardians`, `master_craftsman` | Absolute number of floor keys in `tower.cleared` and distinct recipe outputs with recorded grade ≥3 respectively. Repeating a beaten floor or the same masterwork output does not add another distinct key. |
| `slayer_initiate`, `tower_climber` | Delta of completed regular Slayer tasks vs. absolute `tower.best`. |

`reward.unlock` is content metadata. `completeQuest` doesn't assign a property at that path: `reqQuest` itself gates the area, boss or dungeon. `sea_terror` gates Kraken; `dragon_threat` gates Lair and Dragon Vault; `abyss_gates` gates Abyss; `dragon_slayer` gates Ancient Dragon; `void_herald` gates Void, Void Emperor and Void Sanctum; `heavens_fall` gates Celestial and Aether Sovereign. Quest points are a sum over done quest definitions, not a second wallet. Quest XP calls `addXp(skill, amount, false)` and is not skill-action XP multiplied by gathering bonuses. See [quest stat readers](../../src/game/data/progression.js#L17-L29), [encounter definitions](../../src/game/data/combat.js) and [encounter entry](../../src/game/combat.js#L143-L169).

## Achievements

`group:{n,...}` below expands to one ID `group_n` per threshold, with predicate `reader >= n`; special IDs are written literally. For ordering, configured gold and presentation, use the report and the [registry](../../src/game/data/progression.js#L109-L223). The ordered scan checks only unseen IDs, treats thrown checks as false, stamps before crediting `addGold`, then logs/emits. There is no claim action. Awarded gold increases `stats.goldEarned`, so an earlier award can make a later gold tier true **in the same scan**; a later award can't make the scan revisit an earlier row. On a live heartbeat achievement checks precede journal checks; a newly stamped chapter can affect a story achievement at the next scan. [Live and return calls](../../src/game/loop.js#L38-L73)

| ID or group(s) | Predicate reader and thresholds |
| --- | --- |
| `total`, `skill`, `hero`, `mastery` | `totalLevel`: 50/100/250/500/1000/1500; `maxSkillLevel`: 10/50/99; `heroLevel`: 10/25/50/100; `maxMastery`: 25/50/99. |
| `kills`, `gold`, `actions`, `harvest` | `stats.kills`: 10/100/1000/10000; **earned** `stats.goldEarned`: 1000/100000/1000000/10000000; `stats.actions`: 100/1000/10000/100000; `stats.harvests`: 10/100/1000. |
| `quests`, `quests_21` | Done quests: 1/5/10; `quests_21` requires **all 32 baseline quests** (`QUESTS.length`), not 21. |
| `tower`, `guardians`, `slayer`, `superiors` | `tower.best`: 10/50/100; keys of `tower.cleared`: 1/7; `slayer.completed`: 1/10/50; `stats.superiors`: 1/25. |
| `exp`, `orders`, `dungeon` | `stats.expeditions`: 1/25/100; `stats.orders`: 1/30/100; `stats.dungeons`: 1/50/250. These are counts, not “has a reward waiting.” |
| `hire_1`, `tavern_5`, `dice_100` | Workers array length ≥1; tavern level ≥5; `tavern.dice.played` ≥100. |
| `grace_max`, `favour_max`, `graceful_full` | Grace ≥7; `favourLevel()` ≥5; active `graceful` set has exactly four worn. |
| `prestige_1`, `prestige_5`, `ascend` | `totalPrestige()` ≥1/5; `ascension.count`: 1/5. |
| `first_death`, `burnt`, `rare_drop` | Corresponding `stats.deaths`, `stats.burnt`, `stats.rares` ≥1. |
| `full_gear`, `house_10` | Every value in equipment truthy (not tools); sum of room levels ≥10. |
| `boss_{id}` | `killsBy[id] >= 1` for each of `goblin_king`, `troll_lord`, `kraken`, `necromancer`, `ancient_dragon`, `void_emperor`, `aether_sovereign`. Echo and weekly kill identities do not substitute. |
| `pets`, `pets_all`, `petLevel`, `pet_soulbound` | Owned pet count: 1/5/10; every non-festival pet owned; max pet level: 10/20; max bond ≥100. |
| `weekly_1`, `weekly_all` | Distinct weekly boss IDs with a truthy `weekly.slain` entry (from the six-boss catalog) ≥1/6. |
| `forge_mythic`, `reforge`, `enchant` | `relicForge.forgedMythic` ≥1; `relicForge.reforged`: 25/100; maximum enchant level over enchant slots: 5/10. |
| `streak`, `dailies` | `daily.bestStreak`: 3/7/30; `daily.claimed`: 10/100. The best streak is not the current streak. |
| `beasts`, `beasts_all`, `hunted` | Bestiary `seen`: 10/25; `seen >= total`; known at `hunted` tier: 1/10. Use Bestiary knowledge, not `killsBy` keys. |
| `omens`, `omens_all`, `wishes`, `relic_mythic` | `omensSeen()`: 5/25/100; `omensSeenKinds() >= omenKinds()`; `wishCount()`: 1/10; `omens.relics.mythic` ≥1. No substitution of forge progress. |
| `set_full` | Some active set's worn count equals the piece count of that set. |
| `guild_join`, `guild_rank_3`, `guild_rank_5`, `guild_leader` | Current member **or** any `guilds.best` key; `bestGuildRank()` ≥3/5 **without** the quest reader's `+1`; any `guilds.led` key (former leader counts). |
| `guildSeals`, `grand_master` | `sealCount()` (keys): 1/3/6/12; at least six seals **and** current leadership **and** place 1 for the guild currently led. |
| `contracts`, `affairs`, `affairs_alone` | `stats.contracts`: 10/100; `stats.affairs`: 1/10/50; `stats.affairsAlone` ≥5. |
| `pages`, `masterworks` | Claimed Codex keys beginning `page:`: 1/10; distinct recorded grade ≥3 outputs: 1/25. |
| `patrons`, `guest_1`, `hybrids`, `bountiful`, `yard_full` | `stats.patrons`: 10/250; `stats.guests` ≥1; `hybridsKnown`: 1/4; `stats.bountiful`: 10/100; each of coop/hive/scarecrow/well ≥3. |
| `heists`, `royal_heist`, `jailed_1`, `fenced` | Sum of `thief.done` values: 1/25; `thief.done.royal_treasury` ≥1; `stats.jailed` ≥1; `stats.fenced` (value, not count): 10000/1000000. |
| `fish`, `deep_catch` | `stats.fish`: 100/5000; `codexHas('raw_anglerfish')`, not having one currently in the bag. |
| `festTrack`, `fest_champion`, `fairs`, `blooms`, `wraiths` | `stats.festTracks`: 1/4; **exactly** `stats.festBestPlace === 1`; `stats.fairsFull`: 1/12; `stats.blooms`: 25/250; `stats.wraiths`: 10/100. |
| `story_act1`…`story_act6` | Every chapter belonging to the respective act that isn't marked `ending` has been stamped unlocked. Reading isn't required. |
| `ending_queen`, `ending_sky`, `ending_king`, `all_endings` | Truthy corresponding key in `legacy.endings`; all three for `all_endings` (can span lives). |
| `all_echoes`, `all_trials` | `echoesBeaten()` ≥7; `trialsDone()` ≥4. |
| `myth_first`, `myth_legendary`, `myth_mythic`, `myth_all` | Found at least one mythic-system item; any catalog `myth === 'legendary'` found; any catalog `myth === 'mythic'` found; count found ≥ count of all item rows with a truthy `myth`. Use discoveries, not holdings. |
| `fest_stories` | All twelve festival chapters stamped unlocked, independent of the currently active season. |

The baseline is intentionally not a static `>= 1` shortcut for all named medals. See the concrete readers in [collection](../../src/game/collection.js), [Codex](../../src/game/codex.js), [pet/enchant state](../../src/game/meta.js), [guild ranks](../../src/game/guilds.js), [omens](../../src/game/omens.js), [mythics](../../src/game/mythics.js) and [ascension](../../src/game/ascension.js).

- `totalLevel` includes Hitpoints; `maxSkillLevel` **excludes** it. `heroLevel` uses the separate hero XP curve; `maxMastery` is over the saved action/crop mastery maps with a default floor of 1. [Skill and hero levels](../../src/game/engine.js#L477-L502) · [Mastery](../../src/game/engine.js#L699-L719)
- Bestiary readers count authored rows meeting a knowledge tier, not raw keys; `seen` and `hunted` use the [thresholds by creature kind](../../src/game/data/bestiary.js). Set completion normalizes gear variants to their base keys and counts each listed piece once. Ownership readers count known pet IDs and maximum values in saved care; an egg in incubation isn't ownership. [Set and knowledge readers](../../src/game/collection.js#L20-L83) · [Pet care values](../../src/game/companions.js#L133-L134)
- The masterwork reader counts IDs in the recipe-derived `CRAFTED` lists whose best **recorded** grade is ≥3. `recordItem` can update those grades when an item reaches the bag, not just on a hero recipe completion. Bestiary/Codex trophies, kill counters, and the achievement timestamps aren't interchangeable evidence of an item currently held. [Codex intake and mastery readers](../../src/game/codex.js#L29-L58)

## Journal chapters

`K(id)` is **positive** `bestiary.kills[id]`, not quest or this-life `killsBy`. `A(area)` sums those lifetime counts for the ordinary monsters authored in that area; a named boss doesn't substitute for that list. `Q(id)` is a done quest. Every listed condition is sufficient by itself unless joined by AND; display order is not a prerequisite chain. `checkJournal` checks Crown first, iterates unstamped chapters, catches invalid predicates as false and stamps the unlock. Quiet reload and the opening `awakening` skip announcements; neither changes eligibility. Reading later modifies only the read map. [Registry and area readers](../../src/game/data/journal.js#L43-L123) · [Journal dispatch](../../src/game/journal.js#L36-L75)

| Group | Exact IDs and conditions to stamp |
| --- | --- |
| Prologue | `awakening`: always; `crown_tale`: any saved quest done **or** at least one ascension. |
| Act 1 | `sky_watcher`: `omensSeen() > 0`; `kings_road`: `A(forest) > 0`; `night_path`: `K(warren_chief)`. |
| Act 2 | `iron_heart`: `A(caves) > 0`; `brins_secret`: Smithing ≥40; `living_mire`: `A(swamp) > 0`; `serpent_priestess`: `K(naga)`. |
| Act 3 | `tolling_bell`: `A(ruins) > 0`; `guild_ledger`: member or any guild reputation key; `empty_tomb`: `dungeonsBy.crypt > 0`; `eternal_servant`: `K(necromancer)`; `queen_of_bones`: `K(necromancer)` AND `A(ruins) >= 150`. |
| Act 4 | `northern_watch`: `A(peaks) > 0`; `still_village`: `A(peaks) >= 100`; `winter_queen`: `K(winter_queen)`; `cold_iron`: `K(winter_queen)` AND Smithing ≥60; `dragon_lair`: `A(lair) > 0`; `first_kings_dragon`: `K(bronze_wyrm)`; `ice_and_fire`: `K(winter_queen)` AND `K(bronze_wyrm)` AND `A(lair) >= 150`. |
| Act 5 | `uncrowned_king`: `Q(abyss_gates)`; `into_the_wound`: `A(abyss) > 0`; `the_maze`: `bestiary.kills.minotaur >= 50`; `what_they_were`: `K(demon)`; `the_ancient`: `K(ancient_dragon)`; `the_bottom`: `K(ancient_dragon)` AND `A(abyss) >= 200`; `two_crowns`: same as `the_bottom` AND `Q(void_herald)`. |
| Act 6 | `beyond_the_gate`: `A(void) > 0`; `the_warden`: `K(rift_warden)`; `the_emperor`: `K(void_emperor)`; `the_spire`: `A(celestial) > 0`; `the_sovereign`: `K(aether_sovereign)`; `the_crown_whole`: `crownWhole()`; `ending_queen`, `ending_sky`, `ending_king`: respective truthy `legacy.endings` keys. |
| Festivals | `fest_{spring,summer,harvest,winter}_{1,2,3}`: the **matching festival is active** and its current rank points ≥120/800/2000. Previous unlocks remain when the festival closes. A stored points total with no matching active event cannot unlock a new page. |

## Boundary and overlap checks

| Starting state → trigger | Expected result |
| --- | --- |
| 15 Goblins killed before accepting `goblin_trouble` → Accept; kill 14, then 1 | Starts at 0; after 14 not ready; after 15 new kills ready. Contrast `tower_climber`, already ready after accepting at Tower best 25. |
| `first_steps` ready → another system consumes one required ore → Complete | Not ready, no partial removal, no reward. Restore stock, complete once, then repeat: exactly one payout. |
| `goldEarned=900`, wallet irrelevant; total level reaches 50, achievements clear → scan | `total_50` pays 100; `gold_1000` sees the new total and can pay in that scan. |
| `tolling_bell` missing; 149 then 150 lifetime Ruins kills with Necromancer recorded | `queen_of_bones` is false at 149 and true at 150. The other eligible chapters can unlock during the same scan, with no opening/reading required. |
| Spring 799 → 800, or same 800 with only Summer active | Spring's second page is eligible at 800 only with Spring active. The inclusive boundary and event identity are independent. |

These scenarios target rule partitions. They do not replace the exact catalogs or imply every record was separately played through.
