---
name: feature-spec
description: Write or update a 647 feature spec (docs/spec/647/<category>/<feature>.toml), a sourced, scored list of every fact a feature needs (steps, dialogue, varps, spawns, messages, interfaces, rewards). Use before building or proving any 647 content, and when a builder or tester needs the facts for one feature.
---

# Feature specs (647, May 2011)

A spec says what 2011 did for one feature, fact by fact, and which sources prove each fact.
Builders and testers work from the spec (or a slice of it), not from re-researching.
Nothing goes in a spec that no source supports: a fact without a source is `unknown`, never a guess.

## Where
- `docs/spec/647/<category>/<feature>.toml`, category = quests, skills, minigames, tasks, transport, shops, ...
- `[feature] id` is the roadmap row id (e.g. `quest-cooks-assistant`).
- Example: `docs/spec/647/quests/cooks_assistant.toml`.

## Which sources count
Use the ranking in the `sources-2011` skill. In a spec each source has a `kind`:

| kind | what | needs |
|---|---|---|
| cache | the 647 cache (`content/647/scripts/_unpack/all.<file>`) | `ref = "<file>:<key>"`, e.g. `obj:cook_egg` (checked to exist) |
| recording | a dated video | `ref` = video id (or `"unknown"`), `date`, `url`; timestamps go in the fact's `note` |
| wiki | the 2011 wiki mirror | `ref` = "Title, revid N", `date` = the revision's date, `url` = `http://138.197.104.72:8090/index.php?oldid=N` |
| wayback, runehq, devblog, forum | dated web pages | `ref`, `date`, `url` |
| void | ~/src/void (634), gap fill only | `ref` = path at a commit |
| 289 | the 289 tree | `ref` = path |

Dated kinds must be on or before `build_date` (2011-05-23). A later source needs `date_ok = "<why it still shows May 2011>"`.
Get wiki revisions with `scripts/wiki_rev.py "<Title>"` (newest revision before the cutoff; `--meta` for id and date only).

## Status: the consensus rule
Each `[[facts]]` and `[[dialogue]]` entry has a `status`. The checker computes it from the sources and fails if they disagree:

| status | when |
|---|---|
| settled | a cache source, or a recording with a known video id, or 2+ different dated kinds that agree (e.g. wiki + Wayback; two wiki pages are one kind) |
| single | one dated kind only |
| gap | only Void or 289 (allowed, cited, flagged) |
| conflict | sources disagree. List each side in `[[facts.alternatives]]` (claim + sources). It blocks the build until settled. |
| unknown | no source. `sources = []`, and `needs` says what would settle it. |

For dialogue, the text comes from a recording first, then Void, then 289. The wiki is only a lead (sources-2011).
For `single` and `gap` facts, `needs` says what source would settle it.

## Entries
```toml
[[facts]]
id = "reward-xp"
section = "rewards"          # requirements steps dialogue varps items npcs locs spawns messages interfaces rewards journal other
claim = "300 Cooking XP."
sources = ["wiki-quest", "rec-A-JAsglDtjE"]
status = "settled"
impl = "content/647/scripts/quests/quest_cook/scripts/quest_cook.rs2:252"   # optional: where the code does it
note = "..."                  # timestamps, caveats, IMPL GAP / IMPL BUG findings
needs = "..."                 # what would raise the status

[[dialogue]]
id = "cook-001"
speaker = "cook"              # npc debugname, player, choice, mesbox, objbox
expression = "sad"
text = "..."
branch = "label,cooks_assistant_start"
impl = "path:line"
sources = ["void-cook"]
status = "gap"
```
- Cache-held data (names, examines, ops, params) is not copied; a fact points at the cache key.
- Where the code differs from the spec, write `IMPL GAP:` (missing) or `IMPL BUG:` (wrong) in `note`. These become the build work.

## Steps
1. Find the cache keys (quest, varps, objs, npcs, locs) in `_unpack/all.*`.
2. Pull the wiki revisions before the cutoff for the feature and its items, npcs and locs.
3. Find recordings (recordings-matrix skill) and note timestamps.
4. For existing code, `scripts/extract_dialogue.py --source <void-id> --status gap --npc <npc> [--recording <rec-id>] files...` prints `[[dialogue]]` stubs. Check every stub against the sources before keeping it.
5. Write the facts, then run `python3 .claude/skills/feature-spec/scripts/spec_check.py <spec>`. It exits 2 on any broken rule. The project hook runs it after each Write/Edit of a spec.
6. Hand off: the counts line from the checker, plus the list of IMPL GAP / IMPL BUG notes.

## Checking someone else's spec
A fresh agent samples 10 facts (all conflicts, then settled ones first), opens each cited source and confirms the claim. Record the result in the fact's `note` as `checked YYYY-MM-DD: ok` or what it found.
