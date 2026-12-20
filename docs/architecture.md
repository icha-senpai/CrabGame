# Browser game architecture

This is the quick-start code map for the JavaScript game. For detailed rules, source and tests by system, use the [browser game reference](game/README.md). The source review is based on commit `e151ec8c96e3d72e7a4f1ccb127edc2590259d42` (`package.json` version `1.0.0-beta.16`).

## Run locally

Use Node.js 22.13+ on the 22.x line: [CI](../.github/workflows/ci.yml) uses Node 22, and the [locked ESLint version](../package-lock.json) requires at least 22.13 within that line. Install the exact locked dependencies with `npm ci`.

| Command | What it does |
| --- | --- |
| `npm run dev` | Start the Vite development server. |
| `npm run lint` | Check the source with ESLint. |
| `npm run check:i18n` | Check translation keys and placeholders against the English catalog. |
| `npm test` | Run the Vitest suite. |
| `npm test -- tests/integrity.test.js` | Run the game definition integrity checks. |
| `npm run build` | Generate icons and build the static app into `dist/`. |
| `npm run build:single` | Generate the single-HTML app build in `dist-single/`. |
| `npm run balance -- mining` | Run the headless balance report for one skill; omit `-- mining` for the full report. |

These are commands for the reviewed checkout, not instructions to install or execute code from an unreviewed upstream revision.

## How the game runs

1. [main.js](../src/main.js) loads the theme and locale and mounts Vue with PrimeVue and Vue Router. [router.js](../src/router.js) uses memory history and stores the last route locally. [App.vue](../src/App.vue) shows the title screen or the game according to the session state.
2. [loop.js](../src/game/loop.js) starts or loads a slot through the engine. While the game is open, it calls `G.update(dt)` from a 100 ms interval, passing elapsed seconds, and schedules periodic saves and backups. When supported, `BroadcastChannel` coordinates handing a slot off to another tab.
3. [engine.js](../src/game/engine.js) builds a Vue-reactive `state` through `newState()` and exposes `G`. Runtime systems are composed onto `G` with `Object.assign`; their methods share `this.s`. `G.update(dt)` advances passive systems and the active skilling or combat activity.
4. On resume, the loop computes elapsed time from `lastTick`. It also treats long timer gaps as time away. `G.simulateAsync()` advances the same update logic in slices, caps the elapsed time processed, and collects a summary. The browser isn't running the simulation while it's closed.

For example, [ActionCard.vue](../src/components/ActionCard.vue) calls `G.startSkill(skill, a.id)`. [skilling.js](../src/game/skilling.js) resolves that action, checks its requirements and records it on the current character. On later ticks it spends inputs, produces outputs and applies rules such as cooking burns, fishing catches and mastery. [data/actions.js](../src/game/data/actions.js) provides definitions; it does not implement action completion.

## Where to make changes

| Area | Start here |
| --- | --- |
| Screens and navigation | [views/](../src/views/), [components/](../src/components/), [ui/](../src/ui/), [router.js](../src/router.js) |
| Items, skills, recipes and tuning | [game/data/](../src/game/data/); see the [content assessment](upstream-content-assessment.md) for canonical sources and generated definitions |
| Inventory and equipment, skilling, combat | [inventory.js](../src/game/inventory.js), [skilling.js](../src/game/skilling.js), [combat.js](../src/game/combat.js) |
| Quests, achievements and story | [progress.js](../src/game/progress.js), [journal.js](../src/game/journal.js), [crown.js](../src/game/crown.js) |
| Saves, backups and file import/export | [engine.js](../src/game/engine.js) owns slots in browser `localStorage` and migrates loaded state; [backup.js](../src/game/backup.js) uses IndexedDB for backups; [saveFile.js](../src/game/saveFile.js) handles save-file encoding and admission. This player-save import is unrelated to upstream content import. |
| Translations | [i18n/index.js](../src/i18n/index.js) configures locale loading; [locales/en.js](../src/i18n/locales/en.js) is the reference catalog; [bind.js](../src/i18n/bind.js) attaches localized getters to definitions. |
| Static hosting and offline app | [vite.config.js](../vite.config.js), [service worker](../public/sw.js), [web app manifest](../public/manifest.webmanifest), [Pages workflow](../.github/workflows/pages.yml) |

## Test boundaries

- [Vitest](../vitest.config.js) runs in Node. [Engine test helpers](../tests/helpers.js) create heroes, set skill levels, advance the engine and control randomness.
- For rules, start with the matching domain suite, such as [crafting](../tests/crafting.test.js), [combat](../tests/combat.test.js) or [quests](../tests/quests.test.js). For definitions, add the [integrity suite](../tests/integrity.test.js).
- For persistence, see [save tests](../tests/save.test.js), [backup tests](../tests/backup.test.js) and [historic save fixtures](../tests/fixtures/saves/). Browser behavior such as service-worker caching and cross-tab handoff also needs a browser check when changed.
