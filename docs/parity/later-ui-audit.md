# Later screens: visual, keyboard and audio baseline

[Parity plan](README.md) · [Screen transition contracts](screen-transitions.md) · [Opening-flow audit](pre-build-audit.md)

**Original browser evidence only.** The rendered baseline is Aetheria `e151ec8c96e3d72e7a4f1ccb127edc2590259d42` in headless Edge 159 on Windows, English, 1× device scale, with an isolated browser profile. It is not a port or a native comparison. The [audit harness](../../scripts/audit-parity-ui.mjs) seeds a fictional Normal Warrior/Human with level 40 skills, 840 total skill level, three rebirths, 52,250 gold, selected quests/shards/gear, a pet and a ready egg. Its clock starts on 24 June 2026 at noon UTC. It does not run the hero's automatic gameplay loop: the same state is used across theme and size captures, and the active weekly snapshot is explicitly seeded after clicking Challenge. The UI, router, WebAudio graph and component timers are the originals. Captures show the first viewport unless the checked control needed to be scrolled into view.

## Visual comparisons

[Later-screen contact sheet](ui-captures/later-screens.jpg) · [Weekly dark](ui-captures/desk-dark-weekly.jpg) · [Same Weekly state, light](ui-captures/desk-light-weekly.jpg) · [Weekly active](ui-captures/weekly-active.jpg) · [Narrow Forge](ui-captures/narrow-forge.jpg)

| Audit slice | Original observations and port comparison rule |
| --- | --- |
| **All 26 routed views, 1440×900 dark** | Actual route content mounted, not just a sidebar label. Preserve the persistent shell and scrolling navigation around the differing layouts: e.g. Tower's upcoming floor cards, Slayer's task record beside offers, Crown's socket strip separate from found-shard cards, and the compendium's knowledge tiers. The contact sheet is a browsing aid; use the full-size output for placement and text comparisons. |
| **Weekly, Journal, Guild Board, Rebirth, Pets and Sound, 1440×900 dark/light** | Same fixture and semantic hierarchy across themes; compare contrast, icon treatment, selection, and backdrops. Weekly keeps the banner plus shared HP followed by milestones and trophy. Journal preserves the visible order and distinction between unlocked page buttons and locked placeholders. Sound keeps its dark track-tinted stage even in light mode; don't recolor it wholesale to parchment. |
| **Guilds, Weekly, Forge and Sound, 850×900** | Same desktop game in a resized window. Sidebar disappears, six-item bottom navigation appears, and More opens a separate drawer that closes with Escape. Compare when cards stack, whether active and disabled controls stay distinguishable, and what moves below the viewport rather than assuming all content remains visible. |
| **Alternate states** | [Midsummer Fires](ui-captures/desk-dark-festival.jpg) shows 325 spendable tokens and 850 earned points independently: six claimable track steps and four locked. [Guild leader Seat](ui-captures/guild-leader-seat.jpg) has six room cards; it's absent for a nonleader. [Tavern Games](ui-captures/tavern-tables.jpg) lists ten tables. Active Weekly keeps shared HP, cumulative damage, timer, arena and Retreat separate from its eligible pre-fight projection. |

The passing run produced **47 full-size captures**, with no uncaught browser exceptions or application-recorded errors. The harness saves them all, including the sound stage and overlay states, to its output directory. The checked-in set is a review selection; neither the selection nor the route sweep implies every tab, season, accessibility preference or viewport was rendered.

## Keyboard and focus

These used browser-dispatched keys and pointer events. The initial screen was navigated and the relevant controls were exercised; the checks are not synthetic calls to Vue handlers. For map focus specifically, the test deliberately placed focus in the labelled map viewport to compare its controls with focus on the sibling Full-map button.

