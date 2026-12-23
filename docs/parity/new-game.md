# Start a new game: parity contract

[Parity plan](README.md) · [Browser engine](../game/engine.md) · [Hero and economy](../game/hero-and-economy.md)

**Status:** Clean browser path [captured](pre-build-audit.md#2-player-flow-capture-transitions-not-just-screens). The native opening is connected; see [native status](native-status.md) for the tested paths and remaining comparisons. The reference path is title screen → New Game → create and save a hero → enter the game → follow the first tutorial instruction and mine the first ore.

## Title screen and slots

| Starting condition | Original behavior |
| --- | --- |
| Clean launch | Game boot restores the browser's last route, but the title screen shows until a slot is opened or created. With no readable saves, Continue is hidden, Load is disabled and New Game is primary. The title has language/theme controls. [Boot](../../src/main.js#L50-L74) · [title menu](../../src/components/TitleScreen.vue#L135-L182) |
| New Game with no saves or recoverable backups | Go straight to character creation in the first empty slot. There are four slots; the first is shown as Slot 1. If a readable save or recoverable backup exists, use the slot selection flow instead. [New Game handler](../../src/components/TitleScreen.vue#L108-L132) · [slot count](../../src/game/data/character.js#L8) |
| New Game targeting an occupied slot | Confirm overwrite before opening character creation. Confirmation alone does not replace the hero; the previous save is copied to the `before` backup when creation starts. Cancelling the creator does not create or replace a save. [Slot selection and creator](../../src/components/TitleScreen.vue#L108-L143) · [new-game entry point](../../src/game/loop.js#L102-L110) |
| Reopen an existing hero | Continue selects the last slot when its save is readable; Load lists slots and disables empty entries. Reading a bad save leaves the title screen in place with a warning. Opening a valid save runs migration and any applicable catch-up before entering the game. [Slot controls](../../src/components/TitleScreen.vue#L165-L223) · [resume](../../src/game/loop.js#L89-L100) |

Import, recovery and delete are present on the original title flow. The native journey starts with New Game, not browser import. Native recovery and delete belong to the [persistence contract](runtime.md#state-and-commands), not to the clean-slot scenario.

## Character creator and first saved state

The native desktop opens with a 1600×900 logical client area on displays with enough space. The creator uses a two-column chooser and live character sheet at desktop width, with collapsible class details at 900 px and below. See the [creator comparison runner](development-runner.md#windows-scenario-create-a-hero).

1. The [creator](../../src/components/CharacterCreation.vue#L25-L66) runs **role → race → appearance/name → difficulty → origin → begin**. Defaults are Warrior, Human, Normal and Wanderer, with tutorial and gradual menus enabled. The appearance step requires a trimmed name of at least two characters; the name field is limited to 20 and the emitted name is trimmed and sliced to 20. Appearance suggestions follow role/race until the player customizes them.
2. [`newGame`](../../src/game/engine.js#L321-L338) replaces the in-memory hero with fresh state, selects the slot, applies the starting kit, initializes systems and writes the save. [`setupCharacter`](../../src/game/engine.js#L403-L428) applies the role's starting XP/items/gold, raises skills to the higher of role and origin levels, then grants origin items/gold. It equips the bronze pickaxe, bronze axe and rod, equips the role's starter gear, grants six potato seeds, uses the role's starter stance, selects available food and fills HP to the calculated maximum.
3. Start the active session and show the [welcome dialog](../../src/App.vue#L407-L422). Its Continue action goes to [Hero if the tutorial is active](../../src/App.vue#L281-L287). With the tutorial disabled it goes to the role's suggested start: Warrior to combat, Ranger to Woodcutting, Mage to Runecrafting, Artisan to Mining, Rogue to Thieving, and Paladin to Prayer. Capture dialog dismissal separately from Continue; don't assume every way of closing the dialog runs that routing action.
4. Tutorial and gradual menus are independent toggles. [`newGame`](../../src/game/engine.js#L321-L338) initializes the tutorial and menu flags separately. Disabling gradual menus opens and marks the tracked screens seen; it does not by itself skip the tutorial. [Menu flag behavior](../../src/game/unlocks.js#L7-L26)

**Clean-start expected values:** For a default Warrior with Wanderer origin, the base save starts with **50 gold, 25 shrimp, six potato seeds**, level **5 Attack, 5 Strength, 3 Defense and 10 Hitpoints**, a bronze sword and shield equipped, and the three starter tools equipped. Default attack stance is `attack`, shrimp is the selected food, and no activity is running. These values come from [fresh state](../../src/game/engine.js#L110-L157), [Warrior starting data](../../src/game/data/character.js#L40-L48), and the setup above; do not derive the expected start from what the creator's preview displays.

## The first tutorial action

| Step | Trigger and result |
| --- | --- |
| Open Mining | The starting tutorial step is `openMining`. Visiting `/skill/mining` advances it; visiting Inventory or simply waiting does not. |
| Start mining | Start a mining activity; copper and tin are the highlighted choices. The step's predicate checks that the current activity is a mining skill action, not that a particular ore was picked. |
| Gather ore | Entering this step captures current copper + tin inventory. It advances on a net gain of **10** across those two stacks. Starting ore doesn't count; spending ore lowers the measured gain. The first valid mining completion produces the selected ore and applies ordinary action XP/mastery and bonus-roll rules. |
| Continue the onboarding | The next step opens Smithing, then asks for a **new bronze bar** relative to the starting inventory for that step. After that come Inventory, the world map, starting combat and winning three fights, then the tour of other systems. The 250-gold tutorial reward belongs to completion, not to starting mining or skipping. |

The [tutorial step table and transition code](../../src/game/tutorial.js#L9-L75) define the order and baselines. The [coach](../../src/components/TutorialCoach.vue) checks progress while the game is open. [Mining definitions](../../src/game/data/actions.js#L20-L40) set copper and tin to level 1, bronze-tier pickaxe, three seconds base time and 17.5 base XP with one ore output. Actual time, XP and extra results are subject to the normal [skilling rules](../../src/game/skilling.js#L18-L40); the tutorial doesn't override them.

## Cases for the native comparison

1. **Empty slot to first ore:** Launch clean, create the default hero, verify the saved start state, use Welcome → Hero → Mining → copper, and compare the first completion and tutorial state. Control weather and random draws when comparing numerical payouts.
2. **Defaults and independent toggles:** Compare a skipped tutorial with gradual menus still on to an active tutorial with all menus open. Verify Welcome's role-based route when skipping and that a cancelled creator leaves the target slot untouched.
3. **Resume without reinitializing:** Return to title or close and reopen after a saved partial mining step. Compare the resumed activity, tutorial state and eligible time-away outcome; starter items are granted only on creation, not when loading. Capture expired buffs and longer absences in the separate catch-up cases.

[Original tutorial tests](../../tests/experience.test.js#L6-L42), [origin tests](../../tests/origins.test.js), [unlock tests](../../tests/unlocks.test.js) and [slot tests](../../tests/save.test.js) provide starting evidence. The [audit](pre-build-audit.md) records the observed clean first run and the controlled engine numbers separately.
