# 647 code against 2011: open differences

Every place where the 647 scripts differ from what 2011 showed, found while checking the quest
specs (see CHECKING.md). Nothing here is fixed in the game yet. Each one is compared 1:1 with the
2011 wiki (the revision nearest 2011-05-17), the Wayback Machine and the dated 2011 videos before
any code change. Ids are the spec ids in quests/<quest>.toml.

Result: **open** = not yet compared; **fix** = the sources agree against the code;
**keep** = the sources back the code; **split** = the sources disagree (say how).

## black_knights_fortress

| # | Id | Code has | 2011 videos show | Videos | Code line | Wiki (May 2011) | Wayback | Result |
|---|---|---|---|---|---|---|---|---|
| B001 | (gap) | (not in the code) | Infiltrate fortress... sabotage secret weapon... self destruct in 3...2.. ARG! | p13t5WklQgc 69.16s, h9UUpHInkLY 162.43s | ? | to check | to check | open |
| B002 | d081 | Sir Amik hands you 2,500 coins. | Sir Amik hands you 2500 coins. | mja2dVaw-KI 201s, p13t5WklQgc 224s, h9UUpHInkLY 494s | quests/quest_blackknight/scripts/quest_blackknight.rs2:173 | to check | to check | open |

## cooks_assistant

