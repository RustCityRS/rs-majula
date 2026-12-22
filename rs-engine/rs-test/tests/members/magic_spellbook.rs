//! The standard spellbook's 2011 spells that 289 does not have (interface 192):
//! Lvl-6 Enchant, the ten Enchant Crossbow Bolt spells (interface 432),
//! Mobilising Armies Teleport, Teleport to Ape Atoll, Teleother Lumbridge,
//! Falador and Camelot (interface 326) and Bones to Peaches. Levels, runes and
//! experience are the cache's tooltips and the 2011 wiki's spell pages.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::names::{BACKPACK, com, iface};
use rs_test::runner;
use rs_util::Pid;
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const MAGIC: usize = 6;
/// Lumbridge, outside the castle.
const TILE: (u16, u16) = (3222, 3218);

fn id(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .objs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no obj {name}"))
        .id
}

/// A player at Lumbridge with `magic` and the backpack given, slot by slot.
fn caster(engine: &mut Engine, name: &str, magic: u16, items: &[(&str, u32)]) -> HarnessClient {
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    engine.cycle();
    engine.harness_telejump(client.pid, TILE.0, 0, TILE.1);
    give(engine, &client, magic, items);
    engine.cycle();
    client.packets();
    client
}

fn give(engine: &mut Engine, client: &HarnessClient, magic: u16, items: &[(&str, u32)]) {
    let ids: Vec<TypeId> = items.iter().map(|(n, _)| id(engine, n)).collect();
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.stats.base_levels[MAGIC] = magic;
    player.stats.levels[MAGIC] = magic;
    let backpack = player.invs.get_mut(&inv).expect("backpack");
    for (slot, (&obj, (_, count))) in ids.iter().zip(items).enumerate() {
        backpack.set(slot as u16, obj, *count);
    }
}

fn ticks(engine: &mut Engine, client: &mut HarnessClient, n: usize) {
    for _ in 0..n {
        engine.cycle();
        client.packets();
    }
}

fn count(engine: &Engine, pid: Pid, name: &str) -> u32 {
    let obj = id(engine, name);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let backpack = engine.harness_player(pid).unwrap().invs.get(&inv).unwrap();
    (0..backpack.capacity as u16)
        .filter_map(|s| backpack.get(s))
        .filter(|i| i.obj == obj)
        .map(|i| i.num)
        .sum()
}

fn xp(engine: &Engine, pid: Pid) -> i32 {
    engine.harness_player(pid).unwrap().stats.xp[MAGIC]
}

fn coord(engine: &Engine, pid: Pid) -> (i32, i32) {
    let c = engine.harness_player(pid).unwrap().pathing.coord;
    (c.x() as i32, c.z() as i32)
}

fn set_varp(engine: &mut Engine, pid: Pid, name: &str, value: i32) {
    let varp = engine.cache.varps.get_by_debugname(name).unwrap().id;
    engine
        .harness_player_mut(pid)
        .unwrap()
        .vars
        .set(varp.g2(), VarValue::Int(value));
}

fn cast_on(client: &mut HarnessClient, spell: &str, slot: u16, obj: TypeId) {
    client.if_button_t(com(spell), u16::MAX, TypeId::NULL, BACKPACK, slot, obj);
}

fn messages(client: &mut HarnessClient, engine: &mut Engine, n: usize) -> Vec<String> {
    let mut said = Vec::new();
    for _ in 0..n {
        engine.cycle();
        said.extend(
            HarnessClient::game_messages(&client.packets())
                .into_iter()
                .map(|(_, t)| t),
        );
    }
    said
}

/// Lvl-6 Enchant (wiki Enchant Level 6 Jewellery, rev 530861): onyx ring,
/// necklace, bracelet and amulet make a ring of stone, a berserker necklace, a
/// regeneration bracelet and an amulet of fury; level 87, 20 earth, 20 fire and
/// a cosmic rune, 97 experience.
#[test]
fn lvl_6_enchant_turns_onyx_jewellery() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        for (from, to) in [
            ("onyx_ring", "enchanted_onyx_ring"),
            ("onyx_necklace", "jewl_beserker_necklace"),
            ("jewl_onyx_bracelet", "jewl_bracelet_regen"),
            ("strung_onyx_amulet", "enchanted_onyx_amulet"),
        ] {
            let items = [
                ("earthrune", 20),
                ("firerune", 20),
                ("cosmicrune", 1),
                (from, 1),
            ];
            let mut client = caster(engine, "onyx", 87, &items);
            let before = xp(engine, client.pid);
            cast_on(&mut client, "magic:com_88", 3, id(engine, from));
            ticks(engine, &mut client, 4);
            assert_eq!(count(engine, client.pid, from), 0, "{from}");
            assert_eq!(count(engine, client.pid, to), 1, "{from} to {to}");
            assert_eq!(count(engine, client.pid, "earthrune"), 0);
            assert_eq!(count(engine, client.pid, "cosmicrune"), 0);
            assert_eq!(xp(engine, client.pid) - before, 970);
        }
    });
}