| Case | Observed |
| --- | --- |
| **Global Search** | `/` and `Ctrl+K` both opened Search with focus in the labelled combobox. Typing `q` in it didn't jump to Quests. On “bronze”, Arrow Down/Up changed `aria-activedescendant`, Up from the first result wrapped to the last, and Enter opened the selected item dossier. Escape closed Search. After the slash-opened Search closed, focus was on `BODY`, not a synthetic return target. [Search source](../../src/components/GlobalSearch.vue#L66-L98) |
| **Cross-screen activity** | Challenge started Weekly; after setting the controlled attempt to 42 seconds, `Q` moved to Quests and `A` returned to Weekly without changing the attempt count, elapsed state or shared HP. The Retreat button stopped the actual activity. The unchanged elapsed state is specific to the paused fixture; in ordinary play the attempt keeps advancing during navigation. [Shortcut dispatch](../../src/App.vue#L154-L180) |
| **World Map** | `=` zoomed and Arrow Right panned with the viewport focused. Escape closed full-map mode from the viewport, but not while focus remained on the Full-map button. Neither operation changed the route or started an encounter. [Viewport handler](../../src/components/WorldMap.vue#L133-L155) |
| **Rebirth confirmation** | [Rendered alert dialog](ui-captures/rebirth-confirm-keyboard.jpg): initial focus was **Ascend now**, Tab reached **Close**, and Tab / Shift+Tab stayed in the dialog. **Escape did not dismiss it.** Cancel closed the dialog without consuming the life; focus settled on `BODY`, not the original Ascend now button. This is actual PrimeVue behavior in the pinned checkout, not a recommendation that the native confirmation default to a destructive action. [Rebirth handler](../../src/views/AscensionView.vue#L73-L88) |
| **Pet name and ready egg** | Rename focused the prefilled `Pebble` field. Escape left the name unchanged; entering `Flint` and pressing Enter saved it. Clicking Hatch on the ready Beaver egg consumed the egg and changed the displayed pet without replacing the active Rock Golem companion. [Pet controls](../../src/views/PetsView.vue#L73-L99) |

Keep the actual cancel and no-op branches in the comparison cases. “Escape closes overlays” and “dialogs restore focus” are not universal rules in the original. Treat any native change to these visible behaviors as a recorded parity decision, not as a finding that the browser already behaved differently.

## Audio and non-audio feedback

The test activated WebAudio through genuine input. It isolated channels and inspected sample peaks at the original post-limiter `AnalyserNode`, which connects to the browser audio destination. This verifies that the graph produced a signal, not that physical speakers, a listener, or a native mixer sounded identical. The asset fetches stayed on localhost.

| Input / state | What reached the browser or UI |
| --- | --- |
| **Music, from the Sound library** | Clicking Glass Lanterns loaded its local MP3, set the player running, advanced playback time and produced nonzero output. Pause faded/stopped playback and output returned to quiet. [Rendered playing state](ui-captures/sound-playing.jpg) · [Music player](../../src/game/music.js#L106-L159) |
| **Individual cue off vs. Preview** | Switch the Death cue off, then feed the real shell its ordinary `death` event: no signal and no flash. Its Preview button still generated a signal. Disabling the cue is not the same as disabling preview. This exercises event routing and synthesis, not the game's death calculation. [Cue gate and preview](../../src/game/sound.js#L137-L169) |
| **Effects globally off vs. reduced motion** | With Death cue on but effects off, that high-priority event generated no output and flashed the UI. Turning on Reduced Motion removed the flash as well. High-priority flash on the disabled-effects branch is separate from the toast and from whether an individual cue is disabled. [Flash guard](../../src/game/sound.js#L123-L149) |
| **Journal narration** | Opening an unread chapter marked it read, emitted a voice signal and set `aria-busy=true`. The full text was already available to assistive technology via a separate span while on-screen characters appeared gradually. Stop revealed the full on-screen text and silenced the voice. In Reduced Motion, Retell kept the full visible text and produced no voice signal. [Spoken text controller](../../src/components/SpokenText.vue#L30-L65) |
| **Ambience captions** | With captions enabled, the original ambience scheduler received repeated controlled storm draws. A thunder caption rendered once during the probe despite repeated draws. This exercises the scheduler and shell toast, rather than inserting a fake caption event. [Caption throttle](../../src/game/music.js#L325-L374) |

## Reproduce and interpret

Run from the reviewed original checkout with its installed dependencies. In one terminal:

```powershell
npm run dev -- --host 127.0.0.1 --port 4178 --strictPort
```

In another, choose a **new** output directory in scratch storage. The command creates the temporary Chromium profile inside it, closes the browser at the end and leaves evidence for inspection. Do not commit the browser profile.

```powershell
$edge = 'C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe'
node scripts/audit-parity-ui.mjs $edge (Join-Path $env:DELTA_SCRATCH_DIR 'later-ui-review')
```

The report includes capture paths, viewport/theme, observed focus and state outcomes, and browser exceptions. Use the [control inventory](screen-transitions.md#exact-control-inventory) for states that aren't captured and the [coverage register](coverage.md) for what was verified.

**Still unverified:** native rendering and sound matching; a full screen-reader walkthrough; other browsers/devices; every later branch including inactive/alternate seasons, all guild puzzles, every tavern round, and every audio cue. The browser run did not measure acoustic loudness or test background/OS notifications, audio hardware output, automatic playlist completion or loss/restoration of music assets. Those are distinct from evidence that these representative original visuals, keyboard paths and audio signals work.