| # | Id | Code has | 2011 videos show | Videos | Code line | Wiki (May 2011) | Wayback | Result |
|---|---|---|---|---|---|---|---|---|
| B003 | cook-050 | Thanks for the ingredients you have got so far. Please get the rest quickly. I'm running out of time! The Duke will throw me out onto the street! | Thanks for the ingredients you have got so far; please get the rest quickly. I'm running out of time! The Duke will throw me out onto the street! | SdD-kJtetvY | quests/quest_cook/scripts/quest_cook.rs2:114 | to check | to check | open |
| B004 | cook-073 | missing, the label opens straight on the menu; rec-rej9eDf5gaY 6s (OCR 0.80, ocr read); rec-k64rHV98IfQ 17s (OCR 0.89, ocr read); rec-j_9Xu78wFdk 4s (OCR 0.81, ocr read); rec-ME1NwI8YPJA 5s (OCR 0.95, ocr read); rec-riJs6mSBato 12s (OCR 0.93, ocr read); rec-rUmYx6TXKH4 82s (OCR 0.92, ocr read); rec-ymOuvT3bYqk 27s (OCR 0.92, ocr read); rec-1Qvb0ERrmJE 26s (OCR 0.92, ocr read); rec-v0GA2i5SPRs 10s (OCR 0.88, ocr read); rec-PnoZkxqcszs 77s (OCR 0.93, ocr read); rec-AdCeyfPvbWg 75s (OCR 0.92, ocr read) | What am I to do? | rej9eDf5gaY 6s, k64rHV98IfQ 17s, j_9Xu78wFdk 4s, ME1NwI8YPJA 5s, riJs6mSBato 12s, rUmYx6TXKH4 82s, ymOuvT3bYqk 27s, 1Qvb0ERrmJE 26s, v0GA2i5SPRs 10s, PnoZkxqcszs 77s, AdCeyfPvbWg 75s | quests/quest_cook/scripts/quest_cook.rs2:8 | to check | to check | open |
| B005 | farm-001 | Hello, I'm Gillie the Milkmaid. What can I do for you? | Hello, I'm Gillie. What can I do for you? | rUmYx6TXKH4, 1Qvb0ERrmJE, AdCeyfPvbWg | quests/quest_cook/scripts/cook_2011.rs2:7 | to check | to check | open |
| B006 | farm-002 | I'm after some Top-quality milk. \| Who are you? \| Can you tell me how to milk a cow? \| I'm fine, thanks. | I'm after some top-quality milk. \| Who are you? \| Can you tell me how to milk a cow? \| I'm fine, thanks. | rej9eDf5gaY, rUmYx6TXKH4, 1Qvb0ERrmJE, AdCeyfPvbWg | quests/quest_cook/scripts/cook_2011.rs2:10 | to check | to check | open |
| B007 | farm-004 | I'm after some Top-quality milk. | I'm after some top-quality milk. | rej9eDf5gaY, rUmYx6TXKH4, 1Qvb0ERrmJE, v0GA2i5SPRs, AdCeyfPvbWg | quests/quest_cook/scripts/cook_2011.rs2:15 | to check | to check | open |
| B008 | farm-006 | Most certainly! It's for the cook to make a cake foe Duke Horacio! | Most certainly! It's for the cook to make a cake for Duke Horacio! | rej9eDf5gaY, 1Qvb0ERrmJE, AdCeyfPvbWg | quests/quest_cook/scripts/cook_2011.rs2:17 | to check | to check | open |
| B009 | farm-016 | It's very easy. First you need an empty bucket to hold the milk. | It's very easy. First, you need an empty bucket to hold the milk. | 5Bte4WFGdFE 398s | quests/quest_cook/scripts/cook_2011.rs2:29 | to check | to check | open |
| B010 | farm-024 | Hello Adventurer. Welcome to Mill Lane Mill. Can I help you? | Hello, adventurer. Welcome to Mill Lane Mill. Can I help you? | rej9eDf5gaY, k64rHV98IfQ, aOFGrQfIvik, C_s2zcz_WWI, rUmYx6TXKH4, 1Qvb0ERrmJE, v0GA2i5SPRs, PnoZkxqcszs, AdCeyfPvbWg | quests/quest_cook/scripts/cook_2011.rs2:62 | to check | to check | open |
| B011 | farm-025 | I'm looking for extra fine flour. \| Who are you? \| What is this place? \| How do I mill flour? \| I'm fine, thanks. | I'm looking for extra fine flour. \| What is this place? \| How do I mill flour? \| I'm fine, thanks. | rej9eDf5gaY, k64rHV98IfQ, C_s2zcz_WWI, rUmYx6TXKH4, ymOuvT3bYqk, 1Qvb0ERrmJE, PnoZkxqcszs, AdCeyfPvbWg | quests/quest_cook/scripts/cook_2011.rs2:68 | to check | to check | open |
| B012 | farm-040 | Making flour is pretty easy. First of all you need to get some wheat. You can pick some from wheat fields. There is one just outside the Mill, but there are many others scattered across the world. | Making flour is pretty easy. First of all, you need to get some grain. You can pick some from wheat fields. There is one just outside the mill, but there are many others scattered across RuneScape. | 5Bte4WFGdFE, rej9eDf5gaY, k64rHV98IfQ, 1Js05b-cpFY, C_s2zcz_WWI, riJs6mSBato, AdCeyfPvbWg | quests/quest_cook/scripts/cook_2011.rs2:93 | to check | to check | open |
| B013 | farm-041 | Feel free to pick from our field! There always seems to be plenty of wheat there. | Feel free to pick wheat from our field! There always seems to be plenty of wheat there. | 5Bte4WFGdFE, rej9eDf5gaY, k64rHV98IfQ, 1Js05b-cpFY, C_s2zcz_WWI, riJs6mSBato, AdCeyfPvbWg | quests/quest_cook/scripts/cook_2011.rs2:94 | to check | to check | open |
| B014 | farm-043 | Yes, or one of the other mills in Gielinor. They all work the same way. | Yes, or to one of the other mills in RuneScape. They all work the same way. | k64rHV98IfQ, AdCeyfPvbWg | quests/quest_cook/scripts/cook_2011.rs2:96 | to check | to check | open |
| B015 | farm-044 | Just take your wheat up two levels to the top floor of the mill and place some into the hopper. | Just take your grain up two levels to the top floor of the mill and place some into the hopper. | rej9eDf5gaY, k64rHV98IfQ, 1Js05b-cpFY, C_s2zcz_WWI, riJs6mSBato, AdCeyfPvbWg | quests/quest_cook/scripts/cook_2011.rs2:97 | to check | to check | open |
| B016 | farm-045 | Then you need to start the grinding process by pulling the lever near the hopper. You add more wheat, but each time you add wheat you'll have to pull the hopper lever again. | Then you need to start the grinding process by pulling the lever near the hopper. You can add more grain, but each time you add grain you'll have to pull the hopper lever again. | 5Bte4WFGdFE, rej9eDf5gaY, k64rHV98IfQ, 1Js05b-cpFY, C_s2zcz_WWI, AdCeyfPvbWg | quests/quest_cook/scripts/cook_2011.rs2:98 | to check | to check | open |
| B017 | farm-046 | So where does the flour go then? | So, where does the flour go then? | k64rHV98IfQ 205s, C_s2zcz_WWI 120s, AdCeyfPvbWg 570s | quests/quest_cook/scripts/cook_2011.rs2:99 | to check | to check | open |
| B018 | farm-047 | The flour appears in this room here, you'll need an empty pot to put the flour into. One pot will hold the flour made by one load of wheat. | The flour appears in this room here. You'll need an empty pot to put the flour into. One pot will hold the flour made by one load of grain. | rej9eDf5gaY, k64rHV98IfQ, 1Js05b-cpFY, C_s2zcz_WWI, AdCeyfPvbWg | quests/quest_cook/scripts/cook_2011.rs2:100 | to check | to check | open |
| B019 | farm-051 | missing; rec-LNUXQ--TpHE 270s (OCR 0.86, ocr read); rec-C_s2zcz_WWI 106s (OCR 0.89, ocr read); rec-riJs6mSBato 209s (OCR 0.96, ocr read); rec-ymOuvT3bYqk 243s (OCR 0.91, font read); rec-PnoZkxqcszs 320s (OCR 0.85, eye read) | Hmm. I should probably ask that lady downstairs how I can make extra fine flour. | LNUXQ--TpHE 270s, C_s2zcz_WWI 106s, riJs6mSBato 209s, ymOuvT3bYqk 243s, PnoZkxqcszs 320s | quests/quest_cook/scripts/cook_2011.rs2:105 | to check | to check | open |

