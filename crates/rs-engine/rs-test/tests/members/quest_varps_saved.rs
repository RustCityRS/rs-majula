//! 289's quest varps are saved at 647.
//!
//! A player's save keeps only the varps whose scope is perm
//! (`player_save::extract_profile`). 647's quest varps are the client's own,
//! so their scope came from the cache, which knows none: until 289's `.varp`
//! files came across, every quest's progress was temp and lost at logout.
//! Each varp `rs-pack/tests/quest_varps_647.tsv` lists -- the quest varps 289
//! and the 647 client share -- must load as perm.

#![cfg(since_530)]

use rs_pack::cache::varp::VarPlayerScope;
use rs_test::runner;
use rs_ver::TypeId;

#[test]
fn every_shared_quest_varp_is_saved() {
    runner::on_loaded_engine(|engine| {
        let mut temp = Vec::new();
        let mut count = 0;
        for line in include_str!("../../../../rs-pack/tests/quest_varps_647.tsv")
            .lines()
            .filter(|l| !l.starts_with('#') && !l.is_empty())
        {
            let f: Vec<&str> = line.split('\t').collect();
            let (name, id) = (f[0], f[1].parse::<u16>().unwrap());
            let varp = engine
                .cache
                .varps
                .get_by_id(TypeId::new(id))
                .unwrap_or_else(|| panic!("no varp {id} ({name})"));
            if varp.scope != VarPlayerScope::Perm {
                temp.push(format!("{name} ({id})"));
            }
            count += 1;
        }
        assert_eq!(count, 47, "quest_varps_647.tsv changed size");
        assert!(temp.is_empty(), "quest varps a save would drop: {temp:?}");
    });
}

/// Family Crest's levers, spells and gauntlet choice: the gauntlets picked are kept.
#[test]
fn family_crests_second_varp_is_saved() {
    runner::on_loaded_engine(|engine| {
        let varp = engine
            .cache
            .varps
            .get_by_debugname("crest_spells_levers_gauntlets")
            .expect("registered");
        assert_eq!(varp.scope, VarPlayerScope::Perm);
    });
}

/// Tai Bwo Wannai Trio's sub-varps are on 289's ids, 321-324, and tbwt_bits,
/// which 289 lacks, on a free one: all cache 786's own, and saved.
#[test]
fn tai_bwo_wannai_trios_varps_are_the_caches_and_saved() {
    runner::on_loaded_engine(|engine| {
        for name in [
            "tbwt_tiadeche",
            "tbwt_lubufu",
            "tbwt_tamayu",
            "varplayer_324",
            "tbwt_bits",
        ] {
            let id = engine
                .cache
                .varps
                .get_by_debugname(name)
                .unwrap_or_else(|| panic!("{name} is not registered"))
                .id;
            assert!(
                id < TypeId::new(2181),
                "{name} ({id}) is one of the cache's varps"
            );
            let varp = engine.cache.varps.get_by_id(id).unwrap();
            assert_eq!(varp.scope, VarPlayerScope::Perm, "{name} is saved");
        }
    });
}

/// Every varp 289 saves is saved at 647 too, where 647 has it under 289's
/// name. The cache knows no scope, so each came over as temp: Dragon
/// Slayer's, Goblin Diplomacy's, Heroes' Quest's, Lost City's and the music
/// and sound options, among others, were lost at every logout.
#[cfg(before_742)]
#[cfg(since_647)]
#[test]
fn every_varp_289_saves_is_saved() {
    runner::on_loaded_engine(|engine| {
        let root =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/289/scripts");
        let mut perm = Vec::new();
        let mut stack = vec![root];
        while let Some(dir) = stack.pop() {
            for entry in std::fs::read_dir(&dir).expect("289 scripts").flatten() {
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                } else if path.extension().is_some_and(|e| e == "varp") {
                    let mut name = None;
                    for line in std::fs::read_to_string(&path).unwrap().lines() {
                        let line = line.trim();
                        if let Some(n) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                            name = Some(n.to_string());
                        } else if line == "scope=perm"
                            && let Some(n) = &name
                        {
                            perm.push(n.clone());
                        }
                    }
                }
            }
        }
        assert!(perm.len() > 200, "289's saved varps: {}", perm.len());
        let temp: Vec<_> = perm
            .iter()
            .filter(|name| {
                engine
                    .cache
                    .varps
                    .get_by_debugname(name)
                    .is_some_and(|v| v.scope != VarPlayerScope::Perm)
            })
            .collect();
        assert!(
            temp.is_empty(),
            "289 saves these, 647 drops them at logout: {temp:?}"
        );
    });
}

/// Unstable Foundations' progress bits are saved: its step hint (varbit
/// 3756, in varp 1021) and its tutorial3_* bits (in tutorial2_tasks2), which
/// the client reads for the quest's hints.
#[cfg(before_742)]
#[cfg(since_647)]
#[test]
fn unstable_foundations_progress_bits_are_saved() {
    runner::on_loaded_engine(|engine| {
        for name in ["varplayer_1021", "tutorial2_tasks2"] {
            let varp = engine
                .cache
                .varps
                .get_by_debugname(name)
                .unwrap_or_else(|| panic!("{name} is not registered"));
            assert_eq!(varp.scope, VarPlayerScope::Perm, "{name} is saved");
        }
    });
}

