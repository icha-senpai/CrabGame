# Boss and special encounter mechanics

[Encounter dispatch and settlement](encounters.md) · [Hunting Lodge](hunting-lodge.md) · [Citizens and guild duels](town-systems.md)

`node scripts/report-parity.mjs bosses` emits exact base stats, normal/drop/chest records, traits, mechanics, Tower affixes, guild duel move lists, Echo variants and weekly definitions from the pinned checkout. These definitions supply values; the state transitions below determine which values apply and when. The original [combat driver](../../src/game/combat.js#L182-L261) is the ordering authority.

## World and dungeon bosses by ID

Read each move list in order; it is timer priority, not a fixed cast rotation. `Weak` multiplies monster defence roll by `0.65` only when style matches. It does **not** multiply outgoing hero damage. Advisory combat level is not an extra gate. Area/region display and entry also use [area and world assignments](../../src/game/data/world.js).

| Boss | Entry kind or parent | Explicit quest | Weak | Moves in priority order | Base traits |
| --- | --- | --- | --- | --- | --- |
| `goblin_king` | World | — | Magic | slam | evasive, stuns |
| `troll_lord` | World | — | Ranged | slam, mend | regen, stuns |
| `kraken` | World | `sea_terror` | Magic | slam, spray | chills, stuns |
| `necromancer` | World | — | Melee | mend, nova | drain, curses |
| `ancient_dragon` | World | `dragon_slayer` | Ranged | breath, slam | burns, armour, enrage |
| `void_emperor` | World | `void_herald` | Magic | slam, mend | drain, curses, evasive |
| `aether_sovereign` | World | `heavens_fall` | Melee | breath, mend, slam | burns, regen, armour |
| `warren_chief` | `goblin_warren` final room | — | — | slam | evasive |
| `skeleton_king` | `crypt` final room | — | Melee | mend | armour, curses |
| `naga` | `serpent_temple` final room | — | Magic | spray, mend | venom, regen |
| `winter_queen` | `frost_keep` final room | — | Magic | nova, slam | chills, curses |
| `bronze_wyrm` | `dragon_vault` final room | `dragon_threat` | Ranged | breath | burns, armour |
| `rift_warden` | `void_sanctum` final room | `void_herald` | Ranged | nova | curses, stuns, regen |

Source: [base encounters](../../src/game/data/combat.js#L147-L164), [dungeon rooms and chests](../../src/game/data/combat.js#L207-L238), [traits and phase/move definitions](../../src/game/data/fighting.js). Final room kill and dungeon clear are part of one dispatch, not a standalone boss respawn. Normal dungeon-room creatures can still have their own creature and elite moves.

## Other encounters that look like bosses

| Variant | How to dispatch |
| --- | --- |
| All seven `echo_{world boss}` | Use base move priority keyed by `echoOf`, normal boss phases, and the same wind-ups; cooldown interval ×0.75 (including first-use jitter). **Do not inherit base traits**: traits use actual ID (`echo_…`) and there are no corresponding preset rows. Base HP ×1.8, attack/defence/max hit ×1.15, gold ×3, respawn ×1.5 (round each), recommendation +15. Drop starlight `[1, 1 + floor(world order index / 2)]`, doubled first base drop chance (max 1), and a 25% gem chest. First defeat records lasting +1% XP and gold per distinct Echo. [Generator](../../src/game/data/echoes.js) · [entry and record](../../src/game/echoes.js) |
| Guild leader and rival | Explicit `mechs` overrides lookup by ID: warrior slam; ranger breath; mage nova → mend; rogue spray; paladin mend → slam; open/fallback slam → mend. They use normal boss phases, then settle via the guild win/loss handlers, not regular monster loot. A forge challenge takes the alternative crafting path, not this combat. [Duel moves](../../src/game/data/guilds.js#L129-L136) · [leader](../../src/game/guildMaster.js) · [rival](../../src/game/guildLeague.js) |
| Wanted bounty | Scaled named monster carries the underlying ordinary creature ID and sets `boss: true`. It therefore gets phases and its configured traits, but not that creature's regular area move: boss lookup has no preset for its base ID. Separate timer, retry and payout in the [Lodge contract](hunting-lodge.md). |
| Roaming beast | Explicit empty move list and empty trait list; boss phases still apply. Separate health milestone dispatch on direct/companion damage vs. DoT, as in the [Lodge contract](hunting-lodge.md). |
| Tower guardians | Every 10th floor gets rounded HP ×1.5, attack/defence ×1.15 and max hit ×1.2 in the Tower generator. `bellkeeper` → `stonewarden` → `emberlord` → `frostwidow` → `hollow_king` → `starbound` → `last_watcher` cycles as a label. No `boss` flag, phase sequence or charged move attached to those names. Weekly block affix still applies (no affix on floors 1–5). First actual floor clear adds `10 × floor(floorNo/10)` tokens, `1 + floor(floorNo/50)` gem chests, and one shard on multiples of 50. Proof of first clear keys on the floor number, not the guardian label. [Generator](../../src/game/data/combat.js#L177-L194) · [affixes/reward](../../src/game/data/tower.js#L9-L40) · [apply](../../src/game/combat.js#L410-L424) |
| Weekly rotation | Separate controller below. It has no regular charge, no normal boss phases, and the hero's direct-hit status application is skipped. A world Hydra and weekly `hydra` are not the same encounter despite sharing the text ID. |

## Charged move and phase transitions

| Move | Interval / warning, seconds | Resolution before subsequent swing work |
| --- | --- | --- |
| `slam` | 16 / 3 | 2.5× max hit. |
| `breath` | 20 / 3.5 | 2× max hit; Burn if unguarded. |
| `nova` | 18 / 3 | 1.5× max hit; Slow if unguarded. |
| `spray` | 15 / 2.5 | 1.2× max hit; Poison if unguarded. |
| `mend` | 30 / 4 | Restore `round(0.05 × maxHP)` up to max unless damage credited to the channel is ≥`0.025 × maxHP`. Inclusive threshold, not a health percentage remaining. |

1. On spawn the charge and phase reset. In the step, due statuses and withdrawal precede charged moves. Tick creature buffs/possible flee first. While charging, only warning time elapses: charge resolves at `left <= 0`; move cooldown timers do not advance then. Without a charge, visit moves in listed order and initialize each on first visit to `interval × (0.5 + U×0.3)` with an independent draw. Subtract `dt`, begin the first due move, reset that timer to the full interval and break. Later timers aren't advanced on that step. Do not carry charge overshoot into another move. A monster swing timer only **accumulates** when not stunned or charging; the later swing check still compares its current balance to the current interval.
2. On strike charge start, optional auto-brace saves the current stance and switches by combat style to `defense`, `longrange`, or `warding` if not already guarded. Guard checks current positive stance defence, Ward or Evasion, not the toggle. A main boss strike doesn't roll hit accuracy, dodge or block. Round `maxHit × moveHit × phaseMaxHit × (guarded ? .4 : 1) × (1 - partyGuard) × (1 - damageReduction) × (1 - monsterWeaken)` and floor at one. Apply status only if unguarded, then auto-eat before death check. Restore original stance when the move resolves, on interrupt or when ending combat.
3. Ordinary regional/dungeon creature moves use the same controller but can be cut by Stun/Slow, with separate `roll` hit/variance, buff, heal, drain or steal effects. If the tactic and auto-abilities are enabled the first eligible ready interrupt can fire immediately after charge start; normal boss moves are not cut this way. For a heal, hero hits and due monster-side status pulses add credited damage to `charge.dealt`. Company adds the sum of landed ally damage multiplied by each ally's breaker factor, not just actual HP lost. A due heal resolves **after** status pulses and **before** that step's normal hero/party attack. This is different from the roaming-beast tier callback, which status pulses skip. [Move dispatch and tactics](../../src/game/fighting.js#L256-L301) · [charge/controller](../../src/game/fighting.js#L361-L492) · [status path](../../src/game/fighting.js#L557-L578) · [company path](../../src/game/company.js#L127-L148)
4. Normal phases advance after a **surviving scheduled hero turn**: at ≤50% `enraged` gives interval ×.85 and max hit ×1.25; at ≤25% `desperate` gives interval ×.75, max hit ×1.35 and +.15 armour and applies Weaken to the hero on entry. When one turn jumps past both, increment twice and announce both in order. These are replacement phase multipliers, not products; healing doesn't roll phase back. Direct lethal turn, immediate reaction, party turn and DoT do not independently call the phase check. The ordinary enrage **trait** is separate, activates strictly below 30% and affects ordinary damage, not the charged strike formula.

## Weekly bosses by ID

Combat level ≥30 to challenge. The local Monday key uses the [week calculation and seeded six-boss cycle](../../src/game/data/weekly.js#L42-L69). The first attempt sets the week's level and its max HP; later attempts reuse the pool, reset all attempt timers and preserve dealt/best/claimed. Stop on week rollover or at attempt elapsed `>=300` before that step's mechanic or swing. Enrage is `1.1^floor(t/20)` on rounded difficulty-scaled max hit, with the monster snapshot for that step built **before** weekly tick increments `t`.

For locked level `L` and difficulty monster factor `f`, shared max HP is `round((90L+1000)×f)`; attack `round(round(1.2L)×f)`, defence `round(round(1.25L)×f)`, max hit `max(1,round(round(1+.15L)×f×enrage))`, normal interval 2.6 seconds. The preview before any attempt uses current level (at least 30), not a persisted scale lock.

| ID | Resists / weak | Mechanic transitions | First lifetime defeat reward |
| --- | --- | --- | --- |
| `colossus` | Melee / Magic | Every 25s set harden for 6s. During it damage ×.25, multiplied with resistance before one rounding. Expire/decrement old timer before applying a new one. | `colossus_bulwark` |
| `hydra` | Ranged / Melee | Every 8s heal `floor(.20 × recent boss damage)`, capped at missing HP, reset recent and publish new shared HP. Do not subtract healing from cumulative damage or best. Its ordinary positive swings can still poison (trait lookup reads `hydra`), but the ordinary per-second regeneration helper returns zero in all Weekly fights. | `hydra_heart` |
| `lich_queen` | Magic / Ranged | Summon if no thrall and timer ≥30s; reset mechanic/attack timers on spawn. Thrall HP `round(CL×.25)+8`; all incoming hits while present go to thrall, no overkill reaches boss, no boss damage credited. Its own clock accrues this same step; each boss-speed interval has a 60% chance of direct uniform damage `0..max(1,round((2+.22×CL)×.4))`. Next summon checks elapsed time even while a thrall was present. | `lich_shroud` |
| `ashen_wyrm` | Magic / Melee | Every 20s direct uniform integer breath from `maxHit` through `2×maxHit`, not guardable and no Burn status; auto-eat then death. Independent of normal attacks. | `wyrm_crown` |
| `leviathan` | Melee / Ranged | On positive boss damage, book HP/dealt/best, then return `round(.15×dealt)` direct damage if positive; auto-eat then death before kill dispatch. A lethal reflected blow can leave shared HP 0 without setting the slain flag for that blow. | `abyssal_mantle` |
| `rimeheart` | Ranged / Magic | Every 25s set frost for 8s; only hero swing clock pace ×.5 while active, not wall time, hero weapon interval or boss interval. | `rime_locket` |

Resistance is ×.5 for matching style. A positive hit against the boss itself has min one after combining and rounding reduction; the weak style uses the general defence roll rule. The damage pool tracks **cumulative credited damage**, not max minus current HP. At `.10/.25/.50/.75/1.00 × maxHP - .5` or on slain, claim the reached index once, independently of other claims. Let `L` be locked weekly combat level: pay `300L` gold +20 stardust; `600L` +40 stardust/+1 chest; `1200L` +2 chests/+1 shard; `2000L` +3 chests/+1 shard/common relic; `3000L` +2 shards/epic relic. Gold uses `addGold(value, true)`. A kill sets `killed`, increments total kills and this boss's slain counter; no regular monster loot, no repeat trophy. Rotation clears per-week payout keys, not lifetime distinct boss trophies. [Attempt, damage and reward handlers](../../src/game/weekly.js#L37-L171)

## Boundary and interaction examples

| Given | Transition to preserve |
| --- | --- |
| `slam` and `mend` both due with slam first | Slam winds up. Mend's timer has not advanced in that step, and doesn't advance during the slam wind-up. |
| `mend` with 400 max HP, `charge.dealt` 9 vs. 10 | Heals up to 20 at 9; broken at 10. A due status pulse can supply the difference on the same step because status damage advances before the charge resolves. |
| Surviving scheduled hero turn moves boss from 51% to 24% | Both phase messages, only Desperate math applies afterward. If a companion crosses those thresholds and the boss lives, wait for the next surviving scheduled hero turn. |
| Colossus with harden and a 20-damage melee hit; Lich with one-HP thrall and same hit | Colossus receives 3 (`round(20×.5×.25)`); Lich's thrall dies but boss receives 0. |
| Hydra's 101 credited hit then due regrowth, with enough missing HP | Heals 20; `recent` resets, saved HP rises, cumulative milestone damage doesn't fall. |
| Leviathan at 20 HP, hero at 3 HP, 20 credited damage and no auto-eat | Reflection kills hero first; do not pay the trophy or record the boss slain on that blow. |