## demon_slayer

| # | Id | Code has | 2011 videos show | Videos | Code line | Wiki (May 2011) | Wayback | Result |
|---|---|---|---|---|---|---|---|---|
| B020 | d039 | Say, I remember one of the King's knights. He had nice shoes... | Say, I remember one of the king's knights. He had nice shoes... | pN4EMsNEtPs | areas/area_draynor/scripts/traiborn.rs2:111 | to check | to check | open |
| B021 | d048 | Silverlight? Never heard of that. Sounds a good name for a ship. Are you sure it's not the name of a ship rather than a sword? | Silverlight? Never heard of it. Sounds a good name for a ship. Are you sure it's not the name of a ship rather than a sword? | pN4EMsNEtPs | areas/area_draynor/scripts/traiborn.rs2:136 | to check | to check | open |
| B022 | d050 | That's a pity, waste of a name. | That's a pity. Waste of a name. | pN4EMsNEtPs | areas/area_draynor/scripts/traiborn.rs2:140 | to check | to check | open |
| B023 | d113 | A fortune-teller? Destiny? I don't believe in that stuff. I got where I am today by hard work, not by destiny! Why should I care what that mad old fortune-teller says? | A gypsy? Destiny? I don't believe in that stuff. I got where I am today by hard work, not by destiny. Why should I care what that mad old gypsy says? | CzpxQIPYvak, KcMmuQWuJGs | areas/area_varrock/scripts/captain_rovin.rs2:106 | to check | to check | open |
| B024 | d115 | You can't fool me! How do I know you haven't just made that story up to get my key? | You can't fool me! You could have made up that story to get my key. | pN4EMsNEtPs | areas/area_varrock/scripts/captain_rovin.rs2:114 | to check | to check | open |
| B025 | d163 | Oh, sorry, I forgot. With gold, I mean. They haven't used silver coins since before you were born! So, do you want your fortune told? | Oh, sorry, I forgot: with gold, I mean. They haven't used silver coins since before you were born! So, do you want your fortune told? | -1fM548eOfc | areas/area_varrock/scripts/gypsy.rs2:97 | to check | to check | open |
| B026 | d190 | Ok thanks. I'll do my best to stop the demon. | Okay, thanks. I'll do my best to stop the demon. | CzpxQIPYvak, bHxrbaUN3AI | areas/area_varrock/scripts/gypsy.rs2:203 | to check | to check | open |
| B027 | d202 | Not yet. And I, um, lost Silverlight. | Not yet - and I, um, lost Silverlight. | pN4EMsNEtPs | areas/area_varrock/scripts/sir_prysin.rs2:23 | to check | to check | open |
| B028 | d218 | Yes she is still alive. She lives right outside the castle! | Yes she is still alive. She lives right outside the castle. | KcMmuQWuJGs 69s | areas/area_varrock/scripts/sir_prysin.rs2:73 | to check | to check | open |
| B029 | d219 | Oh, is that the same Aris? I would have thought she would have died by now. She was pretty old when I was a lad. | Oh, is that the same gypsy? I would have thought she'd have died by now. She was pretty old when I was a lad. | KcMmuQWuJGs | areas/area_varrock/scripts/sir_prysin.rs2:74 | to check | to check | open |
| B030 | d252 | So how are you doing with getting the keys? | So, how are you doing with getting the keys? | CzpxQIPYvak 642s, KcMmuQWuJGs 486s, pN4EMsNEtPs 399s, bHxrbaUN3AI 463s | areas/area_varrock/scripts/sir_prysin.rs2:161 | to check | to check | open |
| B031 | d264 | Excellent! Now I can give you Silverlight. | Excellent! Give them here and I'll get Silverlight for you | CzpxQIPYvak, pN4EMsNEtPs, bHxrbaUN3AI | areas/area_varrock/scripts/sir_prysin.rs2:206 | to check | to check | open |
| B032 | d265 | Sir Prysin hands you a very shiny sword. | Sir Prysin hands you a shiny sword. | CzpxQIPYvak, KcMmuQWuJGs, pN4EMsNEtPs, bHxrbaUN3AI | areas/area_varrock/scripts/sir_prysin.rs2:243 | to check | to check | open |
| B033 | d266 | That sword belonged to my great-grandfather. Make sure you treat it with respect! | That sword belonged to my great-grandfather. Make sure you treat it with respect. | CzpxQIPYvak 664s, pN4EMsNEtPs 421s | areas/area_varrock/scripts/sir_prysin.rs2:244 | to check | to check | open |
| B034 | d267 | Now go kill that demon! | Now, go kill that demon! | CzpxQIPYvak 668s, KcMmuQWuJGs 511s, pN4EMsNEtPs 423s | areas/area_varrock/scripts/sir_prysin.rs2:245 | to check | to check | open |
| B035 | d268 | Now what was that incantation again? | Now, what was that incantation again? | CzpxQIPYvak 135s, pN4EMsNEtPs 548s, bHxrbaUN3AI 114s | quests/quest_demon/scripts/delrith.rs2:68 | to check | to check | open |
| B036 | d278 | OK, I think I've washed the key down into the sewer. I'd better go down and get it! | Okay, I think I've washed the key down into the sewer. I'd better go down and get it. | CzpxQIPYvak, KcMmuQWuJGs, pN4EMsNEtPs, bHxrbaUN3AI | quests/quest_demon/scripts/demon_slayer.rs2:105 | to check | to check | open |
| B076 | d055 | (read the code line) | "...It would make sense, then, that another ritual would open it again." (CzpxQIPYvak, KcMmuQWuJGs, pN4EMsNEtPs, bHxrbaUN3AI) / "...So it would make sense that another ritual would open it again." (60-ZxBEixc4): the videos disagree | (see the spec note) | (see the spec) | to check | to check | open |
| B077 | d108 | (read the code line) | "They're not going to fight the demon, I am!" (KcMmuQWuJGs, pN4EMsNEtPs, bHxrbaUN3AI) / "It's not them who are going to fight the demon, it's me." (60-ZxBEixc4): the videos disagree | (see the spec note) | (see the spec) | to check | to check | open |
| B078 | d274 | ...back into the dark dimension from which he came. (as void) | "...and back into the dark dimension from whence he came." (KcMmuQWuJGs, pN4EMsNEtPs, bHxrbaUN3AI) / void's wording (60-ZxBEixc4): the videos disagree | (see the spec note) | (see the spec) | to check | to check | open |