/// Below level 87 the spell refuses, and nothing is taken.
#[test]
fn lvl_6_enchant_needs_level_87() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let items = [
            ("earthrune", 20),
            ("firerune", 20),
            ("cosmicrune", 1),
            ("onyx_ring", 1),
        ];
        let mut client = caster(engine, "lowonyx", 86, &items);
        cast_on(&mut client, "magic:com_88", 3, id(engine, "onyx_ring"));
        let said = messages(&mut client, engine, 4);
        assert!(
            said.contains(&"Your Magic level is not high enough for this spell.".to_string()),
            "{said:?}"
        );
        assert_eq!(count(engine, client.pid, "onyx_ring"), 1);
        assert_eq!(count(engine, client.pid, "cosmicrune"), 1);
    });
}

/// The ten bolt spells: layer, level, runes, experience, bolt and its enchanted
/// pair, from the cache's interface 432 and the wiki's Enchant Crossbow Bolt
/// (rev 530840) and its spell pages.
#[allow(clippy::type_complexity)]
const BOLTS: [(&str, u16, &[(&str, u32)], i32, &str, &str); 10] = [
    (
        "layera",
        4,
        &[("airrune", 2), ("cosmicrune", 1)],
        90,
        "opal_bolt",
        "xbows_crossbow_bolts_bronze_tipped_opal_enchanted",
    ),
    (
        "layere",
        7,
        &[("waterrune", 1), ("mindrune", 1), ("cosmicrune", 1)],
        170,
        "xbows_crossbow_bolts_mithril_tipped_sapphire",
        "xbows_crossbow_bolts_mithril_tipped_sapphire_enchanted",
    ),
    (
        "layerb",
        14,
        &[("earthrune", 2), ("cosmicrune", 1)],
        190,
        "xbows_crossbow_bolts_blurite_tipped_jade",
        "xbows_crossbow_bolts_blurite_tipped_jade_enchanted",
    ),
    (
        "layerc",
        24,
        &[("waterrune", 2), ("cosmicrune", 1)],
        290,
        "pearl_bolt",
        "xbows_crossbow_bolts_iron_tipped_pearl_enchanted",
    ),
    (
        "layerf",
        27,
        &[("airrune", 3), ("naturerune", 1), ("cosmicrune", 1)],
        370,
        "xbows_crossbow_bolts_mithril_tipped_emerald",
        "xbows_crossbow_bolts_mithril_tipped_emerald_enchanted",
    ),
    (
        "layerd",
        29,
        &[("firerune", 2), ("cosmicrune", 1)],
        330,
        "xbows_crossbow_bolts_steel_tipped_redtopaz",
        "xbows_crossbow_bolts_steel_tipped_redtopaz_enchanted",
    ),
    (
        "layerg",
        49,
        &[("firerune", 5), ("bloodrune", 1), ("cosmicrune", 1)],
        590,
        "xbows_crossbow_bolts_adamantite_tipped_ruby",
        "xbows_crossbow_bolts_adamantite_tipped_ruby_enchanted",
    ),
    (
        "layerh",
        57,
        &[("earthrune", 10), ("lawrune", 2), ("cosmicrune", 1)],
        670,
        "xbows_crossbow_bolts_adamantite_tipped_diamond",
        "xbows_crossbow_bolts_adamantite_tipped_diamond_enchanted",
    ),
    (
        "layeri",
        68,
        &[("earthrune", 15), ("soulrune", 1), ("cosmicrune", 1)],
        780,
        "xbows_crossbow_bolts_runite_tipped_dragonstone",
        "xbows_crossbow_bolts_runite_tipped_dragonstone_enchanted",
    ),
    (
        "layerj",
        87,
        &[("firerune", 20), ("deathrune", 1), ("cosmicrune", 1)],
        970,
        "xbows_crossbow_bolts_runite_tipped_onyx",
        "xbows_crossbow_bolts_runite_tipped_onyx_enchanted",
    ),
];