/// What a tool leprechaun holds is saved: the tools, the scarecrows and the
/// Herblore Habitat's potions are taken from the backpack, so a store that
/// was lost at logout lost the items.
#[cfg(before_742)]
#[cfg(since_647)]
#[test]
fn a_tool_leprechauns_stores_are_saved() {
    runner::on_loaded_engine(|engine| {
        let mut temp = Vec::new();
        for name in [
            "farming_tools_rake",
            "farming_tools_dibber",
            "farming_tools_spade",
            "farming_tools_trowel",
            "farming_tools_secateurs",
            "farming_tools_fairysecateurs",
            "farming_tools_wateringcan",
            "farming_tools_buckets",
            "farming_tools_compost",
            "farming_tools_supercompost",
            "varplayerbit_1778",
            "varplayerbit_8399",
            "varplayerbit_8400",
            "varplayerbit_8401",
            "varplayerbit_8402",
            "varplayerbit_8403",
            "varplayerbit_8404",
        ] {
            let bit = engine
                .cache
                .varpbits
                .get_by_debugname(name)
                .unwrap_or_else(|| panic!("{name} is not registered"));
            let varp = engine
                .cache
                .varps
                .get_by_id(TypeId::new(bit.basevar))
                .unwrap();
            if varp.scope != VarPlayerScope::Perm {
                temp.push(name);
            }
        }
        assert!(temp.is_empty(), "lost at logout: {temp:?}");
    });
}

/// The quest varps 647's quest scripts write that 289 does not share: progress,
/// permissions, once-only rewards and counts, all saved. Interface, cutscene,
/// timer and session values are left temp and are not listed.
#[cfg(before_742)]
#[cfg(since_647)]
#[test]
fn quest_progress_varps_are_saved() {
    const SAVED: [&str; 120] = [
        "fenk_quest",
        "fenk_flags",
        "ahoy_varbits_1",
        "onesmallfavourmulti",
        "mdaughter_var",
        "dwarfrock_main",
        "main_feud_var",
        "feud_var_multi",
        "deserttreasuremain",
        "ics_little_multi",
        "main_ics_var",
        "ics_little_multi_extra",
        "tog_minigame",
        "zombie_ogre",
        "lost_tribe",
        "quest_wanted",
        "quest_wanted2",
        "makinghistory",
        "main_ratcatch_var",
        "ratcatch_var_multi",
        "elid_main",
        "devious_base",
        "handsand_transmit",
        "enakh_quest_expositbits",
        "enakh_varbits",
        "varplayer_655",
        "fever_cannon_var",
        "fever_extra_var",
        "fever_storage_var",
        "fairytale_multi",
        "varplayer_678",
        "varplayer_679",
        "hundred_dave",
        "hundred_dwarf",
        "varplayer_683",
        "myreque_2_main_var",
        "myreque2_multivar",
        "soulbane",
        "soulbane2",
        "soulbane_unprotected",
        "soulbane_unprotected2",
        "rag_quest",
        "varplayer_715",
        "rag_bone_2",
        "royal_questvarbits",
        "royal_varbits",
        "dttd_base",
        "queencure_multi",
        "lunar_quest",
        "lunar_quest1",
        "lunar_quest2",
        "lunar_quest3",
        "lunar_quest4",
        "lunar_quest5",
        "farming_varp_16",
        "eyeglo_var1",
        "eyeglo_var2",
        "myreque_3_main_var",
        "myreque3_multivar",
        "quest_slug2",
        "elemental_quest_2_bits",
        "elemental_quest_2_bits_2",
        "myarm_quest",
        "tourtrap_qip_var",
        "zep_var",
        "eaglepeak",
        "eaglepeak2",
        "anma_base_1",
        "contact_master",
        "peng_var",
        "peng_var2",
        "fris_r1",
        "fris_r2",
        "surok_main",
        "olaf_var",
        "olaf_extra_var",
        "olaf2_extra_var",
        "slice_base",
        "grim_main",
        "grim_second",
        "pog_var1",
        "roots",
        "scab_1",
        "catcon_1",
        "catcon_4",
        "ken_var1",
        "icemt_base",
        "smki_1",
        "rocko_var_1",
        "rocko_var_2",
        "rocko_harry_hand_varp",
        "sum1_var1",
        "firedup_1",
        "firedup_2",
        "firedup_6",
        "zemo_base1",
        "swept1",
        "swept2",
        "arena_var2",
        "motwl_xmas08",
        "phoenix_main_var",
        "phoenix_dungeon_var",
        "chosen_base",
        "chosen_bits",
        "mah1_perm1",
        "mah1_perm2",
        "mah3_base1",
        "ra3_base",
        "mah4_base1",
        "mah4_base2",
        "mah4_base3",
        "mah4_base4",
        "thigui_main",
        "thigui_values",
        "thigui_hanky",
        "vkq1_varp1",
        "vkq3_varp1",
        "glo3_var1",
        "lunarfm_main3",
        "easter11_base",
    ];
    runner::on_loaded_engine(|engine| {
        let temp: Vec<&str> = SAVED
            .into_iter()
            .filter(|name| {
                engine
                    .cache
                    .varps
                    .get_by_debugname(name)
                    .unwrap_or_else(|| panic!("{name} is not registered"))
                    .scope
                    != VarPlayerScope::Perm
            })
            .collect();
        assert!(temp.is_empty(), "a save would drop these: {temp:?}");
    });
}