## dragon_slayer

| # | Id | Code has | 2011 videos show | Videos | Code line | Wiki (May 2011) | Wayback | Result |
|---|---|---|---|---|---|---|---|---|
| B037 | d158 | Well, you're a braver man than I! | Well, you're a braver adventurer than I! | xvNXbnxjPg4 | areas/area_lumbridge/scripts/duke_horacio.rs2:81 | to check | to check | open |

## ernest_the_chicken

| # | Id | Code has | 2011 videos show | Videos | Code line | Wiki (May 2011) | Wayback | Result |
|---|---|---|---|---|---|---|---|---|
| B038 | d021 | Ooh I dunno.\|She could have free eggs for breakfast. | Oh, I dunno. She could have free eggs for breakfast every morning. | 7DRn18abcC0 | areas/area_draynor/scripts/professor_oddenstein.rs2:44 | to check | to check | open |
| B039 | d065 | ... and a lot of dead fish. | ...and a lot of dead fish. | Z92YzWbiVCM 394s, dWENddArDx0 260s, 7DRn18abcC0 333s, Ldufe8pknAE 274s, slL0wSpwCWQ 723s, sbY-Uq0JI4M 451s | quests/quest_haunted/scripts/quest_haunted.rs2:73 | to check | to check | open |

## goblin_diplomacy

| # | Id | Code has | 2011 videos show | Videos | Code line | Wiki (May 2011) | Wayback | Result |
|---|---|---|---|---|---|---|---|---|
| B040 | d039 | You should wear red. | You should wear red! | 2b-QI7RNkj0 312s | quests/quest_gobdip/scripts/quest_gobdip.rs2:112 | to check | to check | open |

## imp_catcher

| # | Id | Code has | 2011 videos show | Videos | Code line | Wiki (May 2011) | Wayback | Result |
|---|---|---|---|---|---|---|---|---|
| B041 | d006 | The wizard Grayzag next door decided he didn't like me so he enlisted an army of hundreds of imps | The wizard Grayzag next door decided he didn't like me so he enlisted an army of hundreds of imps. | pwZp0zd82QI 130s, d1_wE03EGF0 136s, 53ESXPMNMfg 110s | areas/area_wizard_tower/scripts/wizard_mizgog.rs2:30 | to check | to check | open |

## pirates_treasure

| # | Id | Code has | 2011 videos show | Videos | Code line | Wiki (May 2011) | Wayback | Result |
|---|---|---|---|---|---|---|---|---|
| B042 | (gap) | (not in the code) | Arr, that's the spirit! | GTgKzVezVDo 74s | quests/quest_hunt/scripts/redbeard_frank.rs2 | to check | to check | open |
| B043 | d063 | Hello I'm Luthas, I run the banana plantation here | Hello I'm Luthas, I run the banana plantation here. | TeHwfc5RYbI 174s, 9sheZFKGBEE 93s, BpNGmqPhYuA 150s, xiYIrh4FXcU 140s, S7J1GsveMgI 70s, GTgKzVezVDo 133s | quests/quest_hunt/scripts/luthas.rs2:13 | to check | to check | open |
| B044 | d118 | redbeard_frank.rs2:82 always sends "lad". | The Customs office has been clampin' down on the export of spirits. You seem like a resourceful young lad, I'm sure ye'll be able to find a way to slip the stuff past them. | TeHwfc5RYbI 131s, GTgKzVezVDo 71s, S7J1GsveMgI 11.7s | quests/quest_hunt/scripts/redbeard_frank.rs2:82 | to check | to check | open |

