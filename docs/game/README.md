# Aetheria browser game reference

This is the **as-built reference** for the CrabGame checkout of Aetheria, manifest version `1.0.0-beta.16`, source baseline `e151ec8c96e3d72e7a4f1ccb127edc2590259d42`. The browser code, data definitions and tests are the authority for exact balance values. This reference explains how to read them and how systems interact; it does not duplicate every recipe, dialogue line, monster stat or translation key.

The first Rust build aims to match this browser game. The [parity plan and behavior contracts](../parity/README.md) specify how we check that match. Later [remake design ideas](../remake-engine.md) and the [upstream importer proposal](../upstream-content-importer.md) don't change the parity baseline.

## Systems

| Reference | What it answers |
| --- | --- |
| [Engine, state and time](engine.md) | What runs on launch, while a slot is active, and after the browser has been closed? Who owns state, time, modifiers and events? |
| [Hero, skills and economy](hero-and-economy.md) | How do levels, talents, mastery, gathering, recipes, tools, equipment, gold, farming and heists work? |
| [Combat and hunting](combat.md) | What happens in a fight, how do victories pay, and what changes in Slayer, bosses, dungeons, the Tower and weekly encounters? |
| [Story, world and long-term progression](progression.md) | How do quests, unlocks, achievements, Crown, rebirth, collections, weather, omens and seasonal events fit together? |
| [Town, guilds and companions](town.md) | How do the tavern, staff, expeditions, guilds, housing, church, pets and combat company spend time and resources? |
| [Interface, presentation and operations](platform.md) | Where are the screens, translations, art, audio, saves, backups, feedback, tests and release tooling? |
| [Browser game bug audit](bug-audit.md) | Which behaviors are confirmed defects, inconsistent states, open design questions or merely documentation corrections? |

## Follow a player action

- **Start mining:** [Skill screen](../../src/views/SkillView.vue) → [action card](../../src/components/ActionCard.vue) → [`startSkill` and `updateSkill`](../../src/game/skilling.js) → `addItem` and [`addXp`](../../src/game/engine.js#L678-L695). The item can unlock a quest, feed a recipe, be sold, or become a Codex discovery.
- **Fight in a region:** [world map](../../src/components/WorldMap.vue) → [region screen](../../src/views/RegionView.vue) → [combat runtime](../../src/game/combat.js). Damage can award skill XP before anything dies; a kill can produce loot, progress Slayer and reduce regional threat.
- **Come back after closing the browser:** [title screen](../../src/components/TitleScreen.vue) → [`continueGame`](../../src/game/loop.js#L89-L99) → [catch-up simulation](../../src/game/engine.js#L775-L826) → [welcome-back UI](../../src/components/OfflineSummary.vue) → save. Not every live timer runs during catch-up.

## How to use and maintain this reference

When changing a rule, update the owning page and point dependent pages to it instead of copying the rule. Read the linked test for observable behavior; a green unit test does not establish the result in a live browser or a full playthrough. Source links in this reference follow the checkout, so reassess named constants and flows when the baseline changes. Release notes can describe features at the tag date, not necessarily later changes made without bumping `package.json`.

From the repository root, run `node scripts/check-game-docs.mjs` to check local links in the reference and parity contracts and ensure the reference points to each gameplay module, routed view and test suite. This checks coverage by link, not whether the prose is still correct; review the owning page whenever you change a rule.
