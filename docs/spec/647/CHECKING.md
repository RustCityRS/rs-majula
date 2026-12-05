# Checking the 647 specs: pilot and cost

How spec entries get checked is in the feature-spec skill ("Checking a spec"). This file records
what the checking costs, measured on a pilot before running it on every spec.

## Routing
- **Haiku 5.5** checks entries whose sources are text only (wiki revision, Void, 289). Each
  prompt stays under 100k tokens, where Haiku's lower price applies.
- **Sonnet 5.5** checks entries that cite a recording, because it has to look at video frames.
- Entries sourced only from the cache are not sent: the cache is the game data itself.
- About 10 entries per agent, one brief per agent (`verify_brief.py --model haiku|sonnet`).

## Pilot, 4 December 2026
List prices (platform.claude.com pricing page, checked 4 December 2026), per million tokens:
Haiku 5.5 $0.10 in, $0.50 out, $0.01 cache read (prompts up to 100k); Sonnet 5.5 $2 in,
$10 out, $0.10 cache read.

| Spec | Model | Entries | Result | Cost | Per entry | Largest prompt |
|---|---|---|---|---|---|---|
| romeo_and_juliet | Haiku | 4 | 3 ok, 1 conflict (reward-qp) | $0.0061 | $0.0015 | 31k |
| imp_catcher | Haiku | 10 | 10 ok | $0.0109 | $0.0011 | 42k |
| imp_catcher | Sonnet (video crops) | 10 | 10 ok (d001-d010) | $0.1512 | $0.015 | 42k |

Notes:
- romeo_and_juliet reward-qp: Haiku chose the cache's 0 quest points over the wiki's 5 because the
  cache is game data. That is not a reason, so the entry was set back to "unresolved" by hand.
  The brief's conflict rule now says never to pick a side because of its source kind.
- The imp_catcher Haiku agent opened the full wiki page 5 times: the printed excerpt lines are
  too short for long `step-*` facts.
- `spec_check` on imp_catcher after the pilot: 20 checks ok, 0 bad, 0 errors.

## Estimate for every spec
| Model | Entries | Specs | Briefs | Estimated cost |
|---|---|---|---|---|
| Haiku | 3,654 | 175 | 443 | about $4.40 |
| Sonnet | 35 | 9 | 10 | about $0.53 |

About $5 at list prices for one checking pass over all 191 quest specs.

## Full Haiku run, 4 December 2026
Run headless on the Claude subscription with `scripts/check_specs.py --model haiku --jobs 3`
over all 191 quest specs: 3,564 checks appended for **$2.60** (the estimate was $4.40), about
$0.0007 per entry.

| Result | Count |
|---|---|
| ok | 3,548 |
| wrong | 116 |
| unresolved (conflict left open) | 11 |
| unsupported (source could not be opened or does not say) | 4 |
| alt-1 | 1 |

Most "wrong" results were a generator bug, not a 2011 fact: `gen_spec.py` dropped
`{{Skillreq}}` and `{{Questreq}}` lines from the wiki's requirements (68 step-walkthrough and
36 wiki-requirements results), and it merged the wiki's "Recommended" items into `items`. Both
are fixed: Skillreq renders as the template did ("25 Agility"), Questreq as the quest list
Template:Questreq showed for that quest (cited as a second source), and recommended items are
their own `wiki-recommended` fact. The specs were regenerated and the changed facts re-checked.

## Rechecks, 4 December 2026
Every non-ok result was read by hand. Most were generator or brief bugs, fixed in
`gen_spec.py` and `verify_brief.py`. After each fix the specs were regenerated, and only facts
whose claim changed, or whose check was a checker error, were checked again.

Generator fixes (`gen_spec.py`):
- links in step headings are stripped (`[[X|Y]]` → `Y`);
- the duplicate "Quest details" section is dropped;
- live price templates (`{{GEPrice}}`, `{{GEP}}`, `{{#expr}}`, formatnum) are shown as
  `[GE price]`, since they are not 2011 facts;
- a Skill clickpic that runs over several lines is read whole;
- `|extendedReq=` becomes its own `wiki-extendedreq` fact, and `wiki-requirements` notes where
  it differs from Template:Questreq;
- Template:Questreq bullets written as bare `*` are read as well as `:*` (Fairy Tale I lost
  Lost City before);
- nested Questreq bullets are written as "A (which needs B (which needs C)), D".

