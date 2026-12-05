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

### Script fixes, 5 December 2026
These apply to every quest; all 191 quests were regenerated as a trial, and only the quests
below changed.
- **Header menus:** gen_spec.py now reads `~p_choiceN_header` menus. Before, every titled menu
  (29 script files) was missing from the specs. The title goes into the note, not the options.
  New menus: Prince Ali 5 (Ned's and Aggie's dyes), Dragon Slayer 4, The Tourist Trap 2, Rune
  Mysteries 1 (the Wizards' Tower teleport "Yes, please." / "No, thank you."), Jungle Potion 1,
  Pirate's Treasure 1, The Restless Ghost 1, The Knight's Sword 1, Sheep Shearer 1 (Fred's
  "I'm looking for something to kill." / "I'm lost." / "I'm looking for work."). Ids after a new
  menu move up, and the checks were carried to the new ids (same check count per quest as before).
- **Tags in the state matrix:** colour tags are stripped before matching (Rune Mysteries d045
  and d052).
- **Rejected reads:** a `reads.tsv` row with "-" as the seen text records a frame that was
  looked at and does not show the line; the matcher no longer credits it.
- **Speaker keying:** sightings are keyed by speaker and text, so the same words from two
  speakers are no longer mixed up (Prince Ali d074 and d259). A `canon.tsv` row with speaker
  "-" (narration and hand-written rows) counts for any speaker; this also stopped narration
  lines being counted twice.
- **text_gender:** lines with a male and a female form keep both (Dragon Slayer, Heroes' Quest,
  Shield of Arrav, Witches' House, Prince Ali).
- **No backing for the code's wording:** when no source shows the code's text, the videos decide
  among themselves: one wording, or punctuation-only variants where one has more marks, wins,
  and the note says "IMPL BUG: code has ..., which no source shows" (Prince Ali d266).
- **Upload dates:** a second frame folder for the same video (`20110228z_Go0RZkE-Nfc`) gave the
  date "2011-02-28z"; the matcher now reads only the 8 date digits.

### Prince Ali Rescue, 5 December 2026
- **Videos:** 5, from 2011-01-05 to 2011-04-22 (ZO3Fg8GlItE, DyoClblGcdY, ZRNUmNecLm8,
  erDLHwe4XWw, I7lbQxahe_w). 138 lines seen; the other lines were not in any video.
  3 videos were dropped.
- **Sonnet:** 78 entries ($1.74), 37 after fixes ($1.10), 3 more ($0.23). Total $3.07.
- **d074, set by hand:** Osman says "You have the skirt. Good." (erDLHwe4XWw 512.6s, void
  Osman.kt:245). IMPL BUG: the code gives Osman Leela's line "You have got the skirt, good."
  (d260; Leela says it in DyoClblGcdY 51.6s and I7lbQxahe_w 137.7s).
- **d139/d140:** ZO3Fg8GlItE 435s shows "my beer, I'll" with a comma; void has a full stop.
  One low-resolution video, so it stays a conflict.
- **d265/d266:** the videos show "...I heard that there's a good rope maker around here."
  (ZRNUmNecLm8, DyoClblGcdY); settled by the no-backing rule, with an IMPL BUG note.
- **d195/d196 and d343/d348 not seen:** the frames show only these menus. Lady Keli:
  "I should not disturb someone as tough as you." (no ", great lady"). Ned: "How did you get
  back from Crandor? | Ned, could you make other things from wool? | Yes, I would like some
  rope. | No thanks, Ned, I don't need any | Talk about Vampire Slayer." and, in another video,
  the same with "Anything interesting happening in Draynor Village?" and no Crandor option.
- **d276:** handled by the speaker-keying fix.
- **d316:** its only source, rec-unknown-2011-05-04, has no frames here; unconfirmed.
- **d203 and d351:** the videos end these with a full stop the code lacks (IMPL BUG, fullest
  punctuation).
- **Not eye-read:** 33 lines where the font reader missed only the end mark.

### Rune Mysteries, 5 December 2026
- **Videos:** 7, from 2010-12-08 to 2011-05-22 (a1bmIWa1cAQ, KtNe7uqe7UE, Qlz3PaTlkpY,
  s6vmAd7beqE, vgl0mUrtazw, NBvmMylvOY8, VIE8MXrw-7M). 68 lines seen, no wording conflicts.
  Dropped: UHl3x3SPKuI (before the Task System) and RoUqU6aAA5A (text over the dialogue).
- **Sonnet:** 59 entries ($2.52), then 2 rechecks ($0.26). Total $2.78.
- **New menu:** the Wizards' Tower teleport (see Script fixes).
- **d052 not seen:** the videos show "The Duke hands you a talisman." with only "talisman" in
  blue; the spec's line is no longer credited to them.
- **d083, void left out by hand:** void Aubury.kt:66-68 words this line differently, and the
  6 videos agree with the spec. Rechecked: ok. A regeneration puts void back.
- **d140/d141:** the page break moves with the length of the player's name (3 videos each way).
  Both are right; the wording does not change.

### Sheep Shearer, 5 December 2026
- **Videos:** only IyyPb7PxYYE (2011-02-09, a phone filming a screen). 14 of 100 lines seen,
  no conflicts. SReRdd6rTAs was dropped: its footage is from before black wool and the Task
  System.
- **Sonnet:** 18 entries ($0.36), then 2 ($0.13). Total $0.48.
- **d060:** the video may end this line with "!"; not clear enough to use.

### Vampire Slayer, 5 December 2026
- **Videos:** 5, from 2011-02-28 to 2011-05-04 (Go0RZkE-Nfc, B_nSzV6UA4A, 3Njsq2Iydc4,
  LJsjL-Lu9cQ, 8rnPUf2QQv4). 54 lines seen. JZq3XNucBwE has frames but no matched lines.
- **Sonnet:** 54 entries ($1.34).
- **d055, set by hand:** "...with you; vampires ... smell garlic." The clearest frames
  (3Njsq2Iydc4 93.9s, LJsjL-Lu9cQ 88.1s) show the semicolon and full stop; 8rnPUf2QQv4 shows
  the semicolon; B_nSzV6UA4A (blurrier) shows a comma. A comma and a semicolon tie under the
  fullest-punctuation rule, so 3 videos of 4 decide. A regeneration makes it a conflict again.
- **d011 conflict:** "I don't know, I just moved here with my wife." has a comma in 3 videos
  (2011-02-28, 03-18, 04-21) and a semicolon in 8rnPUf2QQv4 (2011-05-04) and the code. Either
  Jagex changed it near May 2011 or one reading is wrong; left for the owner.

### Hand edits a regeneration undoes
imp_catcher d010; ernest_the_chicken d011, d014, d015 (d010, d013, d014 before Script fixes
3); rune_mysteries d091 (was d083); princeali_rescue d075 (was d074); pirates_treasure d118. Redo them after any
`gen_spec.py --force` of those quests.

Sonnet total so far: about $8.85 + $3.07 + $2.78 + $0.48 + $1.34 = about $16.52.

### Punctuation ties: the later video wins, 5 December 2026
The owner's rule: "Prefer the later videos, and or fixed punctuation please. Why would jagex
remove punctuation? Unless you find patch notes, relating to these items." gen_spec.py now
ranks same-words variants by number of marks, then by the latest video date. Void and the code
are undated, so a video beats them on a tie. This settled 5 conflicts:
- vampire_slayer d011: "I don't know; I just moved here with my wife." (the 2011-05-04 video
  and the code; earlier videos show a comma);
- vampire_slayer d055: now settled by the rule, so it is no longer a hand edit;
- demon_slayer: Sir Prysin's "...right outside the castle." and "...treat it with respect."
  (videos have a full stop, void "!");
- ernest_the_chicken d061: "...and a lot of dead fish." (6 videos; void "... and");
- princeali_rescue d140: "my beer, I'll keep it for myself." (ZO3Fg8GlItE; void a full stop).
No patch-note search was done for these lines. Sonnet rechecked the 4 changed entries: all ok
($0.23). The old Sonnet results on vampire_slayer d011 and d055 stay: they describe the same
frames, which the rule now decides.

Sonnet total so far: about $16.52 + $0.23 = about $16.75.

### Script fixes 2, 5 December 2026
- **`~chatnpc_specific` and one-line wrapper procs.** gen_spec.py now reads lines spoken
  through `~chatnpc_specific(npc, ...)` and through small procs that only pass their text on
  (Goblin Diplomacy's `~gobdip_wartface`). Lines it now finds: black_knights_fortress 66→81
  entries, demon_slayer 276→280, eadgars_ruse 4→5, plague_city 3→4, watchtower 11→12,
  goblin_diplomacy 15→70.
- **`~mesbox_np`** is read and filed as a mesbox: Goblin Diplomacy +2 (the changing room),
  Unstable Foundations (tutorial_3) +7 (uf_exit.rs2, uf_freedom.rs2).
- Inserted entries renumber the ids after them; the existing checks were carried to the new
  ids (tutorial_3 102 ids, goblin_diplomacy 2). All the quests above have errors=0.
- **demon_slayer:** one stale check (old d264) described "Now, what was that incantation
  again?" before the script found that line. It sits on a conflict entry and changes nothing.

### Restless Ghost, 5 December 2026
- **Videos:** 6, uploaded 2010-12-05 to 2011-05-22 (8YVBu1PJjuo, VEmdaT-h17w, b-anv2ZiIsU,
  cSkamYkNwQA, MNjXZqchIuE, wF-YAXF6z6c). OCR credited Void's wording to frames that show other
  words, so 64 lines were read by eye instead.
- **18 conflicts:** every 2011 video shows newer wording than Void, for example "What has he
  got himself into this time?", "Father Urhney gives you an amulet.", "It is a ghostspeak
  amulet.", "What's the problem?" and a lower-case "why". The spec keeps both readings; the
  16 "wrong" checks are Sonnet saying the Void claim does not match the frames.
- **Missing from the spec:** MNjXZqchIuE 161.27s shows a 3-option menu: "Yep. Now, tell me
  what the problem is. | No, you sound like you're speaking nonsense to me. | Wow, this amulet
  works!". The code has no such menu.
- **Sonnet:** $1.40 + $0.13 = $1.53.

### Goblin Diplomacy, 5 December 2026
- **Videos:** 2b-QI7RNkj0 (2010-03-15), MmuQ3ml4C3g (2010-12-19), 3cgSffVrLjA (2011-02-04).
  bCX94xiPleg has the same wording, but its end marks are too blurred to read, so it was
  dropped rather than guessed.
- **Window:** the earliest video is 14 months before the build date; lines seen only there are
  marked as such by their dates.
- **d016:** the 2010-03 video shows General Wartface saying it; the later two show General
  Bentnoze. The 2010 sighting is dropped, so the spec follows the later videos.
- **Seen but not in the code:** Wartface "Shut up!" / "SHUT UP!", Bentnoze "All goblins should
  wear red armour!".
- **Changing room:** the 2 new mesbox lines cite a 2011-06-14 recording (jxkBytyfG-U) in the
  code comment, which is after the build date. They stay "unknown".
- **Now:** 92 entries, 73 checks ok, 0 bad. Sonnet $1.61 + $0.23 + $0.09 = $1.93.

### Witch's Potion, 5 December 2026
- Whether it was still a miniquest in May 2011, and the date it changed, are not settled. Some
  of its lines are not in any canon source.
- **Video:** one, cuYC6VjUrKk (2011-04-25). At 38.51s it shows only the menu, and at 40.11s
  the player picks "I am in search of a quest.", so the d003 sighting ("I've heard that you
  are a witch.") was dropped. d003 is now a gap (Void only).
- **Now:** 54 entries, 25 checks ok, 0 bad. Sonnet $0.37.

Sonnet total so far: about $16.75 + $3.89 (the three quests above and Demon Slayer's $0.06)
= about $20.64.

### Squire Quest (The Knight's Sword), 5 December 2026
- **Videos:** 6, from 2010-11-15 to 2011-05-04 (1UnmFBDs0mc, R2eCnEPg-ng, 6o9Mlo72dVM,
  fB1XS6KVKUY, tz7LNBy-Lqg, lM6IxO8W1kg). 1Un and R2e are from before the Task System.
  fB1 is the same footage as 6o9, so it is not a separate witness. 17 uploads from 2008 to
  October 2010 were not used.
- **Sonnet:** 73 entries ($2.04), then 1 recheck ($0.10). Total $2.14.
- **d063 (the videos show other words):** all 4 videos show "I've found an Imcando dwarf but
  he needs a picture of the sword before he can make it." (R2e 222.29s, lM6 199.17s,
  1Un 244.51s, read by eye; fB1 63.74s has the same words but a blurred end mark). The code has
  "I have found" (IMPL BUG note in the spec).
- **d060 not seen:** the frames credited to the player's "No. I've got lots of mining work to
  do." are the menu, whose option reads "No, I've got lots of mining work to do." with a comma.
  Those sightings were dropped; d060 is now unknown.
- **d118, an open question:** every video shows Thurgo's "DEFINITELY" with its letters spread
  out ("D E F I N I T E L Y"); void and the code have it unspaced. Whether these are typed
  spaces cannot be measured from these frames, so the spec is unchanged.
- **d119:** lM6IxO8W1kg 323.37s shows no full stop after "find it"; the other videos do not
  show this line. Fullest punctuation keeps the full stop.
- **Not in the spec:** lM6 251-262s shows Sir Vyvin's "Can I just distract you for a minute?"
  talk. It is in `areas/area_falador/scripts/sir_vyvin.rs2`, outside the quest folder that
  gen_spec reads.
- 12 lines in 6o9 and fB1 are too blurred to read their end marks; nothing was taken from them.

### Shield of Arrav, 5 December 2026
- **Videos:** 3 (LhbN1Qi39D4 and TSNR-A0LI8s, 2011-02-28; UgONltQDj38, 2011-03-02). 112 of
  293 lines seen, all with the spec's words and end marks. G4_QcBp4pGw (2011-04-24) is an
  advert and was dropped.
- **Sonnet:** 115 entries ($2.23). 128 checks ok.
- **d178 not seen:** LhbN 222.08s shows this text only as an unclicked menu option, so the
  sighting was dropped; d178 is now unknown.
- **Seen but not placed:** "Thanks, I'll try that!" (TSNR-A0LI8s 72.94s) and Straven's
  "Well?" (UgONltQDj38 504.36s). The spec's nearest lines (d220 "Thanks for the help!", d224
  "Hmm...") may or may not be the same box; the frames do not say, so both are left out.

Sonnet total so far: about $20.64 + $2.14 + $2.23 = about $25.01.

### Black Knights' Fortress, 5 December 2026
- **Videos:** 3, all from 2010 (mja2dVaw-KI 2010-09-05, p13t5WklQgc 2010-10-27,
  h9UUpHInkLY 2010-11-02). No 2011 video of the quest was found; the 2009 videos were not used.
  43 of 81 lines seen, with no word differences except d081 below.
- **Sonnet:** 43 entries ($0.92), then 1 recheck ($0.12). Total $1.04.
- **d081 (the videos show other words):** all 3 videos show "Sir Amik hands you 2500 coins."
  with no comma in the number (mja 200.87s, p13t 223.92s, h9UU 493.66s, read by eye). The code
  has "2,500" (IMPL BUG note in the spec).
- **gen_spec fix:** `bare()` now keeps a comma between digits, so "2,500" against "2500" is a
  word difference, not a punctuation one. Before this, fullest punctuation picked the code's
  "2,500". Dragon Slayer, the only other spec with such a number, is unchanged.
- **d029 and d061 not seen:** the frames credited to the player's "No, I'm not ready to do
  that." (mja 53.92s) and "Okay, I won't." (mja 133.70s, p13t 153.08s) are the Select an Option
  menu; the next frames show the other option being said. Those sightings were dropped; both are
  now unknown, and the IMPL BUG notes they carried are gone.
- **Not seen:** the guard lines at the fortress entrance (d041-d058) are in no video.
- **Not in the spec:** the dossier box "Infiltrate fortress... sabotage secret weapon... self
  destruct in 3...2.. ARG!" (p13t 69.16s, h9UU 162.43s).
- **wiki-start, open:** wiki revid 521738 (2011-05-20) puts Sir Amik on the "second floor" in
  the infobox and on the "3rd floor" in the prose. No other source settles it.

Sonnet total so far: about $25.01 + $1.04 = about $26.05.

### Pirate's Treasure, 5 December 2026
- **Videos:** 7, uploaded 2010-03-14 to 2011-04-26 (TeHwfc5RYbI, 9sheZFKGBEE, BpNGmqPhYuA,
  xiYIrh4FXcU, S7J1GsveMgI, froUMeAW7Tk, GTgKzVezVDo); the 2011 ones (froUMeAW7Tk 2011-03-02,
  GTgKzVezVDo 2011-04-26) were the main sources. The 2008 and 2009 uploads and a jukebox video
  were dropped. 60 of 114 lines were seen before Script fixes 3; the menus that fix added were
  not matched (canon.tsv was kept so the eye reads keep their ids).
- **Menus, not spoken lines:** every sighting of the player's "Does Karamja have any unusual
  customs then?" (d003) and "Sorry, I didn't realise." (d059) was the menu option, not the
  spoken line. Both are now not seen. The code's customs menu already reads "Does Karamja have
  unusual customs then?", without "any".
- **d063, Luthas:** 4 videos clearly show "Hello I'm Luthas, I run the banana plantation
  here." with a full stop (eye reads; S7J1 and GTgK too faint to tell). IMPL BUG: the code
  lacks the full stop.
- **d015 and d064:** S7J1GsveMgI (2010-10) shows no full stop (147.40s, 75.32s). The other
  videos have it, so the fullest-punctuation rule keeps it.
- **In the videos but not the spec:** Frank's "Arr, that's the spirit!" (GTgKzVezVDo 74s) and
  the free-world "Sorry, but I can't talk to you about that unless you're on a members'
  world."; the sailor and Zambo lines on the way are not part of the quest.
- **Endings:** font_check could not read the quest-complete scroll on 9sheZFKGBEE and
  BpNGmqPhYuA, so those rows were removed (raw output kept in the work folder).
- **d118, Redbeard Frank's "...resourceful young lad...":** xiYIrh4FXcU 37.6s and
  S7J1GsveMgI 11.7s (eye reads) show a female player's "young lass"; TeHwfc5RYbI, 9sheZFKGBEE
  and GTgKzVezVDo show "lad". void RedbeardFrank.kt:99 also picks lad or lass. The two "lass"
  sightings are kept out of the "lad" line and named in the note, edited by hand. IMPL BUG:
  redbeard_frank.rs2:82 always sends "lad".
- **Sonnet:** $1.08 + $0.86 for the full check, $0.11 for the d118 recheck: about $2.05.

### Script fixes 3, 5 December 2026
- **`@multiN` menus.** gen_spec.py read menus only through `~p_choiceN`. Many scripts call the
  `@multi2` to `@multi5` labels (and their `_header` forms) instead, so those menus were missing
  from the specs. They are now read the same way, and a call that runs over several lines is
  joined first.
- **Menus added:** dragon_slayer 19, princeali_rescue 30, rune_mysteries 9, squire_quest 8,
  lostcity 5, druidic_ritual 4, family_crest 4, restless_ghost 3, ernest_the_chicken 2,
  shilo_village 2, tribal_totem 2, heroes_quest 1, pirates_treasure 1, shield_of_arrav 1,
  the_tourist_trap 1. No other line changed.
- Inserted entries renumber the ids after them; the existing checks were carried to the new
  ids, and every quest above has the same check results as before and errors=0.
- The hand edits were carried over to their new ids (see "Hand edits a regeneration undoes").
  The princeali_rescue d075 note now names Leela's line as d283 (was d260). Earlier sections
  of this file keep the ids as they were on the day.
- imp_catcher was not regenerated: its only change would have undone the d010 hand edit.

### Script fixes 4, 5 December 2026
- gen_spec.py now reads `~chatnpcnoturn` lines (an npc line without turning the npc) as
  ordinary npc lines.
- It also reads the long npc speeches built with `split_init(...)` and `~chatnpc_page(...)`
  (or `~chatnpc_cutscene_page`): the text is in split_init, the npc in the page call.
- Only tutorial_3 changed: 169 to 188 dialogue lines, none removed. These are Sir Vant's
  lines; the recordings agent had found them on screen but not in the spec.

### Unstable Foundations (tutorial_3), 5 December 2026
- **Videos:** 7, uploaded 2011-02-04 to 2011-05-21 (WatjF4PlpfM, vGlx_SDOI7s, p7ufqPwAXLg,
  dSHLzIzwXq4, 4KO2h2xPtdM, Qh_-AMJpVd0, U9ajh4bwWsI). The matcher was rerun on the 188-line
  spec: 87 of 188 lines seen, 155 entries settled, no conflicts.
- **Full stops:** Qh_-AMJpVd0 (640x480) shows no full stop at 206s, 398s and 435s;
  U9ajh4bwWsI shows it, so the fullest-punctuation rule keeps it.
- **Not confirmed:** the level-up message at 4KO2h2xPtdM 569s.
- **Not read by the generator:** "Nothing interesting happens." and "You find a couple of books
  and take them." are `mes` lines.
- **IMPL GAP:** a line about "returning that item to Sir Vant" is on screen but not in the code.
- **Sonnet:** 128 checks, all ok, $2.98.

Sonnet total so far: about $26.05 + $2.05 + $2.98 = about $31.08.
