# Spec coverage plan (647, May 2011)

A spec is only useful if it is complete. "Complete" here means every element a feature touches has an entry in every layer that applies to it. An element is an npc, loc, obj, varp, interface, area or script. The entry can be `unknown`, but it can never be silently missing. Gaps then show up as unknown counts, not as things nobody thought to write down.

This file lists the layers, the sources for each one, and what the generator does today. The coverage rule at the end is what makes it enforceable.

## 1. The universe of a feature
Every layer is filled for every element in the feature's universe. The universe is derived from code and cache, never typed by hand:

| category | universe comes from |
|---|---|
| quest | master varp/varpbit and siblings, the quest folder, every file that reads the master varp, and everything those files name (npcs, locs, objs, interfaces, varps, areas, seqs, spotanims, synths, queues, timers) |
| skill | the skill folder, objs/locs/npcs with the skill's params, the wiki skill page's training tables |
| minigame / area | the area (`all.area`, `a*.jm2`) and mapsquares, plus the folder and every npc/loc/obj placed or scripted there |
| shop | the `inv` block (stock, restock, scope) and its shopkeeper npc |
| system (bank, GE, clans, friends, ...) | the folder and its interfaces, varps, varcs and dbtables |
| world | one mapsquare at a time: every loc, npc spawn and ground item in it |

Elements the code doesn't mention yet still come in from the wiki (items, npcs, locations named on the 2011 page) and from the cache (quest objs). They land as `IMPL GAP`.

## 2. Layers
Status uses the consensus rule in the skill. "Cache" means `content/647/scripts/_unpack/all.*`, `maps/m*.jm2` or `interfaces/*.if3`, which settle a fact with no check needed.

| # | layer | per element | 2011 sources (best first) | generator today |
|---|---|---|---|---|
| L1 | identity | name, examine, ops, members flag, params | cache | quests: objs and npc/loc ops |
| L2 | requirements | skills, quests, items, kills, members | cache (`statreq`, `questreq`), wiki infobox | wiki only. **Add the cache cross-check** |
| L3 | stages | each value the master varp/varpbit takes; what sets it; journal text at that value | scripts (`%var = N`), journal script, wiki walkthrough, recordings | wiki sections only. **Add a varp-value state machine from the scripts and journal** |
| L4 | vars and persistence | every varp/varpbit/varc the feature reads or writes: `scope` (perm survives logout), `transmit`, `protect`, `basevar`, who writes it, its values | cache `all.varp`/`all.varpbit` (top); Void `*.vars.toml` `persist` (gap, 124 files); recordings of relog | master only. **Add all of them, with scope and a Void persist cross-check** |
| L5 | npc spawns | coords, level, wander range, count, respawn, multinpc/visibility varbit | live `maps/n*.jm2` (19,616 lines; provenance to be cited), wiki location/map pages, Void `*.npc-spawns.toml` (422), 289 `n*.jm2`, recordings | none. **Add** |
| L6 | ground items | coords, obj, amount, respawn time, members-only | wiki "item spawns" lists, Void `*.item-spawns.toml` (108), 289 `o*.jm2` (190 files), recordings. **647 has only 9 `o*` files (89 lines), so this is the biggest known world gap** | none. **Add** |
| L7 | locs | placement (cache maps), ops, multiloc and the varbit that changes it per stage, blockwalk | cache (top) | ops only. **Add placement and multiloc state** |
| L8 | items | how obtained (spawn, drop, shop, npc, make), tradeable, destroy/drop behaviour, kept on death, regain-if-lost route | cache params, wiki item pages (2011), Void | quest objs only. **Add obtain routes and lost-item regain** |
| L9 | drops | npc drop table, rates, always-drops, quest-only drops | wiki 2011 drop tables, Void `*.drops.toml` (270), recordings | none. **Add** |
| L10 | combat | npc stats, attack styles, aggression, poison, max hit, weaknesses | cache npc params, wiki infobox monster | none. **Add** |
| L11 | dialogue | every line, speaker, expression, branch, conditions | recordings > Void > 289 (wiki is a lead only) | done (Void match or unknown) |
| L12 | messages | every `mes` and game message, with its trigger | recordings, Void, wiki quotes | partial (wiki quotes). **Add every `mes` in the universe** |
| L13 | interfaces | each interface opened (`if_open*`), components, static text (if3), dynamic text set by script, buttons and their effects | cache if3 (top for layout and static text), recordings for dynamic content | none. **Add** |
| L14 | animation, gfx, sound | seq/spotanim/synth/jingle per action | cache ids (exist), recordings (right one used) | none. **Add the ids used; recordings confirm** |
| L15 | timing | queues, timers, softtimers, delays, respawn ticks, cutscene camera | scripts, recordings (frame counts) | none. **Add from scripts; recordings settle it** |
| L16 | edge cases | full inventory, logout mid-step, death in area, teleport out, multi-way combat, item lost/dropped, wrong order of steps | wiki (lost items, deaths), Void, recordings | none. **Add a fixed checklist per category; each item becomes a fact (unknown until sourced)** |
| L17 | rewards and unlocks | XP, items, QP, lamps, unlocked areas/shops/teleports/music, varps set at completion | cache (QP, varps), wiki | XP, items, QP. **Add unlock varps and music** |
| L18 | links | required for, diaries/tasks, other features reading this feature's vars | scripts (other files reading its varps), wiki | wiki "required for". **Add the code readers** |
| L19 | music and areas | music tracks unlocked, area triggers (multiway, wilderness, safe zones) | cache (`all.area`, `a*.jm2`, songs), wiki music pages | none. **Add** |

## 3. World specs vs feature specs
Spawns, ground items, drops, shops and combat stats belong to the world, not to one quest. They go in their own specs:
- `docs/spec/647/world/<mapsquare>.toml` holds locs, npc spawns and ground items;
- `docs/spec/647/npcs/<npc>.toml` holds combat stats and drops;
- `docs/spec/647/shops/<inv>.toml` holds stock.

A feature spec points at those specs (`see = "world/m50_50#npc-12"`) instead of copying them. That way each fact is written and checked once, and every feature that uses the element shares the result.

## 4. Coverage rule (enforced by spec_check)
- Each category has a list of required layers (the table above).
- For each element in the universe, each required layer must have at least one entry, even an `unknown` one. A missing entry is an **error**, not a warning.
- The checker prints a matrix of layer × status counts for each spec. A spec counts as done only when it has no unknowns or conflicts in its required layers and every non-cache fact has an `ok` check.

## 5. What costs tokens
- Writing all of this costs nothing: the extractors are scripts.
- Cache facts are settled and are never sent to an agent.
- Wiki and Void facts go to Haiku 5.5 in briefs of about 10 (`verify_brief.py --model haiku`), each prompt under 100k tokens.
- Recordings (dialogue, messages, interfaces, timing) go to Sonnet 5.5 (`verify_brief.py --model sonnet`); yt-dlp was approved 2026-12-04.
- The pilot measures the cost per verified fact before any rollout.

## 6. Order
1. Universe builder, and the coverage rule with its matrix (so gaps show up first).
2. L4 vars/persistence, L3 stages, L7 locs, L12 messages and L13 interfaces, all from code and cache, for the 41 quests that have scripts.
3. World specs (L5 and L6) from `n*`/`o*`, Void and 289, plus the wiki for ground items.
4. L9 drops, L10 combat and L8 obtain routes in npc specs.
5. The L16 edge-case checklists.
6. Skills, then minigames, then systems.
7. After each step: regenerate, check, then run the verify pilot on 2 specs and measure.