## princeali_rescue

| # | Id | Code has | 2011 videos show | Videos | Code line | Wiki (May 2011) | Wayback | Result |
|---|---|---|---|---|---|---|---|---|
| B045 | d075 | osman.rs2:122 gives Osman Leela's line "You have got the skirt, good." (d283); DyoClblGcdY 51.6s and I7lbQxahe_w 137.7s show that line from Leela, not Osman. | You have the skirt. Good. | erDLHwe4XWw 512.6s | areas/area_alkharid/scripts/osman.rs2:122 | to check | to check | open |
| B046 | d145 | I don't see any need to give the guard my beer. I'll keep it for myself. | I don't see any need to give the guard my beer, I'll keep it for myself. | ZO3Fg8GlItE 435s | areas/area_draynor/scripts/joe_guard.rs2:14 | to check | to check | open |
| B047 | d221 | What is your latest plan then? Of course, you need not go into specific details | What is your latest plan then? Of course, you need not go into specific details. | DyoClblGcdY 111s, ZRNUmNecLm8 368s, erDLHwe4XWw 395s, I7lbQxahe_w 307s | areas/area_draynor/scripts/lady_keli.rs2:57 | to check | to check | open |
| B048 | d289 | You will still need some rope to tie up Keli, of course. I heard that there was a good rope maker around here... | You will still need some rope to tie up Keli, of course. I heard that there's a good rope maker around here. | DyoClblGcdY 56s, ZRNUmNecLm8 177s | areas/area_draynor/scripts/leela.rs2:91 | to check | to check | open |
| B049 | d386 | Prince, I come to rescue you | Prince, I come to rescue you. | ZO3Fg8GlItE 521s, I7lbQxahe_w 509s | areas/area_draynor/scripts/prince_ali.rs2:9 | to check | to check | open |

## restless_ghost