Brief fixes (`verify_brief.py`):
- for a Template:Questreq source, the quest's whole `#switch` entry is printed;
- one rule line explains the templates: `{{FloorNumber|N}}` is the (N-1)th floor (1 = ground
  floor), `{{Skillreq|Agility|25}}` is "25 Agility", Questreq nesting reads "which needs", and
  `[GE price]` matches any live price template.

Cost of the rechecks: $1.11 + $0.33 + $0.004 + $0.47 + $0.014 + $0.003. **Haiku total for the
whole pass: about $4.53.**

Results now (the latest check of each fact whose claim has not changed since):

| Result | Count |
|---|---|
| ok | 3,619 |
| unresolved (the sources disagree) | 11 |
| wrong | 1 |
| alt-1 | 1 |

- **wrong:** haunted_mine `wiki-items`. The page contradicts itself: the crate is "west of the
  Level 3 water valve" (line 35), but lines 98 and 139-141 put the valve and the chisel on
  level 4 (revid 536696).
- **unresolved:** black_knights_fortress `wiki-start` (2nd vs 3rd floor), digsite_quest
  `message-6` and `message-7` (two wordings on one page), fairy_tale_part_3 `wiki-kills` (Orks
  level 56 vs 54), in_aid_of_the_myreque `wiki-start` (ladder vs trapdoor), monkey_madness
  `wiki-items` (Karamja-only monkey bones vs any), perils `wiki-items` (2 planks of one type vs
  any), quest_187 and romeo_and_juliet `reward-qp` (cache vs wiki), scabaras (700 vs 500
  damage), while_guthix_sleeps `wiki-requirements` (extendedReq vs Template:Questreq).

In 8 specs (a_first_resort, devious_minds, kennithsconcerns, roving_elves, searchformyreque, shilo_village,
undergroundpass, wanted_quest), Haiku split a requirements list into made-up fact ids such as
`req-quest-biohazard` (204 checks). They were removed; each real fact also had its own check.
`check_specs.py` now rejects a check unless its fact id and `claim_hash` match an entry in the
spec.

Older checks of a fact whose claim has since changed (689) stay in the `.checks.toml` files as
history. They no longer count, because their `claim_hash` no longer matches the claim.

## Sonnet pass on recordings, 4 December 2026
Only imp_catcher has extracted video frames (`rs-majula-refs/specs/imp_catcher`), so it is the
only spec Sonnet can check against recordings. The other 8 specs that cite recordings
(cooks_assistant, demon_slayer, dragon_slayer, ernest_the_chicken, princeali_rescue,
rune_mysteries, sheep_shearer, vampire_slayer) wait for their frames.

imp_catcher: 16 entries, all ok, for $0.51. One first came back "wrong": d010 also cited void,
whose menu is "Start the Imp Catcher quest?" with Yes. / No. Three 2011 recordings show the
claimed options, so void was dropped from d010's sources (the note still names it) and d010 was
checked again: ok.

### Demon Slayer and Dragon Slayer, 5 December 2026
Frames and matches files now exist for both (`rs-majula-refs/specs/<quest>`,
`recordings/matches/<quest>.tsv`).

- **demon_slayer:** 8 videos, 2010-12-16 to 2011-04-20. Sonnet checked 146 entries ($3.28),
  then 4 more after fixes ($0.20). Every line Sonnet called wrong was an OCR false match: the
  video shows other words. Each was checked by eye and added to `reads.tsv`, so it now stands as
  a conflict with the video's wording. Fixes: "Thank you." sightings were the sewer menu's "No,
  thank you." (dropped); "Hello young one." was an OCR miss of d126 "Hello, young one.", not a
  variant of d130. Now settled 137, single 17, gap 110, conflict 17, unknown 21.
- **dragon_slayer:** xvNXbnxjPg4 (2011-01-18). Sonnet checked 81 entries ($1.07): 76 ok,
  3 unsupported (they cite recordings with no video id), d145 conflict (Duke Horacio says
  "braver adventurer", void says "braver man"), d237 "Their names were:" has no colon in the
  video (kept by the fullest-punctuation rule, the note says so).
- **gen_spec.py:** when the fullest-punctuation rule keeps the spec's own wording, the videos
  that show the same words with less punctuation stay as sources. Before, they were dropped and
  the line fell to "gap".