/// Each gem's row, clicked with Enchant 1 stack, turns ten of its bolts into
/// the enchanted pair, takes its runes and pays its experience.
#[test]
fn each_bolt_spell_enchants_a_stack_of_ten() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        for (layer, level, runes, exp, bolt, enchanted) in BOLTS {
            let mut items: Vec<(&str, u32)> = runes.to_vec();
            items.push((bolt, 12));
            let mut client = caster(engine, "bolter", level, &items);
            // the spellbook's Enchant Crossbow Bolt opens the interface
            client.if_button(1, com("magic:xbows_enchant"), u16::MAX, TypeId::NULL);
            ticks(engine, &mut client, 2);
            assert!(
                engine
                    .harness_player(client.pid)
                    .unwrap()
                    .is_interface_open(iface("xbows_enchant_bolt")),
                "{layer}: interface 432 is open"
            );
            let before = xp(engine, client.pid);
            let row = com(&format!("xbows_enchant_bolt:{layer}"));
            client.if_button(1, row, u16::MAX, TypeId::NULL);
            ticks(engine, &mut client, 3);
            assert_eq!(
                count(engine, client.pid, bolt),
                2,
                "{layer}: ten of twelve go"
            );
            assert_eq!(count(engine, client.pid, enchanted), 10, "{layer}");
            for (rune, _) in runes {
                assert_eq!(count(engine, client.pid, rune), 0, "{layer}: {rune}");
            }
            assert_eq!(xp(engine, client.pid) - before, exp, "{layer}");
        }
    });
}

/// Enchant 5 stacks casts five times, a stack of ten bolts each.
#[test]
fn five_stacks_cast_five_times() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let items = [("airrune", 10), ("cosmicrune", 5), ("opal_bolt", 60)];
        // level 99 by xp: casting pays xp, and a level set without it falls back
        let mut client = caster(engine, "fivestacks", 99, &items);
        engine.harness_add_xp(client.pid, MAGIC, 130_344_310);
        engine.cycle();
        client.if_button(1, com("magic:xbows_enchant"), u16::MAX, TypeId::NULL);
        ticks(engine, &mut client, 2);
        let before = xp(engine, client.pid);
        client.if_button(2, com("xbows_enchant_bolt:layera"), u16::MAX, TypeId::NULL);
        ticks(engine, &mut client, 40);
        assert_eq!(count(engine, client.pid, "opal_bolt"), 10);
        assert_eq!(
            count(
                engine,
                client.pid,
                "xbows_crossbow_bolts_bronze_tipped_opal_enchanted"
            ),
            50
        );
        assert_eq!(count(engine, client.pid, "cosmicrune"), 0);
        assert_eq!(xp(engine, client.pid) - before, 450);
    });
}

/// A level too low for the gem refuses, and the bolts stay.
#[test]
fn a_bolt_spell_above_the_level_is_refused() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let items = [
            ("earthrune", 20),
            ("cosmicrune", 1),
            ("deathrune", 1),
            ("firerune", 20),
            ("xbows_crossbow_bolts_runite_tipped_onyx", 10),
        ];
        let mut client = caster(engine, "lowbolter", 86, &items);
        client.if_button(1, com("magic:xbows_enchant"), u16::MAX, TypeId::NULL);
        ticks(engine, &mut client, 2);
        client.if_button(1, com("xbows_enchant_bolt:layerj"), u16::MAX, TypeId::NULL);
        let said = messages(&mut client, engine, 3);
        assert!(
            said.contains(&"Your Magic level is not high enough for this spell.".to_string()),
            "{said:?}"
        );
        assert_eq!(
            count(
                engine,
                client.pid,
                "xbows_crossbow_bolts_runite_tipped_onyx"
            ),
            10
        );
    });
}

/// Mobilising Armies Teleport: level 10, one law, air and water rune, 19
/// experience (cache tooltip; wiki rev 543744), landing within two squares of
/// the Command Centre tile (2413, 2848).
#[test]
fn mobilising_armies_teleport_lands_at_the_command_centre() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let items = [("lawrune", 1), ("airrune", 1), ("waterrune", 1)];
        let mut client = caster(engine, "mobilise", 10, &items);
        let before = xp(engine, client.pid);
        client.if_button(1, com("magic:sb10a"), u16::MAX, TypeId::NULL);
        ticks(engine, &mut client, 8);
        let (x, z) = coord(engine, client.pid);
        assert!((x - 2413).abs() <= 2 && (z - 2848).abs() <= 2, "{x},{z}");
        assert_eq!(count(engine, client.pid, "lawrune"), 0);
        assert_eq!(xp(engine, client.pid) - before, 190);
    });
}

