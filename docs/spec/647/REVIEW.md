# REVIEW: what Tyler decides

Every value in docs/spec/647 that is not proven for May 2011 is on this list or in one of the
category lists below. Nothing here is treated as a 2011 fact until Tyler says so.
Each line is: element | value | source | why.

## Category lists

Each category PR has its own list. They are kept per category so the PRs merge in any order.

| category | PR | file | lines | what is on it |
|---|---|---|---|---|
| interfaces | #217 | REVIEW/interfaces.md | 2 | the blank options rule, hand-picked wiki pages; checks 63 ok |
| npcs | #218 | REVIEW/npcs.md | 411 | Void 634 max hits, drop tables and immunities our npcs still use; checks 16,798 ok, 3 alt, 213 unresolved (mostly life point and level conflicts between cache and wiki, and wiki pages that contradict themselves), 1 verifier misread (Sir Lancelot), 1 unsupported (chicken locations) |
| spells, prayers, combat | #219 | REVIEW/spells.md | 173 | OSRS/289 prayer drain, formulas and stand-ins in our scripts; seven spells where the cache runes or level disagree with a dated 2011 wiki page; checks 876 ok, 7 unresolved |
| skills | #220 | REVIEW/skills.md | 16 | nothing from outside May 2011; three 2011 source conflicts (Karambwan level, snakeskin chaps xp, copper longtail xp) and the config xp values that differ from the 2011 wiki (pizza toppings, lava eel, drunk dragon, studded leather; cooking xp fix is #230); checks 1,250 ok, 10 unresolved (the 2011 guide or the wiki's out-of-date crafting table against the wiki), 10 verifier misreads re-checked ok (crafting rows); sapphire necklace level fixed in #238 |
| world | #221 | REVIEW/world.md | 1,424 | mapsquares where the 289 or Void npc spawn counts differ from 647; generic loc actions with no 2011 source; checks 14,852 ok, 70 unresolved (289 and Void name different NPCs on the same tile), 282 checker misreads of the Void alias wording (wrong 137, unsupported 145; caveguide7 and zombie_unarmed2-4 may be real); Edgeville jail quote fixed in #241 |
| shops | #222 | REVIEW/shops.md | 196 | stock lists whose comments cite OSRS, the classic wiki or 2004-06 screenshots; 172 stock conflicts between the cache and the 2011 wiki; The Milk Shop page contradicts itself on location; 7 Trade options gated by quest state (Oziach) left unknown; checks 902 ok, 4 alt, 170 unresolved, 1 verifier misread (chadwell) |
| systems | #223 | REVIEW/systems.md | 12 | lodestones, wiki rule sentences, the Magic footnote, eight 2011 source conflicts (Glow1, GE trade limits, RFD count, duel styles, familiar moves, trade Decline, gravestone in one world, duel stake limit); checks 932 ok, 1 alt, 5 unresolved, 3 verifier misreads (Glow1 twice, anti-noob) |
| activities | #224 | REVIEW/activities.md | 15 | unnamed random event keys, four activities with no 2011 page, ten places where two 2011 sources disagree (Ape Atoll, Mage Arena, task count, Clan Wars, Blast Furnace, Champions' Challenge, Tai Bwo Wannai, Swarm, Fight Cave Tokkul, Warriors' Guild); checks 1,382 ok, 1 alt, 11 unresolved, 1 verifier misread (PvP worlds) |
| items | #225 | REVIEW/items.md | 196 | Void animation ids for the 190 weapons that punch, wiki examine/member conflicts; checks 47,653 ok, 77 alt, 3,127 unresolved, 9 checker inconsistencies (Destroy confirm), 5 verifier misreads (bronze warhammer and four examine texts whose claims already name the wiki difference), 1 source gap (iron arrow (p) bonus) |

## Decisions that cut across categories

- npc:romcom_haakon | life points 350, attack speed 5 | wiki "Haakon the Champion" oldid 536339 (2011-05-22) only | one source, no cache value; in #142 as `hitpoints=350`, `param=attackrate,5`. Max hit 42 is not set anywhere yet.
- interfaces | 10,407 options with a blank label | if3 | treated as no-ops (frames, borders, click blockers), not build tasks. Say if a 2011 source shows one doing something.
- shops | 172 stock conflicts | cache inv vs wiki revision | both sides are in each conflict's `alternatives`; decide which wins, or keep the cache.
- systems | bank size | settled at 516 (cache) | Game Guide controls_banks (Wayback 2011-01-03) line 72: 516 for members with a registered email, line 69: 506 without (68 free + 438 members); wiki "Bank" revid 520675 line 217: 516 | no decision needed; 506 is the no-email case.
- activities | Dominion Tower, Flash Powder Factory, Fight Kiln, Sinkholes | no wiki page before 2011-05-23, no cache keys or names | left out as not in May 2011. Add them back only with a 2011 source.
- activities | Bounty Hunter | only historical wiki pages, single source | its May 2011 state (rules, rewards) is not settled.
- world | npc spawns | 289 and Void are gap sources only | the 647 maps are the cache and win; the world list is for squares where the old trees disagree.
- GE colour | 7f7fff | Tyler: "Okay, go with that color for now then." | kept until a 2011 capture shows otherwise.
