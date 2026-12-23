# Sidebar UI parity

[UI specification](interface.md) · [Screen transitions](screen-transitions.md) · [Verification runner](development-runner.md)

Work in the order of the original [sidebar](../../src/components/NavMenu.vue), not in the order of router registration. A route that opens or passes a gameplay test is not yet a UI match. For each page, compare the same hero and activity in both clients at comparable viewport sizes; walk the tabs, default/empty/locked/ready/live states, confirmations and cancellation, navigation and keyboard focus. Implement missing controls and their actual engine behavior before marking the page verified. Use the existing platform scope in the [parity plan](README.md).

| Group | Page | Status of this pass |
| --- | --- | --- |
| Hero | Hero | Overview, Attributes and Talents reworked against the browser layouts. Native point spending, cancel/confirm reset, and busy-tool removal pass the focused Windows flow. The local Hero card renders a PNG; full visual parity, exact tooltip breakdowns, and clipboard/Save dialog interoperability remain to be checked. |
| | Inventory | Next. Initial comparison: the browser uses fixed-size icon tiles with corner quantities and a sticky details rail above 1100 px. Native currently uses labeled stack buttons and a detail panel in the page scroll. Preserve native search, focus links and sale safety while matching the layout, selection states and original item actions. |
| | Pets | Pending page comparison |
| | Routines | Pending page comparison |
| Adventure | World Map (includes region detail) | Pending page comparison; party controls and arena roster already have a focused native test. |
| | Slayer | Pending page comparison |
| | Endless Tower | Pending page comparison |
| | Weekly Boss | Pending page comparison |
| | Compendium | Pending page comparison |
| | Omens | Pending page comparison |
| Progress | Journal | Pending page comparison |
| | Crown | Pending page comparison |
| | Quests | Pending page comparison |
| | Achievements | Pending page comparison |
| | Ascension | Pending page comparison |
| | Statistics | Pending page comparison |
| Town | Festival (when enabled) | Pending page comparison |
| | Tavern | Pending page comparison |
| | Guilds | Pending page comparison |
| | Housing | Pending page comparison |
| | Forge | Pending page comparison |
| | Church | Pending page comparison |
| | Shop | Pending page comparison |
| Gathering | Mining, Woodcutting, Fishing, Farming, Thieving | Pending page comparison for each skill; check the shared skill layout and each skill's own controls. |
| Artisan | Smithing, Cooking, Firemaking, Fletching, Crafting, Herblore, Runecrafting | Pending page comparison for each skill. |
| Support | Prayer, Agility | Pending page comparison for each skill. |
| Combat skills | Attack, Strength, Defence, Ranged, Magic, Hitpoints, Slayer | Pending page comparison for each skill. This Slayer page is distinct from the Adventure lodge. |

The shared sidebar, including its grouping, lock visibility, route highlighting and narrow navigation, must also match. Keep existing [native verification](native-status.md#verified-on-windows) as evidence for the states it actually covers; don't mark all states verified from a single screenshot or smoke run.