/// Ape Atoll: refused until the Awowogei part of Recipe for Disaster is done;
/// then two law, fire and water runes and a banana take the caster to the
/// temple of Marimbo, beside Hafuba (level 1, 2797, 2798).
#[test]
fn ape_atoll_teleport_needs_the_awowogei_quest_and_a_banana() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let items = [
            ("lawrune", 2),
            ("firerune", 2),
            ("waterrune", 2),
            ("banana", 1),
        ];
        let mut client = caster(engine, "apeatoll", 64, &items);
        client.if_button(1, com("magic:ape_teleport"), u16::MAX, TypeId::NULL);
        let said = messages(&mut client, engine, 4);
        assert!(said.contains(&"You need to have completed the Awowogei section of the Recipe for Disaster Quest to use this spell.".to_string()), "{said:?}");
        assert_eq!(coord(engine, client.pid), (TILE.0 as i32, TILE.1 as i32));
        assert_eq!(count(engine, client.pid, "banana"), 1);

        // hundred_ilm_quest is bits 0-6 of hundred_ilm_var_1; 50 is done
        set_varp(engine, client.pid, "hundred_ilm_var_1", 50);
        let before = xp(engine, client.pid);
        client.if_button(1, com("magic:ape_teleport"), u16::MAX, TypeId::NULL);
        ticks(engine, &mut client, 8);
        let (x, z) = coord(engine, client.pid);
        assert!((x - 2797).abs() <= 2 && (z - 2798).abs() <= 2, "{x},{z}");
        assert_eq!(count(engine, client.pid, "banana"), 0);
        assert_eq!(count(engine, client.pid, "lawrune"), 0);
        assert_eq!(xp(engine, client.pid) - before, 760);
    });
}

/// Without the banana the cast stops with its runes untouched.
#[test]
fn ape_atoll_teleport_takes_a_banana() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let items = [("lawrune", 2), ("firerune", 2), ("waterrune", 2)];
        let mut client = caster(engine, "nobanana", 64, &items);
        set_varp(engine, client.pid, "hundred_ilm_var_1", 50);
        client.if_button(1, com("magic:ape_teleport"), u16::MAX, TypeId::NULL);
        ticks(engine, &mut client, 6);
        assert_eq!(coord(engine, client.pid), (TILE.0 as i32, TILE.1 as i32));
        assert_eq!(count(engine, client.pid, "lawrune"), 2);
    });
}

/// Bones to Peaches: once bought at the Mage Training Arena, every bone up to
/// big bones becomes a peach and dragon bones stay (wiki Update: Potions,
/// Spells and Runes, 17 November 2009; Bones to Peaches, rev 522827).
#[test]
fn bones_to_peaches_turns_bones_up_to_big_bones() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let items = [
            ("naturerune", 2),
            ("waterrune", 4),
            ("earthrune", 4),
            ("bones", 1),
            ("big_bones", 1),
            ("dragon_bones", 1),
        ];
        let mut client = caster(engine, "peaches", 60, &items);
        client.if_button(1, com("magic:com_65"), u16::MAX, TypeId::NULL);
        let said = messages(&mut client, engine, 3);
        assert!(
            said.contains(&"You haven't learnt how to cast this spell yet.".to_string()),
            "{said:?}"
        );
        assert_eq!(count(engine, client.pid, "bones"), 1);

        // magictraining_bonespeaches is bit 22 of magictraining6
        set_varp(engine, client.pid, "magictraining6", 1 << 22);
        let before = xp(engine, client.pid);
        client.if_button(1, com("magic:com_65"), u16::MAX, TypeId::NULL);
        ticks(engine, &mut client, 4);
        assert_eq!(count(engine, client.pid, "peach"), 2);
        assert_eq!(count(engine, client.pid, "bones"), 0);
        assert_eq!(count(engine, client.pid, "big_bones"), 0);
        assert_eq!(count(engine, client.pid, "dragon_bones"), 1);
        assert_eq!(count(engine, client.pid, "naturerune"), 0);
        assert_eq!(xp(engine, client.pid) - before, 355);
    });
}

