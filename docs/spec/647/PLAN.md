# Spec everything in 647 (May 2011)

Tyler, 2026-12-07: "I want every single feature, every click, every example, every interaction a user can possible take and its permutations to be documented, researched, proven, and speced out entirely."

Purpose: a builder or tester agent opens one spec and gets the 2011 answer, its proof, and where our code does it (or that it doesn't). It never re-researches, and it never passes something without checking the data.

Rules for the spec format, sources and statuses: `.claude/skills/feature-spec/SKILL.md`. Layers per element: `COVERAGE.md`. This file covers what gets specced, by which generator, in what order, and what "done" means.

## 1. Categories and files

| category | file per | generator | universe from |
|---|---|---|---|
| quest | quest | `gen_spec.py` (done, 190) | quest block, master varp, quest folder |
| item | obj group (`items/<group>.toml`: weapons by weapon type, armour by slot, food, potions, runes, tools, ...) | `gen_items.py` | every obj in `all.obj` except cert/lent/placeholder copies |
| npc | npc family (`npcs/<family>.toml`) | `gen_npcs.py` | every npc in `all.npc` that is spawned, scripted or has ops |
| loc | handled per mapsquare in world specs, plus `locs/<category>.toml` for shared loc types (doors, ladders, stairs, banks, ...) | `gen_world.py` | `all.loc` and `maps/` |
| spell, prayer, combat | `spells/<book>.toml`, `prayers/prayers.toml`, `combat/<topic>.toml` (styles, special attacks, poison, ...) | `gen_spells.py` | spellbook and prayer interfaces, enums, structs, dbrows, scripts |
| interface | interface (`interfaces/<name>.toml`) | `gen_interfaces.py` | every `interfaces/*.if3` |
| skill | skill (`skills/<skill>.toml`) | `gen_skills.py` | skill folder, objs/locs/npcs with the skill's params, wiki training pages |
| shop | inv (`shops/<inv>.toml`) | `gen_shops.py` | `all.inv` shop invs and their shopkeepers |
| system | system (`systems/<name>.toml`: bank, GE, trade, duel, clans, friends, ignore, death, login, logout, options, music player, emotes, run energy, ...) | `gen_systems.py` + hand research | folder, interfaces, varps, varcs, dbtables |
| minigame, area, activity, random_event, holiday | one each | `gen_activities.py` + hand research | area, folder, npcs/locs placed there |
| world | mapsquare (`world/m<x>_<z>.toml`) | `gen_world.py` | every loc, npc spawn and ground item in the square |

## 2. "Every click": the `[[interactions]]` table
Tyler, 2026-12-07: "And I mean everything, if a user can click on it and something happens, we must have a script for it."
So the universe of clicks comes from the cache and the client, not from our scripts. Anything clickable that did something in 2011 gets an entry, whether or not we handle it. Each entry whose `impl_gap` is set is a build task. The build waves after the specs work through those tasks until every one has a handler.

Each spec lists one `[[interactions]]` entry per thing a player can do with its elements, and one more per condition branch that changes the outcome:
- every op of every obj (held `iop1-5`, ground `op1-5`), npc (`op1-5`), loc (`op1-5`) and player op;
- every interface component that has an op or button;
- every use-item pair the scripts handle (`opheldu`, `opnpcu`, `oplocu`, `opobju`), plus the default "Nothing interesting happens." for the rest;
- every condition branch a handler checks (level too low, item missing, inventory full, members on a free world, quest stage, ...), each as its own entry: `action = "op1 Chop down (Woodcutting below 15)"`.

Fields: `element` (`obj:x`, `npc:x`, `loc:x`, `if:<interface>:<component>`), `action`, `outcome` (what 2011 did), `sources`, `status`, and `impl` (handler `path:line`) or `impl_gap` (why there is none). A generator always knows the handler, so `impl`/`impl_gap` is never empty. The 2011 `outcome` starts `unknown` until a source is attached.

## 3. Data rules (`spec_rules.py`)
Cache/code checks that catch what a PR test misses. Each failing element becomes an `IMPL GAP` or `IMPL BUG` fact in its spec. The first rules:
1. Every weapon with an attack bonus has an attack animation (otherwise it punches: 119 on 2026-12-07).
2. Every npc with combat stats has attack, block and death animations that belong to its skeleton. Done by `gen_npcs.py` with `skelmatch.py`: an npc that fights (hitpoints set, or an Attack op) and lacks an anim param plays the default seq, and that seq's skeleton base must match the model's.
3. Every op shown in the cache has a handler (script or engine), or the default handler is the 2011 behaviour.
4. Every shop inv has a shopkeeper whose op opens it.
5. Every spell has its runes, level, xp, animation and graphic set.

## 4. Sources (best first; `sources-2011` skill)
1. The 647 cache (settled, no tokens).
2. Dated recordings with a known video id.
3. Wiki mirror revisions on or before 2011-05-23 (`wiki_rev.py`, cache `~/.cache/majula-spec/`).
4. Wayback, RuneHQ, dev blogs, forums with dates.
5. Void (634) and 289: gap only.
Values from Void, OSRS or a guess are never treated as 2011. They go on `REVIEW.md` for Tyler.

## 5. Token budget
- Generators write everything that can be derived: zero tokens.
- Cache facts are never sent to an agent.
- Haiku checks wiki/text facts in briefs of ~10 (`check_specs.py --model haiku --jobs 3`).
- Sonnet only for recordings and for settling conflicts.
- Opus reads counts lines and IMPL GAP/BUG lists only.
- At most a handful of agents at once (WSL 16 GB; one cargo job at a time; generators are Python only).

## 6. Order
1. Foundation: this plan, `speclib.py`, checker support for every category and `[[interactions]]` (this PR).
2. Generators, one PR each, in parallel: items, npcs, spells/prayers/combat, interfaces, world.
3. Then skills, shops, systems, activities.
4. `spec_rules.py` and the data-rule gaps.
5. Verification runs (Haiku, then Sonnet) until every non-cache fact has a check.
6. `REVIEW.md` (non-2011 values) and the coverage report for Tyler.

## 7. Done means
For every category: every element in its universe has a spec entry; every interaction has `impl` or `impl_gap`; no `conflict`; every `unknown` says what would settle it; every non-cache fact has a check in `.checks.toml`. `coverage.py` prints the counts per category; when they are all green, the programme is finished.