| # | Id | Code has | 2011 videos show | Videos | Code line | Wiki (May 2011) | Wayback | Result |
|---|---|---|---|---|---|---|---|---|
| B050 | (menu) | (no such menu) | Yep. Now, tell me what the problem is. \| No, you sound like you're speaking nonsense to me. \| Wow, this amulet works! | MNjXZqchIuE 161.27s | quests/quest_priest/scripts/restless_ghost.rs2 | to check | to check | open |
| B051 | d075 | I suppose I'd better talk to you then. What problems has he got himself into this time? | I suppose I'd better talk to you then. What has he got himself into this time? | 8YVBu1PJjuo, cSkamYkNwQA, wF-YAXF6z6c | areas/area_lumbridge/scripts/father_urhney.rs2:46 | to check | to check | open |
| B052 | d076 | He's got a ghost haunting his graveyard. \| You mean he gets himself into lots of problems? | A ghost is haunting his graveyard. \| You mean he gets into lots of problems? | 8YVBu1PJjuo, b-anv2ZiIsU, VEmdaT-h17w, cSkamYkNwQA | areas/area_lumbridge/scripts/father_urhney.rs2:47 | to check | to check | open |
| B053 | d083 | I leave town for just five months, and ALREADY he can't manage. | I leave town for five months and he's already having problems. | 8YVBu1PJjuo, b-anv2ZiIsU, VEmdaT-h17w, wF-YAXF6z6c | areas/area_lumbridge/scripts/father_urhney.rs2:62 | to check | to check | open |
| B054 | d084 | (sigh) | *sigh* | 8YVBu1PJjuo 80s, b-anv2ZiIsU 193s, VEmdaT-h17w 96s, cSkamYkNwQA 79s, wF-YAXF6z6c 121s | areas/area_lumbridge/scripts/father_urhney.rs2:63 | to check | to check | open |
| B055 | d085 | Well, I can't go back and exorcise it. I vowed not to leave this place. Until I had done a full two years of prayer and meditation. | Well, I can't go back and exorcise it - I vowed not to leave this place until I've spent a full two years praying and meditating. | 8YVBu1PJjuo, b-anv2ZiIsU, VEmdaT-h17w, cSkamYkNwQA, wF-YAXF6z6c | areas/area_lumbridge/scripts/father_urhney.rs2:64 | to check | to check | open |
| B056 | d086 | Tell you what I can do though; take this amulet. | I'll tell you what I can do, though - take this amulet. | 8YVBu1PJjuo, b-anv2ZiIsU, VEmdaT-h17w, cSkamYkNwQA, wF-YAXF6z6c | areas/area_lumbridge/scripts/father_urhney.rs2:65 | to check | to check | open |
| B057 | d087 | Father Urhney hands you an amulet. | Father Urhney gives you an amulet. | VEmdaT-h17w, cSkamYkNwQA | areas/area_lumbridge/scripts/father_urhney.rs2:76 | to check | to check | open |
| B058 | d088 | It is an Amulet of Ghostspeak. | It is a ghostspeak amulet. | 8YVBu1PJjuo, wF-YAXF6z6c | areas/area_lumbridge/scripts/father_urhney.rs2:77 | to check | to check | open |
| B059 | d089 | So called, because when you wear it you can speak to ghosts. A lot of ghosts are doomed to be ghosts because they have left some important task uncompleted. | It's called that because, when you wear it, you can speak to ghosts. Many ghosts are doomed to remain in this world because they have some important task left uncompleted. | 8YVBu1PJjuo, b-anv2ZiIsU, VEmdaT-h17w, cSkamYkNwQA, wF-YAXF6z6c | areas/area_lumbridge/scripts/father_urhney.rs2:78 | to check | to check | open |
| B060 | d090 | Maybe if you know what this task is, you can get rid of the ghost. I'm not making any guarantees mind you, but it is the best I can do right now. | If you know what this task is, you can get rid of the ghost. I'm not making any guarantees, mind you, but it's the best I can do right now. | 8YVBu1PJjuo, VEmdaT-h17w, cSkamYkNwQA, wF-YAXF6z6c | areas/area_lumbridge/scripts/father_urhney.rs2:79 | to check | to check | open |
| B061 | d091 | Thank you. I'll give it a try! | Thank you. I'll give it a try. | 8YVBu1PJjuo 88s, VEmdaT-h17w 104s, cSkamYkNwQA 88s | areas/area_lumbridge/scripts/father_urhney.rs2:80 | to check | to check | open |
| B062 | d098 | Father Urhney hands you an amulet. | Father Urhney gives you an amulet. | VEmdaT-h17w, cSkamYkNwQA | areas/area_lumbridge/scripts/father_urhney.rs2:100 | to check | to check | open |
| B063 | d108 | Hello ghost, how are you? | Hello, ghost, how are you? | 8YVBu1PJjuo 114s, VEmdaT-h17w 138s, cSkamYkNwQA 136s, MNjXZqchIuE 157s, wF-YAXF6z6c 207s | quests/quest_priest/scripts/restless_ghost.rs2:22 | to check | to check | open |
| B064 | d109 | Not very good actually. | Not very good, actually. | 8YVBu1PJjuo 115s, VEmdaT-h17w 140s, cSkamYkNwQA 138s, wF-YAXF6z6c 209s | quests/quest_priest/scripts/restless_ghost.rs2:23 | to check | to check | open |
| B065 | d110 | What's the problem then? | What's the problem? | 8YVBu1PJjuo, VEmdaT-h17w, cSkamYkNwQA, wF-YAXF6z6c | quests/quest_priest/scripts/restless_ghost.rs2:24 | to check | to check | open |
| B066 | d112 | Yep, now tell me what the problem is. | Yep. Now, tell me what the problem is. | 8YVBu1PJjuo, VEmdaT-h17w, cSkamYkNwQA, MNjXZqchIuE, wF-YAXF6z6c | quests/quest_priest/scripts/restless_ghost.rs2:28 | to check | to check | open |
| B067 | d113 | WOW! This is INCREDIBLE! I didn't expect anyone to ever understand me again! | Wow! This is incredible! I didn't expect anyone to ever understand me! | 8YVBu1PJjuo, b-anv2ZiIsU, VEmdaT-h17w, cSkamYkNwQA, wF-YAXF6z6c | quests/quest_priest/scripts/restless_ghost.rs2:29 | to check | to check | open |
| B068 | d114 | Ok, Ok, I can understand you! | Okay, okay, I can understand you. | 8YVBu1PJjuo, b-anv2ZiIsU, VEmdaT-h17w, cSkamYkNwQA, wF-YAXF6z6c | quests/quest_priest/scripts/restless_ghost.rs2:30 | to check | to check | open |
| B069 | d115 | But have you any idea WHY you're doomed to be a ghost? | But have you any idea why you're doomed to be a ghost? | 8YVBu1PJjuo, b-anv2ZiIsU, VEmdaT-h17w, cSkamYkNwQA, wF-YAXF6z6c | quests/quest_priest/scripts/restless_ghost.rs2:31 | to check | to check | open |
| B070 | d141 | Hello ghost, how are you? | Hello, ghost, how are you? | 8YVBu1PJjuo 114s, VEmdaT-h17w 138s, cSkamYkNwQA 136s, MNjXZqchIuE 157s, wF-YAXF6z6c 207s | quests/quest_priest/scripts/restless_ghost.rs2:89 | to check | to check | open |
| B071 | d143 | I have found it! | I found it! | 8YVBu1PJjuo | quests/quest_priest/scripts/restless_ghost.rs2:92 | to check | to check | open |
| B072 | d144 | Hurrah! Now I can stop being a ghost! You just need to put it in my coffin there, and I will be free! | Hurrah! Now I can stop being a ghost! You just need to put it in my coffin there, then I'll be free! | 8YVBu1PJjuo | quests/quest_priest/scripts/restless_ghost.rs2:93 | to check | to check | open |
| B073 | d150 | Hello ghost, how are you? | Hello, ghost, how are you? | 8YVBu1PJjuo 114s, VEmdaT-h17w 138s, cSkamYkNwQA 136s, MNjXZqchIuE 157s, wF-YAXF6z6c 207s | quests/quest_priest/scripts/restless_ghost.rs2:108 | to check | to check | open |
| B079 | d137 | What? I can see your head perfectly fine well, see through it at least. (as void) | void's wording (b-anv2ZiIsU, VEmdaT-h17w, cSkamYkNwQA, MNjXZqchIuE) / "...perfectly fine. Well, see through it at least." (8YVBu1PJjuo): the videos disagree | (see the spec note) | (see the spec) | to check | to check | open |

