# Combat and hunting

[Game reference](README.md) · [Hero stats and equipment](hero-and-economy.md) · [World and events](progression.md)

## From map to encounter

`/combat` shows the world map, and `/combat/:region` shows that region's encounters. [World definitions](../../src/game/data/world.js) map areas, routes, bosses and dungeons to places; [combat definitions](../../src/game/data/combat.js) supply the base monsters, encounter rules, spells and stances. A recommended level is not necessarily a lock. Quests, Slayer levels and special encounter requirements do gate particular fights.

[`startCombat(kind, target, opts)`](../../src/game/combat.js#L140-L180) checks the attack setup and the selected encounter's requirements before replacing the current activity. It sets up HP, attack and respawn timers, party and encounter state. Ordinary area kills omit the hired combat party; special encounters can bring the company and charge it when the fight starts. The arena, creature cards and threat indicators are views of that state, not the rules that decide the fight.

| Combat lever | What actually changes |
| --- | --- |
| Style and stance | Melee, ranged and magic use different equipment, rolls and XP distributions. Stances change calculations, attack behavior and trained skills. Magic validates its spell and rune supply; ranged validates ammunition. Saving ammo or runes is a chance, not an exemption from having them available. |
| Stats and timing | [Player and monster roll calculations](../../src/game/combat.js#L30-L107) combine skill levels, stance, gear, enchants and modifiers. Weapons and speed effects determine swing timing. An attack roll is compared with a defense roll; this is not a fixed hit chance for a given monster ID. |
| Abilities and tactics | [Fighting rules](../../src/game/fighting.js) handle abilities, energy, cooldowns, effects, combat tracking and tactics (including retreat when food is unavailable). A creature charging a move explicitly opens a reaction opportunity; interrupts and statuses can change which side acts and when. [Ability and creature tuning](../../src/game/data/fighting.js) is separate from base combat definitions. |
| Consumables and recovery | `autoEat` uses selected food according to health settings and remaining stock. `autoDrink` can sustain a selected potion; prayer consumes bones on its own timer. HP recovery differs in and out of combat. [Inventory](../../src/game/inventory.js), [prayer](../../src/game/systems.js) and the [engine tick](engine.md#one-foreground-activity-several-ongoing-systems) own those effects. |
| Companions | [Company runtime](../../src/game/company.js) advances hired allies and their attacks/support in eligible fights. The company is different from the active pet and the workers on the tavern board. See [companions and town](town.md#three-different-kinds-of-helper). |

## What happens during a fight

[`updateCombat`](../../src/game/combat.js#L182-L262) handles a pending respawn first, then encounter-specific early exits (such as a weekly attempt ending), damaging statuses and ability clocks. It checks falls or retreat before the normal attack sequence, applies boss moves and opportunities to react, then handles hero, company and monster turns. Stuns can pause a swing clock, slows change its rate, and an encounter can end before the other side takes a turn.

- **Damage is not a kill.** [`styleXp`](../../src/game/fighting.js#L56-L63) grants combat XP according to style and actual damage, with a separate magic casting award in applicable cases. [`killMonster`](../../src/game/combat.js#L264-L369) advances kill counts, streaks, region effects, bestiary/loot and task hooks. Many special encounter kinds dispatch to their own reward handlers.
- **Drops and currencies follow encounter rules.** A drop can be an independent roll with a quantity range, adjusted by effects such as loot bonuses, thematically appropriate omens or regional threat. There are separate hooks for rare finds, pets, task completions, first-time kills and clear rewards. A dungeon chest is not an ordinary monster drop.
- **Death is a transition.** [`die`](../../src/game/combat.js#L372-L406) handles statistics, Deathless trial failure, party/streak effects, health reset, relevant gold loss and the reason the attempt ended. Weekly, festival, guild and lodge cases differ from ordinary death; don't infer all penalties from the difficulty alone.

## Encounter matrix

| Encounter | Where it is offered | Progress and payout |
| --- | --- | --- |
| Region creatures | [World/region screens](../../src/views/RegionView.vue) and [combat catalog](../../src/game/data/combat.js) | Repeated fights with respawn. Weaknesses, traits, events, threat and elite or Superior status can change rolls. Area kills can advance quests, Slayer, posters, records and threat cleanup. |
| World bosses | [World map](../../src/views/WorldView.vue), boss entries in the combat catalog | Individual prerequisites, phases, charged moves, drops and respawn delays. Kills can unlock journal chapters, pet rolls and housing trophies. [Boss lines](../../src/game/data/bossLines.js) control presentation, not damage. |
| Dungeons | Region-to-dungeon links in [world data](../../src/game/data/world.js) | The encounter tracks room and clear count. Defeating one creature is one step; clearing the full run is the separate event that awards chest rolls and updates dungeon counters. |
| Endless Tower | [Tower screen](../../src/views/TowerView.vue), [Tower tuning](../../src/game/data/tower.js) | Starts at a checkpoint derived from the best floor, increases floor and difficulty, and pays Tower tokens. Guardian first clears have additional rewards. Tower best, weekly floor and clear history serve different purposes. |
| Weekly bosses | [Weekly view](../../src/views/WeeklyView.vue), [weekly data](../../src/game/data/weekly.js), [runtime](../../src/game/weekly.js) | Week selects the boss; combat level 30 unlocks the feature. First attempt fixes the week's scaling and health pool. Damage persists across attempts in that week; each attempt lasts at most five minutes, with enrage steps every 20 seconds and boss-specific mechanics. Milestones and weekly kill rewards have separate guards. The boss pool and its current health are local to this hero. |
| Echoes | [Echo definitions](../../src/game/data/echoes.js), [runtime](../../src/game/echoes.js) | Stronger versions of earlier bosses, opened by choosing a story ending in any life. The first defeat of each Echo goes into legacy and adds a lasting bonus. It is not the same milestone as defeating the original. |
| Lodge, guild or event fights | [Hunt lodge](../../src/game/hunt.js), [guild duels](../../src/game/guildMaster.js), [rivals](../../src/game/guildLeague.js), [omens](../../src/game/omens.js), [festivals](../../src/game/festivals.js) | Each is an encounter kind with its own permission, progress, failure and rewards. A duel, roaming beast and festival wraith are not variations of the same weekly-boss record. |

## Slayer and the hunting lodge

[`slayer.js`](../../src/game/slayer.js) keeps one regular hunting task, usually chosen from easy, standard and hard offers. The offer pool depends on unlocked areas, hero combat level, Slayer level and blocked creature IDs. Matching kills give Slayer XP and decrement the remaining count; completion gives additional XP, gold and points, with streak bonuses and occasional pet rolls. Points also fund rerolls, skips, permanent perks, blocked creatures and goods. A matching area fight can spawn a Superior and award sigils and extra XP. [Slayer data](../../src/game/data/slayer.js) defines perk costs and task tuning.

The [Hunting Lodge](../../src/views/SlayerView.vue) adds three independent tracks in `state.lodge` ([definitions](../../src/game/data/hunt.js)):

- **Wanted posters:** Hunt the posted creature's kind to uncover a named beast. The [tracking phase](../../src/game/hunt.js#L205-L218) advances the poster toward revealing the lair, but neither a track nor the discovery awards Slayer XP. Those area kills can still earn Slayer XP if they independently match an [active regular Slayer task](../../src/game/combat.js#L318-L324). Stars and traits affect the fight; the base monster and star rating determine the payout. [Defeating a bounty](../../src/game/hunt.js#L98-L127) grants gold, Slayer points and **Slayer XP**, plus a trophy for the first beast with that epithet. Expiration and retry timing are distinct from ordinary Slayer offers.
- **Roaming beast:** A weekly creature moves regions; tracking kills in its current region reveal it, without an extra Slayer XP award. Damage persists between fights. [Health milestones and the final kill](../../src/game/hunt.js#L179-L203) grant Slayer points and items, **but no Slayer XP** in the browser game. Ordinary combat XP is separate. This is not the dedicated weekly boss.
- **Craft tasks:** Earn XP in a chosen gathering or crafting skill rather than hunting. Progress begins from a task baseline. A periodic `tickCraft` check pays gold, points, skill XP and Slayer XP automatically once complete; a Superior task improves parts of the payout and adds a chest. Check [the running reward logic](../../src/game/hunt.js#L221-L275), not just the release note for the lodge.

The [Hunting Lodge parity contract](../parity/hunting-lodge.md) records the original triggers, payout formulas and cases to capture. [Roaming-beast Slayer XP](../remake-engine.md#slayer-xp-for-lodge-hunts) is a later remake idea, not part of the parity port.

Related tests: [combat](../../tests/combat.test.js), [stances](../../tests/stances.test.js), [abilities/fighting](../../tests/fighting.test.js), [tactics](../../tests/tactics.test.js), [creature moves](../../tests/creatureMoves.test.js), [boss mechanics](../../tests/mechs.test.js), [tower](../../tests/tower.test.js), [weekly](../../tests/weekly.test.js), [echoes](../../tests/echoes.test.js), [Slayer](../../tests/slayer.test.js) and [hunt](../../tests/hunt.test.js).
