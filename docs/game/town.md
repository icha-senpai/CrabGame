# Town, guilds and companions

[Game reference](README.md) · [Hero and economy](hero-and-economy.md) · [World progression](progression.md)

## Tavern and its economy

The [Tavern view](../../src/views/TavernView.vue) combines facilities that don't share one clock. Most of its persistent fields are initialized by `extraState()` in [systems.js](../../src/game/systems.js); [tavern data](../../src/game/data/tavern.js) defines tavern tiers, workers, expeditions and table games. The [church and Prayer data](../../src/game/data/extras.js) is a separate module.

| Facility | Inputs, progress and payout |
| --- | --- |
| Upgrade and hire | Upgrading the tavern spends listed resources and increases its facilities. The board rolls worker candidates with specialties and traits. Hiring pays up front; assigning a worker chooses a recipe in that specialty. Worker resources are not a separate inventory. |
| Worker assignments | [`updateWorkers()`](../../src/game/systems.js#L185-L231) handles injury and expedition exclusions, then checks materials and pays wages over time. With money and inputs, a worker advances a recipe and receives their own XP. Worker completion can preserve inputs, fail, burn or double an output; a worker fishing does not use the hero's bait. Worker production is not just hero XP credited under another name. |
| Expeditions | [`sendExpedition()` and trip updates](../../src/game/systems.js#L267-L424) take available staff and/or company members, choose a duration and mark those members away. Trade composition and levels affect odds, events and spoils. On completion the trip resolves rewards/XP and possible injuries; recall is not completion. Eligible repeat trips use the expiry path to go out again. |
| Orders, drinks and market | [Order hooks](../../src/game/systems.js#L493-L551) generate orders from producible goods, take the requested items on delivery and pay rewards. Drinks give temporary modifiers. [Market rules](../../src/game/systems.js#L685-L698) adjust prices; a market modifier is not a separate item source. Daily/weekly hero tasks can give tavern tokens but are tracked independently. |
| Bar service | [Bar runtime](../../src/game/bar.js) and [patron data](../../src/game/data/bar.js) decide arrivals, expiry, demands and service. Serving spends the requested food, pays gold, removes the patron and adds tavern reputation. Special guests can add items or festival tokens. The [tavern serves patrons](../../src/views/TavernView.vue#L158-L172) against the hero's shared inventory. |
| Table games | Dice is handled by [systems.js](../../src/game/systems.js#L554-L580). [Tavern games](../../src/game/tavernGames.js) implements King's Twenty-One, darts, knucklebones/taba, arm wrestling, drinking, three men's morris, rune shells, horseshoes and a bards' duel. Bets use in-game gold and settled rounds record net results; unfinished rounds can be saved. Some timing/skill minigames report their performance from the Vue component rather than a separate simulation loop. |

Read the [company](#three-different-kinds-of-helper) section before changing availability checks for a crew: the same company member should not be both away and ready for an encounter. Related tests: [tavern desk](../../tests/tavernDesk.test.js), [expeditions](../../tests/expeditions.test.js), [bar](../../tests/bar.test.js), [tavern games](../../tests/tavernGames.test.js).

### The ten tables

These are local games with fictional gold. The common table runtime debits the stake when the round starts and records net winnings when it settles. A payout can include the original stake; “gold returned” and “gold profit” are not the same value.

| Table | What drives the result |
| --- | --- |
| [Dice](../../src/components/DiceGame.vue) | A quick player-vs-keeper roll, resolved in the tavern systems code. |
| [King's Twenty-One](../../src/components/CardsGame.vue) | Deck and both hands are round state. Hit, stand, or double when allowed; the keeper draws below 17. Natural, push and bust have different returns. |
| [Knucklebone](../../src/components/TabaGame.vue) | One weighted face roll settles the bet with the face's multiplier. |
| [Darts](../../src/components/DartsGame.vue) | The UI supplies distance from center; the engine awards ring points across three throws. Ranged level improves steadiness. |
| [Arm wrestling](../../src/components/ArmGame.vue) | A rival ladder gates stronger opponents and stakes. Strength changes the effect of a press; the UI reports the round outcome. |
| [Drinking contest](../../src/components/BeerGame.vue) | Hitpoints widens the timing zone; it narrows with each drink. A spill loses, a rival failure wins, and reaching the round limit ties. |
| [Three men's morris](../../src/components/MorrisGame.vue) | Place then move pieces along permitted links; a line wins. The keeper evaluates candidate moves; the move limit produces a draw. |
| [Rune shells](../../src/components/RunesGame.vue) | The engine preselects the marked stone and swaps. Runecrafting makes the swaps slower; the chosen final position settles the bet. |
| [Horseshoes](../../src/components/ShoesGame.vue) | Timing determines power and line with random wobble. Agility slows the gauges, and three throws determine the total. |
| [Bards' duel](../../src/components/BardsGame.vue) | Timed choices across three verses earn points against the rival. Better choices can get a crowd bonus; the highest total wins. |

## Guilds, halls and rivals

[Guild data](../../src/game/data/guilds.js) seeds guilds, rosters, roles and ranks. [Guild runtime](../../src/game/guilds.js) stores the generated list, membership, reputation, marks and ongoing tasks per save. Guild competitors are simulated locally, not other players.

| System | State and lifecycle |
| --- | --- |
| Entry and membership | Applying checks role, requirements, fee, current membership/trial and leave cooldown. The fee is paid when applying, and entry requires both a task and a solved puzzle. Turning in a delivery task consumes what was requested. Reputation by guild determines the member's rank/perk; ordinary leaving clears that guild's reputation and resets the contract board, while leaders and eligible masters follow separate paths. |
| Four-hour contracts | Period, guild role and current conditions determine the offers. Completed unclaimed **non-delivery** contracts can carry across rollover; others can be replaced. Claiming consumes delivery items/gold where required, adds marks, gold and reputation, and can improve the leader's hall renown. A completed task and a claimed reward are separate states. |
| Affairs and enigmas | [Affairs](../../src/game/affairs.js) offer an investigation after a wait. Accepting captures progress baselines, can require speaking to a journal character, and unlocks the puzzle when leads are met. Leads measure progress rather than consuming deliveries. The shared enigma system also serves entry trials and some leadership challenges; hints and failed attempts have their own costs/cooldowns. See [affair data](../../src/game/data/affairs.js), [enigma rules](../../src/game/data/enigmas.js) and [puzzle host](../../src/components/GuildPuzzle.vue). |
| Leadership and retirement | [Guild master](../../src/game/guildMaster.js) handles promotion challenges, proficiency tasks, puzzles, duels and forge contests, and what happens if a master retires or a leader steps down. Honorable departure can retain a seal and part of the benefit. Leadership unlocks that guild's hall; it doesn't make all guilds' halls active. |
| Guild hall | [Hall runtime](../../src/game/guildHall.js) stores each guild's six rooms, members and jobs separately. Contracts add slots/pay; archive improves affairs; treasury and workshop store output; barracks make room for members; banners draw value from seals. Hall production is timestamp-based and only works while leading; don't consume its collection from the ordinary home store. [Hall data](../../src/game/data/guildHall.js) defines rooms, rates and job lengths. |
| Renown and weekly league | [League rules](../../src/game/guildLeague.js) raise a led guild's tier at hall-renown thresholds. Other guilds gain simulated renown from seeded weekly patterns; some NPC guilds keep pace with the hero's guild. At rollover the standings become a separate claimable result. Rival challenges use their own schedule, expiry and win/loss payout. |
| Fallen leaders | [Fallen leader state](../../src/game/guildFallen.js) records a displaced leader's nature and fate. They may stay, retire, challenge the hero, defect or become a tavern recruit; the outcome can affect rosters, renown, events or party membership later in the same save. |

Related tests: [guilds](../../tests/guilds.test.js), [affairs](../../tests/affairs.test.js), [enigmas](../../tests/enigmas.test.js), [hall and league](../../tests/guildHall.test.js), [fallen leaders](../../tests/fallen.test.js).

## Three different kinds of helper

| Helper | Owner and effects |
| --- | --- |
| **Pets / active pet companion** | [Pet catalog](../../src/game/data/pets.js) declares acquisition triggers, chances and passive mods. [Meta runtime](../../src/game/meta.js) rolls eligible pets, often producing an egg; [companion care](../../src/game/companions.js) handles hatching, active pet, name, food, fullness, level, bond and collection. Food and gift eligibility depend on time and bond, and basket space is limited. The active pet can gain care benefits; passive bonuses are based on the owned pets and effective pet power, not just the active portrait. See [care tuning](../../src/game/data/companions.js) and [pet screen](../../src/views/PetsView.vue). |
| **Combat company** | [Company](../../src/game/company.js) stores hired roles, unique companions met through the story/affairs, and eligible former guild leaders. Two base party slots can grow with rebirth. Injured or away members cannot join the next fight; ready members charge per eligible encounter, and ordinary area grinding excludes the party. Members can heal, guard, deal damage or interrupt, and can also join expeditions or train at home. [Company data](../../src/game/data/company.js) defines powers and rates. |
| **Tavern workers and guild members** | Workers execute assigned recipes or join expeditions, with their own specialties, wages and skills. Guild members recruited into the hall run the hall's jobs and return a share of the reward. Neither takes up a pet slot or automatically becomes combat company. |

Tests: [pets](../../tests/pets.test.js), [company](../../tests/company.test.js), [expeditions](../../tests/expeditions.test.js), [home](../../tests/home.test.js).

## Housing and church

- **Rooms and trophies:** [Housing screen](../../src/views/HousingView.vue) upgrades rooms through [progress rules](../../src/game/progress.js#L74-L103) using gold and items. Rooms affect rates, unlock plot space or offer other benefits. [Home trophies](../../src/game/home.js#L20-L53) require the right room, boss kills and a cost; once hung they add modifiers. [Room and trophy data](../../src/game/data/home.js) also define passive production and home company effects.
- **Home production:** Some rooms accumulate output from the time since last collection, capped by storage. Output type and rate are derived from the hero's current targets/rates when read. Company members with available beds train/rest via elapsed simulation updates. Neither clock is the same as [farm plot and yard production](hero-and-economy.md#activity-recipes-and-queues).
- **Church favour:** [Church runtime](../../src/game/church.js) selects a seeded daily offering and guards repeat claims. Offering consumes items and gives favour and Prayer XP. Favour affects perks such as blessing cost/duration/slots. Blessings are spent gold with an elapsed duration; holy water refreshes those already active. Graceful gear requires Agility and marks of grace. See [church data](../../src/game/data/church.js) and [church tests](../../tests/church.test.js).
- **Prayer and blessings differ:** Prayer consumes a bone supply through combat rules in [systems.js](../../src/game/systems.js). Blessings are separately purchased and expire in `tickOnce()`. An inventory item (`mark_of_grace`), temporary grace, Prayer XP and church favour are not the same number.