## squire_quest

| # | Id | Code has | 2011 videos show | Videos | Code line | Wiki (May 2011) | Wayback | Result |
|---|---|---|---|---|---|---|---|---|
| B074 | d070 | I have found an Imcando dwarf but he needs a picture of the sword before he can make it. | I've found an Imcando dwarf but he needs a picture of the sword before he can make it. | 1UnmFBDs0mc 245s, R2eCnEPg-ng 222s, lM6IxO8W1kg 199s | quests/quest_squire/scripts/quest_squire.rs2:87 | to check | to check | open |

## tutorial_3

| # | Id | Code has | 2011 videos show | Videos | Code line | Wiki (May 2011) | Wayback | Result |
|---|---|---|---|---|---|---|---|---|
| B075 | (gap) | (not in the code) | a line about "returning that item to Sir Vant" | see matches/tutorial_3.tsv | quests/ (tutorial_3) | to check | to check | open |

## Reward and message gaps (not yet checked)

gen_spec.py also flags quest rewards and messages it could not find in a quest's own scripts
("IMPL GAP?"). Many may live in shared scripts; each needs a look before it counts as a bug.

- big_chompy_bird_hunting reward: IMPL GAP?: no inv_add(inv, *, 262) in the quest's scripts
- big_chompy_bird_hunting reward-2: IMPL GAP?: no inv_add(inv, *, 1470) in the quest's scripts
- big_chompy_bird_hunting reward-3: IMPL GAP?: no inv_add(inv, *, 735) in the quest's scripts
- cooks_assistant msg-egg-not-on-quest: IMPL GAP: no script in content/647 has this message.
- cooks_assistant step-cow-not-on-quest: IMPL BUG: when %cookquest ! 1 the code shows its mesbox but has no return, so the player still milks the cow.
- cooks_assistant step-map-markers: IMPL GAP: the code only says the line
- death_plateau message: IMPL GAP?: not found in the quest's scripts
- death_plateau message-2: IMPL GAP?: not found in the quest's scripts
- death_plateau reward: IMPL GAP?: no inv_add(inv, *, 3000) in the quest's scripts
- doric_quest reward-2: IMPL GAP?: no inv_add(inv, *, 1300) in the quest's scripts
- dragon_slayer message-2: IMPL GAP?: not found in the quest's scripts
- dwarf_cannon reward: IMPL GAP: no stat_advance(crafting, 7500)
- eadgars_ruse message: IMPL GAP?: not found in the quest's scripts
- eadgars_ruse reward: IMPL GAP: no stat_advance(herblore, 110000)
- fremenniktrials message: IMPL GAP?: not found in the quest's scripts
- fremenniktrials reward-10: IMPL GAP: no stat_advance(constitution, 40)
- fremenniktrials reward-11: IMPL GAP: no stat_advance(strength, 40)
- fremenniktrials reward-12: IMPL GAP: no stat_advance(thieving, 40)
- fremenniktrials reward-13: IMPL GAP: no stat_advance(woodcutting, 40)
- fremenniktrials reward-4: IMPL GAP: no stat_advance(agility, 40)
- fremenniktrials reward-5: IMPL GAP: no stat_advance(attack, 40)
- fremenniktrials reward-6: IMPL GAP: no stat_advance(crafting, 40)
- fremenniktrials reward-7: IMPL GAP: no stat_advance(defence, 40)
- fremenniktrials reward-8: IMPL GAP: no stat_advance(fishing, 40)
- fremenniktrials reward-9: IMPL GAP: no stat_advance(fletching, 40)
- goblin_diplomacy message: IMPL GAP?: not found in the quest's scripts
- goblin_diplomacy message-3: IMPL GAP?: not found in the quest's scripts
- goblin_diplomacy message-4: IMPL GAP?: not found in the quest's scripts
- heroes_quest message: IMPL GAP?: not found in the quest's scripts
- heroes_quest reward-10: IMPL GAP: no stat_advance(fishing, 27250)
- heroes_quest reward-11: IMPL GAP: no stat_advance(cooking, 28250)
- heroes_quest reward-12: IMPL GAP: no stat_advance(woodcutting, 15750)
- heroes_quest reward-13: IMPL GAP: no stat_advance(firemaking, 15750)
- heroes_quest reward-14: IMPL GAP: no stat_advance(smithing, 22570)
- heroes_quest reward-15: IMPL GAP: no stat_advance(mining, 25750)
- heroes_quest reward-16: IMPL GAP: no stat_advance(herblore, 13250)
- heroes_quest reward-5: IMPL GAP: no stat_advance(attack, 30750)
- heroes_quest reward-6: IMPL GAP: no stat_advance(defence, 30750)
- heroes_quest reward-7: IMPL GAP: no stat_advance(strength, 30750)
- heroes_quest reward-8: IMPL GAP: no stat_advance(hitpoints, 30750)
- heroes_quest reward-9: IMPL GAP: no stat_advance(ranged, 20750)
- jungle_potion reward: IMPL GAP?: no inv_add(inv, *, 775) in the quest's scripts
- legends1 message: IMPL GAP?: not found in the quest's scripts
- legends1 message-2: IMPL GAP?: not found in the quest's scripts
- legends1 message-3: IMPL GAP?: not found in the quest's scripts
- legends1 reward-2: IMPL GAP?: no inv_add(inv, *, 7650) in the quest's scripts
- lostcity message: IMPL GAP?: not found in the quest's scripts
- lostcity message-2: IMPL GAP?: not found in the quest's scripts
- observatory_quest reward: IMPL GAP: no stat_advance(crafting, 22500)
- observatory_quest reward-12: IMPL GAP?: no inv_add(inv, *, 3) in the quest's scripts
- observatory_quest reward-3: IMPL GAP?: no inv_add(inv, *, 875) in the quest's scripts
- observatory_quest reward-7: IMPL GAP?: no inv_add(inv, *, 3) in the quest's scripts
- plague_city reward: IMPL GAP: no stat_advance(mining, 24250)
- priestperil message: IMPL GAP?: not found in the quest's scripts
- priestperil message-2: IMPL GAP?: not found in the quest's scripts
- priestperil reward: IMPL GAP: no stat_advance(prayer, 14060)
- shadesofmortton reward: IMPL GAP: no stat_advance(herblore, 20000)
- shadesofmortton reward-2: IMPL GAP: no stat_advance(crafting, 20000)
- sheep_shearer message: IMPL GAP?: not found in the quest's scripts
- shilo_village message: IMPL GAP?: not found in the quest's scripts
- shilo_village message-10: IMPL GAP?: not found in the quest's scripts
- shilo_village message-11: IMPL GAP?: not found in the quest's scripts
- shilo_village message-12: IMPL GAP?: not found in the quest's scripts
- shilo_village message-2: IMPL GAP?: not found in the quest's scripts
- shilo_village message-3: IMPL GAP?: not found in the quest's scripts
- shilo_village message-4: IMPL GAP?: not found in the quest's scripts
- shilo_village message-5: IMPL GAP?: not found in the quest's scripts
- shilo_village message-6: IMPL GAP?: not found in the quest's scripts
- shilo_village message-7: IMPL GAP?: not found in the quest's scripts
- shilo_village message-8: IMPL GAP?: not found in the quest's scripts
- shilo_village message-9: IMPL GAP?: not found in the quest's scripts
- shilo_village reward: IMPL GAP: no stat_advance(crafting, 38750)
- squire_quest message: IMPL GAP?: not found in the quest's scripts
- temple_of_ikov message: IMPL GAP?: not found in the quest's scripts
- temple_of_ikov message-2: IMPL GAP?: not found in the quest's scripts
- temple_of_ikov reward: IMPL GAP: no stat_advance(ranged, 105000)
- temple_of_ikov reward-2: IMPL GAP: no stat_advance(fletching, 80000)
- temple_of_ikov reward-8: IMPL GAP?: no inv_add(inv, *, 5) in the quest's scripts
- the_tourist_trap message: IMPL GAP?: not found in the quest's scripts
- the_tourist_trap message-2: IMPL GAP?: not found in the quest's scripts
- the_tourist_trap reward: IMPL GAP?: no inv_add(inv, *, 4650) in the quest's scripts
- tomisc message: IMPL GAP?: not found in the quest's scripts
- tomisc message-2: IMPL GAP?: not found in the quest's scripts
- tomisc message-3: IMPL GAP?: not found in the quest's scripts
- tomisc message-4: IMPL GAP?: not found in the quest's scripts
- tribal_totem message: IMPL GAP?: not found in the quest's scripts
- tribal_totem reward: IMPL GAP: no stat_advance(thieving, 17750)
- tribal_totem reward-2: IMPL GAP?: no inv_add(inv, *, 5) in the quest's scripts
- tutorial_3 reward-5: IMPL GAP?: no inv_add(inv, *, 20) in the quest's scripts
- watchtower message: IMPL GAP?: not found in the quest's scripts
- watchtower reward: IMPL GAP: no stat_advance(magic, 152500)
- watchtower reward-2: IMPL GAP?: no inv_add(inv, *, 5000) in the quest's scripts
- witches_house message: IMPL GAP?: not found in the quest's scripts
- witches_house reward: IMPL GAP?: no inv_add(inv, *, 6325) in the quest's scripts
