# REVIEW: skills

No value from Void, OSRS or any post-May-2011 source is used in docs/spec/647/skills. Every wiki fact comes from a revision on or before 2011-05-23; every guide fact from the 647 cache's skill guide client scripts.

Below: places where two 2011 sources (or our config and a 2011 source) disagree. Each line is: element | value | source | why.

- skill:cooking:karambwan | level 1 vs 30 | 647 skill guide 'Members: Karambwan' (cs2 skill_advance_guide_entry_cooking:25) gives 1; wiki Cooking revid 526447 (2011-05-18) gives Karambwan 30 and Poison karambwan 1 | the guide line may mean poison karambwan; decide which the guide entry is
- skill:crafting:snakeskin chaps | xp 50 vs 47 | wiki Crafting revid 526889 (2011-05-18): Snakeskin table 50, training table 47; config 50 | the page disagrees with itself
- skill:hunter:copper longtail | xp 61.5 vs 61 | wiki Hunter training revid 537485 (2011-05-10): catch table 61.5, training guide table 61 (9-19 band) | the page disagrees with itself; 61 looks rounded
- skill:cooking:anchovy_topping | config xp 39.0 vs wiki xp 182 | content/647/scripts/skill_cooking/configs/cooking_inv/configs/pizza/pizza.struct:1; wiki Cooking (source wiki-cooking) | config equals wiki 182 minus 'Plain pizza' 143; the wiki does not say 182 is cumulative
- skill:cooking:cooking_generic_drunk_dragon | config xp 60.0 vs wiki xp 160 | content/647/scripts/skill_cooking/configs/cooking_source/cooking_generic.dbrow:455; wiki Cooking (source wiki-cooking) | config and dated 2011 wiki disagree; decide which is 2011
- skill:cooking:cooking_generic_lava_eel | config xp 140.0 vs wiki xp 30 | content/647/scripts/skill_cooking/configs/cooking_source/cooking_generic.dbrow:105; wiki Cooking (source wiki-cooking) | config and dated 2011 wiki disagree; decide which is 2011
- skill:cooking:meat_topping | config xp 26.0 vs wiki xp 169 | content/647/scripts/skill_cooking/configs/cooking_inv/configs/pizza/pizza.struct:15; wiki Cooking (source wiki-cooking) | config equals wiki 169 minus 'Plain pizza' 143; the wiki does not say 169 is cumulative
- skill:cooking:pineapple_topping | config xp 45.0 vs wiki xp 195 | content/647/scripts/skill_cooking/configs/cooking_inv/configs/pizza/pizza.struct:8; wiki Cooking (source wiki-cooking) | config and dated 2011 wiki disagree; decide which is 2011
- skill:crafting:studded_body | config xp 40.0 vs wiki xp 65 | content/647/scripts/skill_crafting/configs/studded/studded.struct:3; wiki Crafting (source wiki-crafting) | config equals wiki 65 minus 'Leather body' 25; the wiki does not say 65 is cumulative
- skill:crafting:studded_chaps | config xp 42.0 vs wiki xp 69 | content/647/scripts/skill_crafting/configs/studded/studded.struct:11; wiki Crafting (source wiki-crafting) | config equals wiki 69 minus 'Leather chaps' 27; the wiki does not say 69 is cumulative