- **recording_matches.py:** an eye read keeps a sighting under the OCR minimum; a canon row
  `vNNN` is another wording of `dNNN`.
- imp_catcher d010 keeps void out of its sources by hand (see above); a regeneration puts it
  back, so redo that edit after regenerating.

Sonnet total so far: $0.51 + $3.28 + $0.20 + $1.07 = about $5.06.

### Cook's Assistant, 5 December 2026
cooks_assistant is a hand-written spec (gen_spec does not regenerate it), so the matches were
applied with the same rules by a one-off script: a video showing the spec's words becomes a
source; other words become `[[dialogue.alternatives]]` and a conflict; punctuation-only
differences take the fullest punctuation. 21 recording sources were added.

- **Videos:** 44 (2010 and 2011). 435 sightings of 57 lines. riJs6mSBato is cropped at the
  bottom, so its last dialogue line is often cut.
- **Sonnet:** 65 entries ($2.12), then 3 after fixes ($0.20).
- **Fixes in the frames work:** the cook's opener "What am I to do?" (void Cook.kt:27) was read
  as a variant of another line; it is now its own line, cook-073. 131 junk "," endings from the
  font reader were blanked. 56 frames were read by eye and added to `reads.tsv`, mostly where
  OCR had credited a video with the spec's wording when the frame shows other words.
- **New lines:** cook-073 "What am I to do?" (void and 11 videos; the code skips it) and
  farm-051 "Hmm. I should probably ask that lady downstairs how I can make extra fine flour."
  (5 videos, not in void or the code).
- **Footage against void:** Gillie without "the Milkmaid"; lowercase "top-quality"; "for Duke
  Horacio" (the spec's "foe" was a typo); "Hello, adventurer."; "grain" and "RuneScape" where
  void says "wheat" and "Gielinor", in 2010 and 2011 videos alike; the miller's 4-option menu
  has no "Who are you?" (farm-025); "got so far; please get the rest quickly." (cook-050);
  "First, you need" (farm-016).
- **Sonnet misreads:** farm-003 and farm-026 came back "wrong", but those frames are menus just
  after a click, with the clicked option shown as "Please wait...". They do not disprove the
  spec's menus; the spec is unchanged for them.
- cook-014 "I know I'm doomed." stays on void alone: the video line first matched to it is the
  opener, cook-073.
- reward-range, reward-scroll and reward-task stay unsupported: the only video for them
  (A-JAsglDtjE) is too blurry to show them.

Sonnet total so far: about $5.06 + $2.12 + $0.20 = about $7.38.

### Ernest the Chicken, 5 December 2026
- **Videos:** 6, from 2010-12-28 to 2011-05-04 (Z92YzWbiVCM, dWENddArDx0, 7DRn18abcC0,
  Ldufe8pknAE, slL0wSpwCWQ, sbY-Uq0JI4M). 169 sightings of 35 lines.
- **Sonnet:** 36 entries ($1.29), then 3 after fixes ($0.18).
- **gen_spec.py fix:** the fullest-punctuation rule now counts punctuation marks only. Before,
  the space after "..." counted as punctuation, so "... and" beat "...and".
- **d019 (the video shows other words):** 7DRn18abcC0 at 107s shows "Oh, I dunno. She could
  have free eggs for breakfast every morning." The code and void have "Ooh I dunno.|She could
  have free eggs for breakfast." OCR had credited the video with the spec's wording; an eye
  read fixed that, and d019 is now a conflict.
- **d061 dots spacing:** void has "... and a lot of dead fish." and 6 videos show "...and a lot
  of dead fish."; this differs only in a space, so it stays a conflict for the owner.
- **Void left out by hand:** d010, d013 and d014 drop void from their sources (the note gives
  void's text). Void has "Ah Ernest, top notch bloke. He's...", "Ernest is a chicken...?" and
  "or at least"; 5 or 6 videos each show the spec's "Ah, Ernest - top notch bloke - he's...",
  "Ernest is a chicken?" and "or, at least,". Rechecked: 3 ok. A regeneration puts void back,
  so redo this edit after regenerating.
- **Footage the spec lacks:** the manor door sign "There's a sign on the door that says:" /
  "Adventurers beware: Going in doesn't mean you'll come out again.", and the menu "Do you
  want to go in?" with "Yes." / "No.".

Sonnet total so far: about $7.38 + $1.29 + $0.18 = about $8.85.
