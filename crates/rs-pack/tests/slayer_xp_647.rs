//! Slayer experience is a number for each monster, not a tenth of its life points. These are the
//! ones the May 2011 monster pages give differently from what stood here, in tenths: Zombie
//! (revid 562987), Bloodveld (522403), Ankou (519000), Hobgoblin (537186), Minotaur (543272),
//! Catablepon (524731), Ogre (545803), Dwarf gang member (529938), Shade (550257).
//! https://wiki.runescape.tylertelis.com/index.php?oldid=562987
//!
//! ```text
//! cargo test -p rs-pack --test slayer_xp_647
//! ```
#![cfg(all(since_647, before_742))]

use std::fs;
use std::path::Path;

const XP: &[(&str, u32)] = &[
    ("zombie_unarmed", 220),
    ("zombie_unarmed2", 220),
    ("zombie_unarmed3", 220),
    ("zombie_unarmed4", 220),
    ("zombie_unarmed5", 220),
    ("zombie_unarmed6", 220),
    ("zombie_unarmed_city1", 220),
    ("zombie_unarmed_city3", 220),
    ("zombie_unarmed_city6", 220),
    ("zombie_unarmed_sewer1", 220),
    ("zombie_unarmed_sewer2", 220),
    ("zombie_unarmed_sewer3", 220),
    ("zombie_unarmed_sewer4", 220),
    ("zombie2_b", 240),
    ("zombie2_c", 240),
    ("zombie2_rural1", 240),
    ("zombie2_rural2", 240),
    ("zombie2_rural3", 240),
    ("zombie2_rural4", 240),
    ("zombie_armed2", 300),
    ("zombie_armed3", 300),
    ("zombie_armed_city1", 300),
    ("zombie_armed_city2", 300),
    ("zombie_armed_city3", 300),
    ("zombie_armed_rural1", 300),
    ("zombie_armed_rural2", 300),
    ("zombie_armed_rural3", 300),
    ("zombie_armed_rural4", 300),
    ("zombie_armed_rural5", 300),
    ("zombie_armed_sewer1", 300),
    ("zombie_armed_sewer2", 300),
    ("zombie_armed_sewer3", 300),
    ("zombie_armed_sewer4", 300),
    ("sos_fam_zombie_unarmed", 400),
    ("sos_fam_zombie_unarmed2", 400),
    ("sos_fam_zombie_unarmed3", 400),
    ("sos_fam_zombie2", 500),
    ("sos_fam_zombie2_b", 500),
    ("sos_fam_zombie2_c", 500),
    ("bloodveld", 1200),
    ("bloodveld_1619", 1200),
    ("sos_death_ankou", 600),
    ("sos_death_ankou2", 650),
    ("sos_death_ankou3", 700),
    ("hobgoblin", 290),
    ("hobgoblin_2685", 290),
    ("hobgoblin_2686", 290),
    ("hobgoblin_2687", 290),
    ("sos_war_minotaur", 100),
    ("sos_pest_catablepon", 400),
    ("sos_pest_catablepon3", 500),
    ("godwars_ancient_ogre", 700),
    ("godwars_ancient_ogre2", 700),
    ("godwars_ancient_ogre3", 700),
    ("favour_gangster_dwarf", 400),
    ("shade_level3", 760),
    ("shadeshadow_level3", 760),
    ("zombie_armed_city2", 300),
    ("sos_fam_zombie2", 500),
    ("sos_fam_zombie2_b", 500),
    ("sos_fam_zombie2_c", 500),
];

#[test]
fn slayer_experience_is_the_monster_s_own() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../content/647/scripts/skill_slayer/configs/slayer.enum");
    let text = fs::read_to_string(path).expect("slayer.enum");
    let table: Vec<&str> = text
        .lines()
        .skip_while(|line| *line != "[slayer_npc_xp]")
        .skip(1)
        .take_while(|line| !line.starts_with('['))
        .collect();
    let wrong: Vec<String> = XP
        .iter()
        .filter(|(npc, xp)| !table.contains(&format!("val={npc},{xp}").as_str()))
        .map(|(npc, xp)| format!("{npc} should give {xp}"))
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