/// Bones to Bananas takes the same bones since 17 November 2009.
#[test]
fn bones_to_bananas_turns_big_bones_too() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let items = [
            ("earthrune", 2),
            ("waterrune", 2),
            ("naturerune", 1),
            ("bones", 1),
            ("big_bones", 1),
            ("dragon_bones", 1),
        ];
        let mut client = caster(engine, "bigbananas", 15, &items);
        client.if_button(1, com("magic:sb7"), u16::MAX, TypeId::NULL);
        ticks(engine, &mut client, 4);
        assert_eq!(count(engine, client.pid, "banana"), 2);
        assert_eq!(count(engine, client.pid, "big_bones"), 0);
        assert_eq!(count(engine, client.pid, "dragon_bones"), 1);
    });
}

fn target_of(engine: &mut Engine, caster: &HarnessClient, aid: i32) -> HarnessClient {
    let mut target = engine
        .harness_login_returning("tele_target")
        .expect("login");
    engine.cycle();
    engine.harness_telejump(target.pid, TILE.0 + 1, 0, TILE.1);
    set_varp(engine, target.pid, "varplayer_427", aid);
    engine.cycle();
    target.packets();
    let _ = caster;
    target
}

/// Teleother Falador on a player with Accept Aid on: the target is asked on
/// interface 326, Accept takes them to Falador (the Falador Teleport tile);
/// the caster's runes and the 92 experience go at the cast.
#[test]
fn teleother_asks_the_target_and_sends_them_on_accept() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let items = [("soulrune", 1), ("waterrune", 1), ("lawrune", 1)];
        let mut client = caster(engine, "teleother", 82, &items);
        let mut target = target_of(engine, &client, 1);
        let before = xp(engine, client.pid);
        client.op_player_t(
            target.pid,
            com("magic:teleother_falador"),
            u16::MAX,
            TypeId::NULL,
        );
        ticks(engine, &mut client, 6);
        target.packets();
        assert!(
            engine
                .harness_player(target.pid)
                .unwrap()
                .is_interface_open(iface("teleport_other")),
            "the target is asked"
        );
        assert_eq!(xp(engine, client.pid) - before, 920);
        assert_eq!(count(engine, client.pid, "soulrune"), 0);
        target.resume_pausebutton(com("teleport_other:teleport_accept"), u16::MAX);
        ticks(engine, &mut target, 8);
        let (x, z) = coord(engine, target.pid);
        // tele_coord 0_46_52_21_50 (2965,3378); map_findsquare picks within 2.
        assert!((x - 2965).abs() <= 2 && (z - 3378).abs() <= 2, "{x},{z}");
    });
}

/// Decline: the target stays; the cast is still paid (the wiki: "Even if the
/// player declines the request, the XP is obtained and the runes are used").
#[test]
fn teleother_declined_still_costs_the_cast() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let items = [("soulrune", 1), ("lawrune", 1), ("earthrune", 1)];
        let mut client = caster(engine, "teleother2", 74, &items);
        let mut target = target_of(engine, &client, 1);
        client.op_player_t(
            target.pid,
            com("magic:teleother_lumbridge"),
            u16::MAX,
            TypeId::NULL,
        );
        ticks(engine, &mut client, 6);
        target.resume_pausebutton(com("teleport_other:teleport_decline"), u16::MAX);
        ticks(engine, &mut target, 6);
        assert_eq!(
            coord(engine, target.pid),
            (TILE.0 as i32 + 1, TILE.1 as i32)
        );
        assert_eq!(count(engine, client.pid, "soulrune"), 0);
        assert_eq!(xp(engine, client.pid), 840);
    });
}

/// With Accept Aid off the spell does not work: nothing is asked or taken.
#[test]
fn teleother_needs_accept_aid() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let items = [("soulrune", 2), ("lawrune", 1)];
        let mut client = caster(engine, "teleother3", 90, &items);
        let mut target = target_of(engine, &client, 0);
        client.op_player_t(
            target.pid,
            com("magic:teleother_camelot"),
            u16::MAX,
            TypeId::NULL,
        );
        ticks(engine, &mut client, 6);
        target.packets();
        assert!(
            !engine
                .harness_player(target.pid)
                .unwrap()
                .is_interface_open(iface("teleport_other"))
        );
        assert_eq!(count(engine, client.pid, "soulrune"), 2);
        assert_eq!(xp(engine, client.pid), 0);
    });
}
