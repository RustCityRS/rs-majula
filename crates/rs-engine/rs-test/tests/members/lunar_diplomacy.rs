//! Lunar Diplomacy, part 1: Lokar Searunner's start in Rellekka, Brundt's seal of passage and the
//! sail to the Pirates' Cove (dialogue: 2013 transcript, rev 8495653, quest unchanged since).

#![cfg(all(since_647, before_742))]

use rs_util::{Nid, Pid};
use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_grid::CoordGrid;
use rs_pack::cache::VarValue;
use rs_pack::types::{LocAngle, LocShape, NpcStat};
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::names::{BACKPACK, com};
use rs_test::runner;
use rs_test::talk::{converse, talk_to};
use rs_test::world;
use rs_ver::TypeId;
use rsmod::rsmod::collision::collision_strategy::CollisionType;
use std::sync::Mutex;

// Stat indexes of 647's skill order.
const DEFENCE: usize = 1;
const MAGIC: usize = 6;
const WOODCUTTING: usize = 8;
const FIREMAKING: usize = 11;
const CRAFTING: usize = 12;
const MINING: usize = 14;
const HERBLORE: usize = 15;

static TURN: Mutex<()> = Mutex::new(());

fn npc(engine: &Engine, name: &str) -> (Nid, u16, u16) {
    let id = engine.cache.npcs.get_by_debugname(name).unwrap().id;
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .filter(|n| n.npc.uid.id() == id)
        .map(|n| (n.npc.uid.nid(), n.npc.pathing.coord))
        .map(|(nid, c)| (nid, c.x(), c.z()))
        .next()
        .unwrap_or_else(|| panic!("npc {name} is spawned"))
}

fn set_varp(engine: &mut Engine, pid: Pid, name: &str, value: i32) {
    let varp = engine.cache.varps.get_by_debugname(name).unwrap().id;
    engine
        .harness_player_mut(pid)
        .unwrap()
        .vars
        .set(varp.g2(), VarValue::Int(value));
}

fn quest(engine: &Engine, pid: Pid) -> i32 {
    let varp = engine.cache.varps.get_by_debugname("lunar_quest").unwrap().id;
    engine
        .harness_player(pid)
        .unwrap()
        .vars
        .get(varp.g2())
        .as_int()
        & 0xFFFFF
}

/// A player in Rellekka beside npc `name`, who meets (or, with `fit` false, misses Magic) the
/// start's requirements.
fn visitor(engine: &mut Engine, who: &str, name: &str, fit: bool) -> (HarnessClient, Nid) {
    engine.harness_reset();
    let (nid, x, z) = npc(engine, name);
    let client = engine.harness_login_returning(who).expect("login");
    engine.tick();
    let (sx, sz) = [(1i8, 0i8), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .filter(|&(dx, dz)| rsmod::can_travel(0, x, z, dx, dz, 1, 0, CollisionType::Normal))
        .map(|(dx, dz)| (x.wrapping_add_signed(dx as i16), z.wrapping_add_signed(dz as i16)))
        .find(|&(x, z)| !rsmod::is_flagged(x, z, 0, 0x100 | 0x200000))
        .expect("a walkable tile beside the npc");
    engine.harness_telejump(client.pid, sx, 0, sz);
    let needs = [
        (CRAFTING, 61),
        (DEFENCE, 40),
        (FIREMAKING, 49),
        (MINING, 60),
        (HERBLORE, 5),
        (MAGIC, if fit { 65 } else { 64 }),
        (WOODCUTTING, 55),
    ];
    let player = engine.harness_player_mut(client.pid).unwrap();
    for (stat, level) in needs {
        player.stats.levels[stat] = level;
        player.stats.base_levels[stat] = level;
    }
    for (varp, value) in [("zanaris", 6), ("viking", 10), ("runemysteries", 6), ("zombiequeen", 15)] {
        set_varp(engine, client.pid, varp, value);
    }
    let mut client = client;
    for _ in 0..3 {
        engine.tick();
    }
    client.packets();
    (client, nid)
}

fn seals(engine: &Engine, pid: Pid) -> u32 {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let seal = engine.cache.objs.get_by_debugname("lunar_seal_of_passage").unwrap().id;
    engine.harness_player(pid).unwrap().invs.get(&inv).unwrap().total(seal)
}

#[test]
fn lokar_starts_brundt_gives_the_seal_and_lokar_sails_to_the_cove() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, lokar) = visitor(engine, "lunar_a", "lokar_searunner", true);
        talk_to(&mut client, lokar);
        let talk = converse(
            engine,
            &mut client,
            &["You've been away", "Why did you leave?", "Why not, I've always"],
            400,
        );
        assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
        assert!(
            talk.said("Don't talk to me outerlander! I don't have time for the likes of you!"),
            "{:?}",
            talk.texts
        );
        assert_eq!(quest(engine, client.pid), 10, "Lokar starts the quest");

        let (mut client, brundt) = visitor(engine, "lunar_b", "viking_brundt", true);
        set_varp(engine, client.pid, "lunar_quest", 10);
        talk_to(&mut client, brundt);
        let talk = converse(engine, &mut client, &[], 300);
        assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
        assert!(talk.said("A seal of passage? Whatever for?"), "{:?}", talk.texts);
        assert_eq!(seals(engine, client.pid), 1, "Brundt gives the seal");

        // Back to Lokar with the seal: he sails the player to the Pirates' Cove (map square 34,59).
        let (nid, lx, lz) = npc(engine, "lokar_searunner");
        engine.harness_telejump(client.pid, lx + 1, 0, lz);
        for _ in 0..3 {
            engine.tick();
        }
        talk_to(&mut client, nid);
        let talk = converse(engine, &mut client, &["Arrr! Yar!"], 400);
        assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
        assert!(talk.said("I suppose that will have to do."), "{:?}", talk.texts);
        let c = engine.harness_player(client.pid).unwrap().pathing.coord;
        assert!(
            c.x() / 64 == 34 && c.z() / 64 == 59,
            "at the Pirates' Cove, not {},{}",
            c.x(),
            c.z()
        );
    });
}

#[test]
fn lokar_turns_away_a_player_whose_magic_is_too_low() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, lokar) = visitor(engine, "lunar_c", "lokar_searunner", false);
        talk_to(&mut client, lokar);
        let talk = converse(engine, &mut client, &[], 200);
        assert!(
            talk.said("Your skills are blatantly lacking. You need to go practice more!"),
            "{:?}",
            talk.texts
        );
        assert_eq!(quest(engine, client.pid), 0, "the quest is not started");
    });
}


// ---- Part 2: the Lady Zay voyage (2013 transcript, rev 8495653) ----

/// An npc of type `name` on map square (`sx`,`sz`): (nid, x, level, z).
fn npc_in(engine: &Engine, name: &str, sx: u16, sz: u16) -> (Nid, u16, u8, u16) {
    let id = engine.cache.npcs.get_by_debugname(name).unwrap().id;
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .filter(|n| n.npc.uid.id() == id)
        .map(|n| (n.npc.uid.nid(), n.npc.pathing.coord))
        .map(|(nid, c)| (nid, c.x(), c.y(), c.z()))
        .find(|&(_, x, _, z)| x / 64 == sx && z / 64 == sz)
        .unwrap_or_else(|| panic!("npc {name} is spawned on {sx},{sz}"))
}

/// A walkable tile beside (x, z) on `level`.
fn beside(x: u16, level: u8, z: u16) -> (u16, u16) {
    [(1i8, 0i8), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .filter(|&(dx, dz)| rsmod::can_travel(level, x, z, dx, dz, 1, 0, CollisionType::Normal))
        .map(|(dx, dz)| (x.wrapping_add_signed(dx as i16), z.wrapping_add_signed(dz as i16)))
        .find(|&(x, z)| !rsmod::is_flagged(x, z, level, 0x100 | 0x200000))
        .expect("a walkable tile beside it")
}

fn obj_id(engine: &Engine, name: &str) -> rs_ver::TypeId {
    engine.cache.objs.get_by_debugname(name).unwrap().id
}

fn held(engine: &Engine, pid: Pid, name: &str) -> u32 {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let obj = obj_id(engine, name);
    engine.harness_player(pid).unwrap().invs.get(&inv).unwrap().total(obj)
}

fn give(engine: &mut Engine, pid: Pid, slot: u16, name: &str) {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let obj = obj_id(engine, name);
    engine
        .harness_player_mut(pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot, obj, 1);
}

fn set_varbit(engine: &mut Engine, pid: Pid, name: &str, value: i32) {
    let bit = engine.cache.varpbits.get_by_debugname(name).unwrap();
    let (varp, lsb, msb) = (bit.basevar, bit.start_bit as u32, bit.end_bit as u32);
    let width = msb - lsb + 1;
    let mask = ((1i64 << width) - 1) as i32;
    let vars = &mut engine.harness_player_mut(pid).unwrap().vars;
    let cur = vars.get(varp).as_int();
    vars.set(varp, VarValue::Int((cur & !(mask << lsb)) | ((value & mask) << lsb)));
}

fn varbit(engine: &Engine, pid: Pid, name: &str) -> i32 {
    let bit = engine.cache.varpbits.get_by_debugname(name).unwrap();
    let (lsb, width) = (bit.start_bit as u32, bit.end_bit as u32 - bit.start_bit as u32 + 1);
    let cur = engine.harness_player(pid).unwrap().vars.get(bit.basevar).as_int();
    (cur >> lsb) & ((1i64 << width) - 1) as i32
}

/// A player with the seal, on the Lady Zay at the cove, beside npc `name`, at quest stage `stage`.
fn aboard(engine: &mut Engine, who: &str, name: &str, stage: i32) -> (HarnessClient, Nid) {
    engine.harness_reset();
    let (nid, x, level, z) = npc_in(engine, name, 34, 59);
    let mut client = engine.harness_login_returning(who).expect("login");
    engine.tick();
    let (sx, sz) = beside(x, level, z);
    engine.harness_telejump(client.pid, sx, level, sz);
    set_varp(engine, client.pid, "lunar_quest", stage);
    give(engine, client.pid, 0, "lunar_seal_of_passage");
    for _ in 0..3 {
        engine.tick();
    }
    client.packets();
    (client, nid)
}

fn chat(engine: &mut Engine, client: &mut HarnessClient, nid: Nid, choices: &[&str]) -> rs_test::talk::Conversation {
    talk_to(client, nid);
    let talk = converse(engine, client, choices, 600);
    assert!(talk.unanswered.is_none(), "{:?} after {:?}", talk.unanswered, talk.texts);
    talk
}

#[test]
fn lunar_diplomacy_the_crew_send_the_player_round_the_ship_to_the_cabin_boy() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, bentley) = aboard(engine, "lunar_d", "lunar_pirate_captain", 30);
        let pid = client.pid;
        // The first talk: the stowaway, then the ship, then asking to sail round the cove.
        let talk = chat(
            engine,
            &mut client,
            bentley,
            &["I was hoping you could tell me a bit about your ship", "Can we sail to Lunar Isle now?"],
        );
        assert!(talk.said("Stowaway! Stowaway!"), "{:?}", talk.texts);
        assert!(talk.said("Well... THAT was deduced strange!"), "{:?}", talk.texts);
        assert_eq!(quest(engine, pid), 40);
        // Going in circles.
        let talk = chat(engine, &mut client, bentley, &[]);
        assert!(talk.said("BUT WE HAVEN'T BUDGED AN INCH!"), "{:?}", talk.texts);
        // Jack, the navigator, one floor below.
        let (jack, x, level, z) = npc_in(engine, "lunar_pirate_navigator_multi", 34, 59);
        let (sx, sz) = beside(x, level, z);
        engine.harness_telejump(pid, sx, level, sz);
        for _ in 0..3 {
            engine.tick();
        }
        let talk = chat(engine, &mut client, jack, &[]);
        assert!(talk.said("Oh, I'm sooooo scared now."), "{:?}", talk.texts);
        assert_eq!(quest(engine, pid), 45);
        // Back to the captain: "Hello again".
        let (_, x, level, z) = npc_in(engine, "lunar_pirate_captain", 34, 59);
        let (sx, sz) = beside(x, level, z);
        engine.harness_telejump(pid, sx, level, sz);
        for _ in 0..3 {
            engine.tick();
        }
        let talk = chat(engine, &mut client, bentley, &[]);
        assert!(talk.said("Hello again."), "{:?}", talk.texts);
        assert_eq!(quest(engine, pid), 50);
        // Jack again: the jinx.
        let (_, jx, jl, jz) = npc_in(engine, "lunar_pirate_navigator_multi", 34, 59);
        let (sx, sz) = beside(jx, jl, jz);
        engine.harness_telejump(pid, sx, jl, sz);
        for _ in 0..3 {
            engine.tick();
        }
        let talk = chat(engine, &mut client, jack, &[]);
        assert!(talk.said("I never knew the human body could contain so many mackerel."), "{:?}", talk.texts);
        assert_eq!(quest(engine, pid), 60);
        // The four crew, in order, then the cabin boy.
        for (name, line, stage) in [
            ("lunar_pirate_lookout", "throwing them over board is quicker.", 70),
            ("lunar_pirate_cook", "I gots ter be honest, I never trust any food I ain't prepared meself!", 80),
            ("lunar_pirate_generic_pirate_9", "Other than the First Mate, no I didn't see anyone slip away from the feast.", 90),
            ("lunar_pirate_first_mate", "Pirates Regulation #445-328.", 100),
            ("lunar_pirate_cabin_boy", "put them together then light it with a tinderbox.", 110),
        ] {
            let (nid, x, level, z) = npc_in(engine, name, 34, 59);
            let (sx, sz) = beside(x, level, z);
            engine.harness_telejump(pid, sx, level, sz);
            for _ in 0..3 {
                engine.tick();
            }
            let talk = chat(engine, &mut client, nid, &[]);
            assert!(talk.said(line), "{name}: {:?}", talk.texts);
            assert_eq!(quest(engine, pid), stage, "{name}");
        }
        assert_eq!(held(engine, pid, "bullseye_lantern_unlit"), 1);
        assert_eq!(held(engine, pid, "bullseye_lantern_lens_lunar_quest"), 1);
        assert_eq!(varbit(engine, pid, "lunar_quest_symbolpres1"), 1);
    });
}

#[test]
fn lunar_diplomacy_the_lantern_finds_five_symbols_and_the_ship_reaches_the_isle() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, bentley) = aboard(engine, "lunar_e", "lunar_pirate_captain", 110);
        let pid = client.pid;
        let lens = obj_id(engine, "bullseye_lantern_lens_lunar_quest");
        let plain = obj_id(engine, "bullseye_lantern_unlit");
        for bit in 1..=5 {
            set_varbit(engine, pid, &format!("lunar_quest_symbolpres{bit}"), 1);
        }
        give(engine, pid, 1, "bullseye_lantern_unlit");
        give(engine, pid, 2, "bullseye_lantern_lens_lunar_quest");
        give(engine, pid, 3, "tinderbox");
        engine.harness_player_mut(pid).unwrap().stats.levels[FIREMAKING] = 49;
        engine.harness_player_mut(pid).unwrap().stats.base_levels[FIREMAKING] = 49;
        client.packets();
        // The lens on the lantern, then the tinderbox on the result.
        client.if_button_t(BACKPACK, 2, lens, BACKPACK, 1, plain);
        for _ in 0..4 {
            engine.tick();
        }
        assert_eq!(held(engine, pid, "bullseye_lantern_unlit_lunar_quest"), 1);
        assert_eq!(held(engine, pid, "bullseye_lantern_lens_lunar_quest"), 0);
        let unlit = obj_id(engine, "bullseye_lantern_unlit_lunar_quest");
        let tinder = obj_id(engine, "tinderbox");
        client.if_button_t(BACKPACK, 3, tinder, BACKPACK, 1, unlit);
        for _ in 0..4 {
            engine.tick();
        }
        assert_eq!(held(engine, pid, "bullseye_lantern_lit_lunar_quest"), 1);
        let lit = obj_id(engine, "bullseye_lantern_lit_lunar_quest");

        // Rub out the five symbols: the lantern used on each.
        let symbols = [
            ("quest_lunar_support_symbol_multi", 0u8, 48u16, 17u16),
            ("quest_lunar_cannon_symbol_multi", 3, 51, 9),
            ("quest_lunar_sack_pile_symbol_multi", 0, 50, 14),
            ("quest_lunar_wallchart_symbol_multi", 2, 46, 14),
            ("quest_lunar_chest_symbol_multi", 0, 47, 35),
        ];
        for (i, (loc, level, lx, lz)) in symbols.into_iter().enumerate() {
            let id = engine.cache.locs.get_by_debugname(loc).unwrap().id;
            let (x, z) = (34 * 64 + lx, 59 * 64 + lz);
            let (sx, sz) = beside(x, level, z);
            engine.harness_telejump(pid, sx, level, sz);
            for _ in 0..3 {
                engine.tick();
            }
            client.packets();
            client.op_loc_t(x, z, id, BACKPACK, 1, lit);
            let talk = converse(engine, &mut client, &["Rub away!"], 200);
            assert!(talk.unanswered.is_none(), "{loc}: {:?}", talk.unanswered);
            assert_eq!(varbit(engine, pid, &format!("lunar_quest_symbolpres{}", i + 1)), 2, "{loc}");
            assert_eq!(quest(engine, pid), 112 + 2 * i as i32, "{loc}");
        }
        assert_eq!(quest(engine, pid), 120);

        // The captain sails the player to Lunar Isle (map square 33,60).
        let (_, x, level, z) = npc_in(engine, "lunar_pirate_captain", 34, 59);
        let (sx, sz) = beside(x, level, z);
        engine.harness_telejump(pid, sx, level, sz);
        for _ in 0..3 {
            engine.tick();
        }
        let talk = chat(engine, &mut client, bentley, &[]);
        assert!(talk.said("Here we are! Lunar Isle!"), "{:?}", talk.texts);
        let c = engine.harness_player(pid).unwrap().pathing.coord;
        assert!(c.x() / 64 == 33 && c.z() / 64 == 60, "on the isle's ship, not {},{}", c.x(), c.z());
        assert!(!rsmod::is_flagged(c.x(), c.z(), c.y(), 0x100 | 0x200000), "the arrival tile is walkable");
        assert_eq!(quest(engine, pid), 125);
        npc_in(engine, "lunar_pirate_captain", 33, 60);
    });
}


// ---- Part 3: Lunar Isle prep 1 (2013 transcript, rev 8495653) ----

/// A player with the seal, beside npc `name` on map square (`sx`,`sz`), at quest stage `stage`.
fn visit(engine: &mut Engine, who: &str, name: &str, sx: u16, sz: u16, stage: i32) -> (HarnessClient, Nid) {
    engine.harness_reset();
    let (nid, x, level, z) = npc_in(engine, name, sx, sz);
    let mut client = engine.harness_login_returning(who).expect("login");
    engine.tick();
    let (bx, bz) = beside(x, level, z);
    engine.harness_telejump(client.pid, bx, level, bz);
    set_varp(engine, client.pid, "lunar_quest", stage);
    give(engine, client.pid, 0, "lunar_seal_of_passage");
    for _ in 0..3 {
        engine.tick();
    }
    client.packets();
    (client, nid)
}

fn go_to(engine: &mut Engine, pid: Pid, x: u16, level: u8, z: u16) {
    let near = [(1i8, 0i8), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .filter(|&(dx, dz)| rsmod::can_travel(level, x, z, dx, dz, 1, 0, CollisionType::Normal))
        .map(|(dx, dz)| (x.wrapping_add_signed(dx as i16), z.wrapping_add_signed(dz as i16)))
        .find(|&(x, z)| !rsmod::is_flagged(x, z, level, 0x100 | 0x200000));
    // A furnace or an anvil may sit where nothing can step out of: the nearest free tile within three.
    let (bx, bz) = near.unwrap_or_else(|| {
        (1..=3i16)
            .flat_map(|r| (-r..=r).flat_map(move |dx| (-r..=r).map(move |dz| (dx, dz))))
            .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
            .find(|&(tx, tz)| !rsmod::is_flagged(tx, tz, level, 0x100 | 0x200000 | 0x20000))
            .unwrap_or_else(|| panic!("a free tile near {x},{z} level {level}"))
    });
    engine.harness_telejump(pid, bx, level, bz);
    for _ in 0..3 {
        engine.tick();
    }
}

fn use_on_item(engine: &mut Engine, client: &mut HarnessClient, use_slot: u16, use_name: &str, on_slot: u16, on_name: &str) {
    let (used, on) = (obj_id(engine, use_name), obj_id(engine, on_name));
    client.if_button_t(BACKPACK, use_slot, used, BACKPACK, on_slot, on);
    for _ in 0..4 {
        engine.tick();
    }
}

#[test]
fn lunar_diplomacy_meteora_and_the_oneiromancer_send_the_player_to_baba_yaga() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, meteora) = visit(engine, "lunar_e", "lunar_moonclan_monk2", 32, 60, 125);
        let pid = client.pid;
        let talk = chat(engine, &mut client, meteora, &[]);
        assert!(talk.said("Wot?"), "{:?}", talk.texts);
        assert!(talk.said("She angs out in souf east of ouw island."), "{:?}", talk.texts);
        assert_eq!(quest(engine, pid), 130, "Meteora sends the player to the Oneiromancer");

        let (onei, x, level, z) = npc_in(engine, "lunar_oneiromancer", 33, 60);
        go_to(engine, pid, x, level, z);
        let talk = chat(engine, &mut client, onei, &[]);
        assert!(talk.said("Why hello, how are you today?"), "{:?}", talk.texts);
        assert!(talk.said("Start with the potion"), "{:?}", talk.texts);
        assert_eq!(quest(engine, pid), 140, "the Oneiromancer sends the player to Baba Yaga");

        let (baba, x, level, z) = npc_in(engine, "lunar_moonclan_baba_yaga", 32, 61);
        go_to(engine, pid, x, level, z);
        let talk = chat(engine, &mut client, baba, &["The Oneiromancer told me"]);
        assert!(talk.said("Ah! A visitor from a distant land! How can I help?"), "{:?}", talk.texts);
        assert!(talk.said("You'll need 1 guam leaf, 1 Marrentil leaf"), "{:?}", talk.texts);
        assert_eq!(quest(engine, pid), 150, "Baba Yaga explains the potion");
        assert_eq!(held(engine, pid, "lunar_moonclan_liminal_vial_empty"), 1, "and gives the special vial");
    });
}

#[test]
fn lunar_diplomacy_the_sleep_potion_is_made_at_a_sink_and_the_oneiromancer_takes_it() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = visit(engine, "lunar_f", "lunar_moonclan_baba_yaga", 32, 61, 150);
        let pid = client.pid;
        give(engine, pid, 1, "lunar_moonclan_liminal_vial_empty");
        give(engine, pid, 2, "guam_leaf");
        give(engine, pid, 3, "marentill");
        give(engine, pid, 4, "suqka_tooth");
        give(engine, pid, 5, "pestle_and_mortar");
        // Fill the vial at the village sink (l32_61 (38,4)).
        let sink = engine.cache.locs.get_by_debugname("lunar_moonclan_sink").unwrap().id;
        let (x, z) = (32 * 64 + 38, 61 * 64 + 4);
        go_to(engine, pid, x, 0, z);
        client.packets();
        let vial = obj_id(engine, "lunar_moonclan_liminal_vial_empty");
        client.op_loc_t(x, z, sink, BACKPACK, 1, vial);
        for _ in 0..6 {
            engine.tick();
        }
        assert_eq!(held(engine, pid, "lunar_moonclan_liminal_vial_water"), 1, "the sink fills the vial");
        // The herbs, then the ground tooth.
        use_on_item(engine, &mut client, 2, "guam_leaf", 1, "lunar_moonclan_liminal_vial_water");
        assert_eq!(held(engine, pid, "lunar_moonclan_liminal_guam"), 1);
        use_on_item(engine, &mut client, 3, "marentill", 1, "lunar_moonclan_liminal_guam");
        assert_eq!(held(engine, pid, "lunar_moonclan_liminal_guammarr"), 1);
        use_on_item(engine, &mut client, 5, "pestle_and_mortar", 4, "suqka_tooth");
        assert_eq!(held(engine, pid, "lunar_groundtooth"), 1);
        use_on_item(engine, &mut client, 4, "lunar_groundtooth", 1, "lunar_moonclan_liminal_guammarr");
        assert_eq!(held(engine, pid, "lunar_moonclan_liminal_vial_full"), 1, "the waking sleep vial");

        // The Oneiromancer takes it.
        let (onei, ox, level, oz) = npc_in(engine, "lunar_oneiromancer", 33, 60);
        go_to(engine, pid, ox, level, oz);
        let talk = chat(engine, &mut client, onei, &[]);
        assert!(talk.said("Have you got the potion to give me?"), "{:?}", talk.texts);
        assert!(talk.said("I'll take that for safe keeping."), "{:?}", talk.texts);
        assert_eq!(held(engine, pid, "lunar_moonclan_liminal_vial_full"), 0);
        assert_eq!(quest(engine, pid), 160, "the potion is handed in");
    });
}

#[test]
fn lunar_diplomacy_the_dramen_staff_is_enchanted_at_the_four_altars_and_handed_in() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        // (loc, x, z): air l44_75 (27,33), fire l40_75 (24,37), water l54_75 (27,35), earth l41_75 (33,40).
        let altars = [
            ("air_altar", 44 * 64 + 27, 75 * 64 + 33),
            ("altar_2482", 40 * 64 + 24, 75 * 64 + 37),
            ("water_altar", 54 * 64 + 27, 75 * 64 + 35),
            ("earth_altar", 41 * 64 + 33, 75 * 64 + 40),
        ];
        // Before the potion is handed in, the altars do nothing to the staff.
        let (mut client, onei) = visit(engine, "lunar_g", "lunar_oneiromancer", 33, 60, 150);
        let pid = client.pid;
        give(engine, pid, 1, "dramen_staff");
        let staff = obj_id(engine, "dramen_staff");
        let (loc, x, z) = altars[0];
        let id = engine.cache.locs.get_by_debugname(loc).unwrap().id;
        go_to(engine, pid, x, 0, z);
        client.packets();
        client.op_loc_t(x, z, id, BACKPACK, 1, staff);
        for _ in 0..6 {
            engine.tick();
        }
        assert_eq!(held(engine, pid, "dramen_staff"), 1, "no enchanting before the potion is in");

        // After it: all four altars, in any order, make the Lunar staff.
        set_varp(engine, pid, "lunar_quest", 160);
        for (i, (loc, x, z)) in altars.into_iter().enumerate() {
            let id = engine.cache.locs.get_by_debugname(loc).unwrap().id;
            go_to(engine, pid, x, 0, z);
            client.packets();
            client.op_loc_t(x, z, id, BACKPACK, 1, staff);
            for _ in 0..6 {
                engine.tick();
            }
            let done = i == 3;
            assert_eq!(held(engine, pid, "dramen_staff"), (!done) as u32, "{loc}");
            assert_eq!(held(engine, pid, "lunar_moonclan_liminal_staff"), done as u32, "{loc}");
        }

        // The Oneiromancer takes the staff.
        let (_, ox, level, oz) = npc_in(engine, "lunar_oneiromancer", 33, 60);
        go_to(engine, pid, ox, level, oz);
        let talk = chat(engine, &mut client, onei, &["The helm."]);
        assert!(talk.said("Managed to get the Dramen staff enchanted?"), "{:?}", talk.texts);
        assert!(talk.said("There are 8 parts to this."), "{:?}", talk.texts);
        assert_eq!(held(engine, pid, "lunar_moonclan_liminal_staff"), 0);
        assert_eq!(quest(engine, pid), 170, "the staff is handed in");
    });
}

#[test]
fn lunar_diplomacy_meteora_trades_the_lunar_amulet_for_her_tiara() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, meteora) = visit(engine, "lunar_h", "lunar_moonclan_monk2", 32, 60, 170);
        let pid = client.pid;
        let talk = chat(engine, &mut client, meteora, &[]);
        assert!(talk.said("is a replacmant for me lucky tiara, yeah?"), "{:?}", talk.texts);
        assert_eq!(varbit(engine, pid, "lunar_monk_amulet_intro"), 1);
        assert_eq!(held(engine, pid, "lunar_amulet"), 0);
        give(engine, pid, 1, "lunar_tiara");
        let talk = chat(engine, &mut client, meteora, &[]);
        assert!(talk.said("Sure, yeah, gimmie it yo."), "{:?}", talk.texts);
        assert_eq!(held(engine, pid, "lunar_tiara"), 0);
        assert_eq!(held(engine, pid, "lunar_amulet"), 1);
    });
}

#[test]
fn lunar_diplomacy_pauline_gives_the_lunar_cape_to_a_player_who_knows_her_name() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, pauline) = visit(engine, "lunar_i", "lunar_moonclan_monk1", 32, 61, 170);
        let pid = client.pid;
        set_varbit(engine, pid, "lunarfm_pauline_state", 2);
        let talk = chat(engine, &mut client, pauline, &["Pauline?", "Dave Floob-Raid-Traid"]);
        assert!(talk.said("That is my alias."), "{:?}", talk.texts);
        assert!(talk.said("Change a letter from the word Dane"), "{:?}", talk.texts);
        assert_eq!(varbit(engine, pid, "lunar_monk_cape_intro"), 1);
        assert_eq!(held(engine, pid, "lunar_cape"), 0);
        let talk = chat(engine, &mut client, pauline, &["Pauline?", "Jane Blud-Hagic-Maid"]);
        assert!(talk.said("That's it! Well done."), "{:?}", talk.texts);
        assert_eq!(held(engine, pid, "lunar_cape"), 1);
    });
}

fn slot_of(engine: &Engine, pid: Pid, name: &str) -> u16 {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let obj = obj_id(engine, name);
    let backpack = engine.harness_player(pid).unwrap().invs.get(&inv).unwrap();
    (0..28).find(|&slot| backpack.get(slot).is_some_and(|item| item.obj == obj)).unwrap_or_else(|| panic!("{name} is in the backpack"))
}

fn free_slot(engine: &Engine, pid: Pid) -> u16 {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let backpack = engine.harness_player(pid).unwrap().invs.get(&inv).unwrap();
    (0..28).find(|&slot| backpack.get(slot).is_none()).expect("a free slot")
}

fn give_n(engine: &mut Engine, pid: Pid, slot: u16, name: &str, count: u32) {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let obj = obj_id(engine, name);
    engine
        .harness_player_mut(pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot, obj, count);
}

fn said(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) -> Vec<String> {
    let mut said = Vec::new();
    for _ in 0..ticks {
        engine.tick();
        said.extend(HarnessClient::game_messages(&client.packets()).into_iter().map(|(_, t)| t));
    }
    said
}

/// Uses the needle on a hide and picks the `item`th product (skillmulti2010 a to d), one of it.
fn craft_cloth(engine: &mut Engine, client: &mut HarnessClient, item: &str) -> Vec<String> {
    let (needle, hide) = (obj_id(engine, "needle"), obj_id(engine, "suqka_hide"));
    let (needle_slot, hide_slot) = (slot_of(engine, client.pid, "needle"), slot_of(engine, client.pid, "suqka_hide"));
    engine.harness_close_modal(client.pid);
    engine.tick();
    client.packets();
    client.if_button_t(BACKPACK, needle_slot, needle, BACKPACK, hide_slot, hide);
    let mut said = self::said(engine, client, 4);
    said.push(format!(
        "905 open: {}, crafting {}, thread {}, hides {}",
        engine.harness_player(client.pid).unwrap().is_interface_open(905),
        engine.harness_player(client.pid).unwrap().stats.levels[CRAFTING],
        held(engine, client.pid, "thread"),
        held(engine, client.pid, "suqka_hide")
    ));
    client.resume_pausebutton(com(&format!("skillmulti2010:{item}")), 0xFFFF);
    said.extend(self::said(engine, client, 8));
    said.push(format!("after: 905 open {}", engine.harness_player(client.pid).unwrap().is_interface_open(905)));
    said
}

#[test]
fn lunar_diplomacy_the_clothes_ring_and_hand_in_finish_the_prep() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        // Selene (map square 32,61) gives the clue to the ring.
        let (mut client, selene) = visit(engine, "lunar_j", "lunar_moonclan_monk4", 32, 61, 170);
        let pid = client.pid;
        let talk = chat(engine, &mut client, selene, &["I'm looking for a ring."]);
        assert!(talk.said("a bloom of blue"), "{:?}", talk.texts);

        // The ring is dug up on the blue flowers by the starfish (l32_60 (30,20)); nowhere else.
        give(engine, pid, 1, "spade");
        let spade = obj_id(engine, "spade");
        engine.harness_telejump(pid, 32 * 64 + 37, 0, 61 * 64 + 12);
        engine.tick();
        client.if_button(1, BACKPACK, 1, spade);
        let _ = said(engine, &mut client, 6);
        assert_eq!(held(engine, pid, "lunar_ring"), 0, "no ring away from the flowers");
        engine.harness_telejump(pid, 32 * 64 + 30, 0, 60 * 64 + 22);
        engine.tick();
        client.if_button(1, BACKPACK, 1, spade);
        let _ = said(engine, &mut client, 8);
        assert_eq!(held(engine, pid, "lunar_ring"), 1, "the ring is dug up");

        // Rimae Sirsalis tans suqah hides at 100 gp each.
        let (_, rx, level, rz) = npc_in(engine, "lunar_moonclan_monk5", 32, 61);
        go_to(engine, pid, rx, level, rz);
        let rimae = npc(engine, "lunar_moonclan_monk5").0;
        let talk = chat(engine, &mut client, rimae, &["You know the ceremonial clothes?"]);
        assert!(talk.said("I will tan them for you"), "{:?}", talk.texts);
        for _ in 0..4 {
            let slot = free_slot(engine, pid);
            give(engine, pid, slot, "suqka_hide_untanned");
        }
        let slot = free_slot(engine, pid);
        give_n(engine, pid, slot, "coins", 400);
        let talk = chat(
            engine,
            &mut client,
            rimae,
            &["You know the ceremonial clothes?", "Yes please!", "That seems like a fair deal."],
        );
        assert!(talk.said("Got any suqah hides you want me to tan?"), "{:?}", talk.texts);
        assert!(talk.said("100 gold pieces per hide"), "{:?}", talk.texts);
        assert!(talk.said("A pleasure doing business with you!"), "{:?}", talk.texts);
        assert_eq!(held(engine, pid, "suqka_hide"), 4);
        assert_eq!(held(engine, pid, "suqka_hide_untanned"), 0);
        assert_eq!(held(engine, pid, "coins"), 0);

        // Crafting: Crafting 61, thread, one of each of the four; none twice.
        harness_stat(engine, pid, CRAFTING, 61);
        let slot = free_slot(engine, pid);
        give(engine, pid, slot, "needle");
        let slot = free_slot(engine, pid);
        give(engine, pid, slot, "thread");
        let mut all = Vec::new();
        for item in ["a", "b", "c", "d"] {
            all.extend(craft_cloth(engine, &mut client, item));
        }
        for piece in ["lunar_torso", "lunar_legs", "lunar_gloves", "lunar_boots"] {
            assert_eq!(held(engine, pid, piece), 1, "{piece}; said {all:?}");
        }
        assert_eq!(held(engine, pid, "suqka_hide"), 0);
        let slot = free_slot(engine, pid);
        give(engine, pid, slot, "suqka_hide");
        let again = craft_cloth(engine, &mut client, "a");
        assert!(again.iter().any(|m| m.contains("You already have the")), "{again:?}");
        assert_eq!(held(engine, pid, "lunar_torso"), 1);
        assert_eq!(held(engine, pid, "suqka_hide"), 1, "the hide is kept");

        // The ore comes from the Lunar mine's stalagmites (no spawn in the maps, so it is granted),
        // is smelted at Rellekka's furnace and hammered into the helm on its anvil.
        set_varp(engine, pid, "viking", 10);
        let slot = free_slot(engine, pid);
        give(engine, pid, slot, "quest_lunar_magic_ore");
        let slot = free_slot(engine, pid);
        give(engine, pid, slot, "hammer");
        let furnace = engine.cache.locs.get_by_debugname("viking_furnace").unwrap().id;
        let (fx, fz) = (40 * 64 + 56, 57 * 64 + 18);
        go_to(engine, pid, fx, 0, fz);
        client.packets();
        client.op_loc_t(fx, fz, furnace, BACKPACK, slot_of(engine, pid, "quest_lunar_magic_ore"), obj_id(engine, "quest_lunar_magic_ore"));
        let _ = said(engine, &mut client, 8);
        assert_eq!(held(engine, pid, "quest_lunar_magic_bar"), 1);
        assert_eq!(held(engine, pid, "quest_lunar_magic_ore"), 0);
        let anvil = engine.cache.locs.get_by_debugname("viking_anvil").unwrap().id;
        let (ax, az) = (40 * 64 + 60, 57 * 64 + 13);
        go_to(engine, pid, ax, 0, az);
        client.packets();
        client.op_loc_t(ax, az, anvil, BACKPACK, slot_of(engine, pid, "quest_lunar_magic_bar"), obj_id(engine, "quest_lunar_magic_bar"));
        let _ = said(engine, &mut client, 8);
        assert_eq!(held(engine, pid, "lunar_helmet"), 1);
        assert_eq!(held(engine, pid, "quest_lunar_magic_bar"), 0);

        // The cape and amulet come from Pauline and Meteora (covered above): granted here.
        let slot = free_slot(engine, pid);
        give(engine, pid, slot, "lunar_cape");
        let slot = free_slot(engine, pid);
        give(engine, pid, slot, "lunar_amulet");

        // Handing it all in.
        let (onei, ox, level, oz) = npc_in(engine, "lunar_oneiromancer", 33, 60);
        go_to(engine, pid, ox, level, oz);
        assert_eq!(held(engine, pid, "lunar_ring"), 1, "the ring is still held; quest5 {}", engine.harness_player(pid).unwrap().vars.get(engine.cache.varps.get_by_debugname("lunar_quest5").unwrap().id.g2()).as_int());
        let talk = chat(engine, &mut client, onei, &[]);
        assert!(talk.said("Well you need to be making your Lunar clothes."), "{:?}", talk.texts);
        assert!(talk.said("Ah you have everything!"), "{:?}", talk.texts);
        assert_eq!(quest(engine, pid), 180, "the prep is done");
        for piece in [
            "lunar_helmet",
            "lunar_torso",
            "lunar_legs",
            "lunar_gloves",
            "lunar_boots",
            "lunar_cape",
            "lunar_amulet",
            "lunar_ring",
            "lunar_moonclan_liminal_staff",
            "lunar_moonclan_liminal_vial_full",
            "lunar_moonclan_kindling",
        ] {
            assert_eq!(held(engine, pid, piece), 1, "{piece} is given back");
        }
    });
}

fn harness_stat(engine: &mut Engine, pid: Pid, stat: usize, level: i32) {
    // The xp for `level` (the standard table): sum of floor(l + 300 * 2^(l / 7)) / 4.
    let mut points = 0.0f64;
    for l in 1..level {
        points += (l as f64 + 300.0 * 2f64.powf(l as f64 / 7.0)).floor();
    }
    engine.harness_add_xp(pid, stat, (points / 4.0).floor() as i32 * 10 + 1);
    engine.tick();
    let player = engine.harness_player_mut(pid).unwrap();
    player.stats.levels[stat] = level as _;
    player.stats.base_levels[stat] = level as _;
}

// ---- Part 4: the brazier, the dream, the dice and numerator games, the My Life book ----

const DREAM_X: u16 = 27 * 64;
const DREAM_Z: u16 = 79 * 64;

fn wear(engine: &mut Engine, pid: Pid, slot: u16, name: &str) {
    let worn = engine.cache.invs.get_by_debugname("worn").unwrap().id;
    let obj = obj_id(engine, name);
    engine.harness_player_mut(pid).unwrap().invs.get_mut(&worn).unwrap().set(slot, obj, 1);
}

fn loc_named(engine: &Engine, name: &str) -> rs_ver::TypeId {
    engine.cache.locs.get_by_debugname(name).unwrap().id
}

#[track_caller]
fn square(engine: &Engine, pid: Pid) -> (u16, u16, u8) {
    let c = engine.harness_player(pid).unwrap().pathing.coord;
    (c.x() / 64, c.z() / 64, c.y())
}

/// A player at the end of the prep (stage 180) beside the giant brazier, holding the potion, kindling and a
/// tinderbox; `dressed` puts the eight Lunar parts on and the staff in hand.
fn at_brazier(engine: &mut Engine, who: &str, dressed: bool) -> (HarnessClient, Pid) {
    engine.harness_reset();
    let client = engine.harness_login_returning(who).expect("login");
    engine.tick();
    let pid = client.pid;
    set_varp(engine, pid, "lunar_quest", 180);
    if dressed {
        for (slot, piece) in [
            "lunar_helmet",
            "lunar_cape",
            "lunar_amulet",
            "lunar_moonclan_liminal_staff",
            "lunar_torso",
            "lunar_legs",
            "lunar_gloves",
            "lunar_boots",
            "lunar_ring",
        ]
        .into_iter()
        .enumerate()
        {
            wear(engine, pid, slot as u16, piece);
        }
    }
    give(engine, pid, 0, "lunar_moonclan_liminal_vial_full");
    give(engine, pid, 1, "lunar_moonclan_kindling");
    give(engine, pid, 2, "tinderbox");
    go_to(engine, pid, 32 * 64 + 24, 0, 61 * 64 + 7);
    let mut client = client;
    client.packets();
    (client, pid)
}

fn light_and_burn(engine: &mut Engine, client: &mut HarnessClient, pid: Pid) {
    let brazier = loc_named(engine, "lunar_moonclan_brazier_multi");
    let (bx, bz) = (32 * 64 + 24, 61 * 64 + 7);
    let (tinder, soaked) = (obj_id(engine, "tinderbox"), obj_id(engine, "lunar_moonclan_kindling_soaked"));
    client.op_loc_t(bx, bz, brazier, BACKPACK, 2, tinder);
    for _ in 0..4 {
        engine.tick();
    }
    let slot = slot_of(engine, pid, "lunar_moonclan_kindling_soaked");
    client.op_loc_t(bx, bz, brazier, BACKPACK, slot, soaked);
    for _ in 0..6 {
        engine.tick();
    }
}

fn roll(engine: &mut Engine, client: &mut HarnessClient, die: u16, x: u16, z: u16) {
    let loc = loc_named(engine, &format!("quest_lunar_dice_{die}up_multi"));
    go_to(engine, client.pid, DREAM_X + x, 2, DREAM_Z + z);
    client.op_loc(1, DREAM_X + x, DREAM_Z + z, loc);
    for _ in 0..3 {
        engine.tick();
    }
}

/// Where die `die`'s loc stands, from the dream's corner.
fn die_tile(engine: &Engine, die: u16) -> (u16, u16) {
    let loc = loc_named(engine, &format!("quest_lunar_dice_{die}up_multi"));
    (0..64u16)
        .flat_map(|x| (0..64u16).map(move |z| (x, z)))
        .find(|&(x, z)| {
            let (x, z) = (DREAM_X + x, DREAM_Z + z);
            engine.zones.zone(x, 2, z).is_some_and(|zone| zone.get_loc(x, z, loc).is_some())
        })
        .unwrap_or_else(|| panic!("die {die} stands in the dream"))
}

#[test]
fn lunar_diplomacy_the_brazier_needs_the_worn_clothes_and_the_soaked_kindling() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, pid) = at_brazier(engine, "lunar_d1", false);
        use_on_item(engine, &mut client, 0, "lunar_moonclan_liminal_vial_full", 1, "lunar_moonclan_kindling");
        assert_eq!(held(engine, pid, "lunar_moonclan_kindling_soaked"), 1, "the potion soaks the kindling");
        assert_eq!(held(engine, pid, "lunar_moonclan_liminal_vial_empty"), 1, "the vial is emptied");
        light_and_burn(engine, &mut client, pid);
        assert_eq!(square(engine, pid).0, 32, "the clothes are not on: no dream");
        assert_eq!(held(engine, pid, "lunar_moonclan_kindling_soaked"), 1, "the kindling is kept");
    });
}

#[test]
fn lunar_diplomacy_the_dream_the_dice_the_numerator_and_the_book() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, pid) = at_brazier(engine, "lunar_d2", true);
        use_on_item(engine, &mut client, 0, "lunar_moonclan_liminal_vial_full", 1, "lunar_moonclan_kindling");
        light_and_burn(engine, &mut client, pid);
        assert_eq!(varbit(engine, pid, "lunar_brazier_lit"), 1, "the tinderbox lights the brazier");
        assert_eq!(square(engine, pid), (27, 79, 2), "the burning kindling carries the player to the dream");
        assert_eq!(varbit(engine, pid, "lunar_pt3_indream"), 1);
        assert_eq!(held(engine, pid, "lunar_moonclan_kindling_soaked"), 0, "the kindling is burnt");

        // The Ethereal Man: first meeting, then (nothing learnt yet) the question.
        let (man, mx, mlevel, mz) = npc_in(engine, "lunar_moon_dream_man", 27, 79);
        assert_eq!(mlevel, 2);
        go_to(engine, pid, mx, mlevel, mz);
        let talk = chat(engine, &mut client, man, &[]);
        assert!(talk.said("Don't you know, you're in the land of your own dreams!"), "{:?}", talk.texts);
        assert_eq!(varbit(engine, pid, "lunar_spoken_centre"), 1);

        // The dice platform carries the player across.
        go_to(engine, pid, DREAM_X + 23, 2, DREAM_Z + 24);
        client.op_loc(1, DREAM_X + 23, DREAM_Z + 24, loc_named(engine, "quest_lunar_spring_dice_multi"));
        for _ in 0..4 {
            engine.tick();
        }
        let c = engine.harness_player(pid).unwrap().pathing.coord;
        assert!((c.x() as i32 - (DREAM_X as i32 + 7)).abs() <= 2 && (c.z() as i32 - (DREAM_Z as i32 + 13)).abs() <= 2, "at the dice platform, not {},{}", c.x(), c.z());

        // Ethereal Fluke: the first talk names a number and sets the dice out 1 to 6 (2011 quest
        // page, rev 4305807).
        let (fluke, fx, flevel, fz) = npc_in(engine, "lunar_moon_dream_dice_game_man", 27, 79);
        go_to(engine, pid, fx, flevel, fz);
        let talk = chat(engine, &mut client, fluke, &[]);
        assert!(talk.said("The number you want is:"), "{:?}", talk.texts);
        let target = varbit(engine, pid, "lunar_dice_curnum");
        assert!((20..=30).contains(&target), "the number is between 20 and 30, not {target}");
        for die in 1..=6 {
            // The varbit counts turns from the die's own start face, so 0 is the faces 1 to 6.
            assert_eq!(varbit(engine, pid, &format!("lunar_quest_dicepos{die}")), 0, "die {die} starts at {die}");
        }
        // Four rounds won; the last number is 22.
        set_varbit(engine, pid, "lunar_dice_prog", 4);
        set_varbit(engine, pid, "lunar_dice_curnum", 22);
        let (x3, z3) = die_tile(engine, 3);
        roll(engine, &mut client, 1, 7, 8); // 6 2 3 4 5 6 = 26: not yet
        assert_eq!(varbit(engine, pid, "lunar_quest_dicepos1"), 5, "the first die turned to the six");
        assert_eq!(varbit(engine, pid, "lunar_dice_prog"), 4, "a wrong total wins nothing");
        roll(engine, &mut client, 1, 7, 8); // 1 2 3 4 5 6 = 21
        roll(engine, &mut client, 3, x3, z3); // 1 2 4 4 5 6 = 22
        assert_eq!(varbit(engine, pid, "lunar_dice_prog"), 5, "the right total wins the round, and the game");
        let talk = chat(engine, &mut client, fluke, &[]);
        assert!(talk.said("You've done it! Good work."), "{:?}", talk.texts);
        assert_eq!(square(engine, pid), (27, 79, 2));
        let c = engine.harness_player(pid).unwrap().pathing.coord;
        assert!((c.x() as i32 - (DREAM_X as i32 + 33)).abs() <= 6, "sent back to the middle, not {},{}", c.x(), c.z());

        // The numerator: a wrong answer gives another sequence; the right two win.
        go_to(engine, pid, DREAM_X + 59, 2, DREAM_Z + 11);
        let (numer, nx, nlevel, nz) = npc_in(engine, "lunar_moon_dream_numbers_game_man", 27, 79);
        go_to(engine, pid, nx, nlevel, nz);
        let talk = chat(engine, &mut client, numer, &[]);
        assert!(talk.said("127369186!"), "{:?}", talk.texts);
        assert_eq!(varbit(engine, pid, "lunar_num_intro"), 1);
        let press = |engine: &mut Engine, client: &mut HarnessClient, digit: u16, x: u16, z: u16| {
            let loc = loc_named(engine, &format!("lunar_dream_number_{digit}"));
            go_to(engine, client.pid, DREAM_X + x, 2, DREAM_Z + z);
            client.op_loc(1, DREAM_X + x, DREAM_Z + z, loc);
            for _ in 0..3 {
                engine.tick();
            }
        };
        // Sequence 0 1 3 4 -> 6 7 (the first of the sixteen, index 1 in the varbit).
        set_varbit(engine, pid, "lunar_num_curseq", 1);
        set_varbit(engine, pid, "lunar_pt3_num_seq_n", 0);
        set_varbit(engine, pid, "lunar_num_prog", 4);
        press(engine, &mut client, 5, 53, 5);
        assert_ne!(varbit(engine, pid, "lunar_num_curseq"), 1, "a wrong answer brings another sequence");
        assert_ne!(varbit(engine, pid, "lunar_num_curseq"), 0);
        assert_eq!(varbit(engine, pid, "lunar_num_prog"), 4);
        set_varbit(engine, pid, "lunar_num_curseq", 1);
        set_varbit(engine, pid, "lunar_pt3_num_seq_n", 0);
        press(engine, &mut client, 6, 52, 7);
        press(engine, &mut client, 7, 53, 9);
        assert_eq!(varbit(engine, pid, "lunar_num_prog"), 5, "the right two numbers win");
        let talk = chat(engine, &mut client, numer, &[]);
        assert!(talk.said("That's it!"), "{:?}", talk.texts);

        // Back with the Man: both lessons are debriefed.
        go_to(engine, pid, mx, mlevel, mz);
        let talk = chat(engine, &mut client, man, &[]);
        assert!(talk.said("Have you learnt anything?"), "{:?}", talk.texts);
        assert!(talk.said("Spot on."), "{:?}", talk.texts);
        assert!(talk.said("Exactly."), "{:?}", talk.texts);
        assert_eq!(varbit(engine, pid, "lunar_dice_prog"), 6, "the dice lesson is told");
        assert_eq!(varbit(engine, pid, "lunar_num_prog"), 6, "the numbers lesson is told");

        // The My Life book wakes the player at the brazier.
        go_to(engine, pid, DREAM_X + 31, 2, DREAM_Z + 31);
        client.op_loc(1, DREAM_X + 31, DREAM_Z + 31, loc_named(engine, "lunar_dream_dream_plinth"));
        for _ in 0..6 {
            engine.tick();
        }
        assert_eq!(square(engine, pid), (32, 61, 0), "the book returns the player to the brazier");
        assert_eq!(varbit(engine, pid, "lunar_pt3_indream"), 0);
        assert_eq!(varbit(engine, pid, "lunar_brazier_lit"), 0);
    });
}

// ---- Part 3: the log race, the puff grid, the hurdles and the emote mimic ----

const AGILITY: usize = 16;

/// A player at stage 180 asleep in the dream, beside the Ethereal Man.
fn in_dream(engine: &mut Engine, who: &str) -> (HarnessClient, Pid) {
    engine.harness_reset();
    let client = engine.harness_login_returning(who).expect("login");
    engine.tick();
    let pid = client.pid;
    set_varp(engine, pid, "lunar_quest", 180);
    set_varbit(engine, pid, "lunar_pt3_indream", 1);
    set_varbit(engine, pid, "lunar_spoken_centre", 1);
    engine.harness_telejump(pid, DREAM_X + 34, 2, DREAM_Z + 30);
    for _ in 0..3 {
        engine.tick();
    }
    let mut client = client;
    client.packets();
    (client, pid)
}

fn click_loc(engine: &mut Engine, client: &mut HarnessClient, name: &str, x: u16, z: u16, ticks: usize) {
    let loc = loc_named(engine, name);
    client.op_loc(1, DREAM_X + x, DREAM_Z + z, loc);
    for _ in 0..ticks {
        engine.tick();
    }
}

fn at(engine: &Engine, pid: Pid) -> (i32, i32) {
    let c = engine.harness_player(pid).unwrap().pathing.coord;
    (c.x() as i32 - DREAM_X as i32, c.z() as i32 - DREAM_Z as i32)
}

/// Talks to the dream npc `name` on the spot it stands, returning the conversation.
fn dream_talk(engine: &mut Engine, client: &mut HarnessClient, name: &str, choices: &[&str]) -> rs_test::talk::Conversation {
    let (nid, x, level, z) = npc_in(engine, name, 27, 79);
    go_to(engine, client.pid, x, level, z);
    chat(engine, client, nid, choices)
}

fn debrief(engine: &mut Engine, client: &mut HarnessClient, lesson: &str) {
    let pid = client.pid;
    let (man, mx, mlevel, mz) = npc_in(engine, "lunar_moon_dream_man", 27, 79);
    go_to(engine, pid, mx, mlevel, mz);
    let talk = chat(engine, client, man, &[]);
    assert!(talk.said("Have you learnt anything?"), "{:?}", talk.texts);
    assert_eq!(varbit(engine, pid, lesson), 6, "{lesson} is told to the Man");
}

#[test]
fn lunar_diplomacy_the_log_race_is_won_by_chopping_and_piling_twenty_logs() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, pid) = in_dream(engine, "lunar_t1");
        set_varbit(engine, pid, "lunar_tree_intro", 0);
        // The platform carries the player over to the race.
        go_to(engine, pid, DREAM_X + 36, 2, DREAM_Z + 42);
        click_loc(engine, &mut client, "quest_lunar_spring_tree_multi", 36, 42, 4);
        let (x, z) = at(engine, pid);
        assert!((x - 40).abs() <= 3 && (z - 56).abs() <= 3, "at the tree platform, not {x},{z}");

        let talk = dream_talk(engine, &mut client, "lunar_moon_dream_trees_game_man", &["Ok, let's go!"]);
        assert!(!talk.texts.is_empty());
        assert_eq!(varbit(engine, pid, "lunar_tree_playing"), 1, "the race has begun");
        assert_eq!(held(engine, pid, "bronze_axe"), 1, "the Perceptive lends a hatchet");

        // Chop a dream tree: one log.
        go_to(engine, pid, DREAM_X + 39, 2, DREAM_Z + 52);
        click_loc(engine, &mut client, "lunar_dream_dream_tree", 39, 52, 10);
        assert_eq!(held(engine, pid, "lunar_dream_logs"), 1, "a swing of the hatchet gives a log");

        // The Perceptive piles two logs every twenty ticks.
        for _ in 0..25 {
            engine.tick();
        }
        let theirs = varbit(engine, pid, "lunar_pt3_tree_npc_col");
        assert!((2..=6).contains(&theirs), "the Perceptive has piled some logs, not {theirs}");

        // Pile what is held, then enough for twenty.
        go_to(engine, pid, DREAM_X + 31, 2, DREAM_Z + 54);
        let n = held(engine, pid, "lunar_dream_logs") as i32;
        click_loc(engine, &mut client, "lunar_dream_logplay_multi", 31, 54, 3);
        assert_eq!(varbit(engine, pid, "lunar_logcol"), n, "the held logs are piled");
        assert_eq!(held(engine, pid, "lunar_dream_logs"), 0);
        for slot in 2..22 {
            give(engine, pid, slot, "lunar_dream_logs");
        }
        click_loc(engine, &mut client, "lunar_dream_logplay_multi", 31, 54, 3);
        assert_eq!(varbit(engine, pid, "lunar_tree_prog"), 5, "twenty logs win the race");
        assert_eq!(varbit(engine, pid, "lunar_tree_playing"), 0);

        let talk = dream_talk(engine, &mut client, "lunar_moon_dream_trees_game_man", &[]);
        assert!(!talk.texts.is_empty());
        assert_eq!(square(engine, pid), (27, 79, 2));
        debrief(engine, &mut client, "lunar_tree_prog");
    });
}

fn safe_path(masks: [i32; 4]) -> Vec<(i32, i32)> {
    // Row r is z = 50 - 3r; column c is x = 3 + 3c; bit r of masks[c] marks the safe cell.
    let safe = |r: i32, c: i32| (0..8).contains(&r) && (0..4).contains(&c) && masks[c as usize] >> r & 1 == 1;
    fn walk(r: i32, c: i32, seen: &mut Vec<(i32, i32)>, safe: &dyn Fn(i32, i32) -> bool) -> bool {
        if !safe(r, c) || seen.contains(&(r, c)) {
            return false;
        }
        seen.push((r, c));
        if r == 7 {
            return true;
        }
        for (dr, dc) in [(1, 0), (0, 1), (0, -1)] {
            if walk(r + dr, c + dc, seen, safe) {
                return true;
            }
        }
        seen.pop();
        false
    }
    for c in 0..4 {
        let mut seen = Vec::new();
        if walk(0, c, &mut seen, &safe) {
            return seen.into_iter().map(|(r, c)| (3 + 3 * c, 50 - 3 * r)).collect();
        }
    }
    panic!("the grid has a safe path from row 0 to row 7");
}

#[test]
fn lunar_diplomacy_the_puff_grid_is_crossed_by_remembering_the_safe_path() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, pid) = in_dream(engine, "lunar_t2");
        go_to(engine, pid, DREAM_X + 23, 2, DREAM_Z + 39);
        click_loc(engine, &mut client, "quest_lunar_spring_jump_multi", 23, 39, 4);
        let (x, z) = at(engine, pid);
        assert!((x - 8).abs() <= 3 && (z - 56).abs() <= 3, "at the jump platform, not {x},{z}");

        let talk = dream_talk(engine, &mut client, "lunar_moon_dream_jumping_game_man", &[]);
        assert!(!talk.texts.is_empty());
        let masks = ["lunar_floor_col_a", "lunar_floor_col_b", "lunar_floor_col_c", "lunar_floor_col_d"].map(|n| varbit(engine, pid, n));
        // The path may miss a column, never a row; `safe_path` checks it can be walked.
        assert_eq!(masks.iter().fold(0, |rows, m| rows | m), 0xFF, "a safe path is laid down: {masks:?}");
        let path = safe_path(masks);

        // Onto the start edge, then an unsafe first puff drops the player back to the start.
        click_loc(engine, &mut client, "quest_lunar_jumpgame_edge_dummy", 8, 52, 4);
        assert_eq!(at(engine, pid), (8, 52), "the edge is the start of the grid");
        let first = path[0];
        let wrong = (0..4).map(|c| 3 + 3 * c).find(|&x| x != first.0 && masks[((x - 3) / 3) as usize] & 1 == 0);
        let wx = wrong.unwrap_or_else(|| panic!("the first row has an unreal puff: {masks:?}"));
        click_loc(engine, &mut client, "quest_lunar_dream_puff_platform_multi", wx as u16, 50, 5);
        let (fx, fz) = at(engine, pid);
        assert!((fx - 8).abs() <= 2 && (fz - 56).abs() <= 2, "an unreal puff drops the player back, not {fx},{fz}");
        click_loc(engine, &mut client, "quest_lunar_jumpgame_edge_dummy", 8, 52, 4);

        for &(x, z) in &path {
            click_loc(engine, &mut client, "quest_lunar_dream_puff_platform_multi", x as u16, z as u16, 5);
            assert_eq!(at(engine, pid), (x, z), "a safe puff holds the player");
        }
        click_loc(engine, &mut client, "quest_lunar_jumpgame_edge_dummy", path.last().unwrap().0 as u16, 27, 5);
        assert_eq!(varbit(engine, pid, "lunar_floor_prog"), 5, "the far edge wins the grid");

        let talk = dream_talk(engine, &mut client, "lunar_moon_dream_jumping_game_man", &[]);
        assert!(!talk.texts.is_empty());
        assert_eq!(square(engine, pid), (27, 79, 2));
        debrief(engine, &mut client, "lunar_floor_prog");
    });
}

#[test]
fn lunar_diplomacy_the_hurdle_race_is_won_by_clearing_four_hurdles_before_the_expert() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, pid) = in_dream(engine, "lunar_t3");
        harness_stat(engine, pid, AGILITY, 99);
        go_to(engine, pid, DREAM_X + 42, 2, DREAM_Z + 32);
        click_loc(engine, &mut client, "quest_lunar_spring_power_multi", 42, 32, 4);
        let (x, z) = at(engine, pid);
        assert!((x - 57).abs() <= 3 && (z - 22).abs() <= 3, "at the power platform, not {x},{z}");

        let (expert, ex, elevel, ez) = npc_in(engine, "lunar_moon_dream_power_game_man", 27, 79);
        go_to(engine, pid, ex, elevel, ez);
        let talk = chat(engine, &mut client, expert, &["Ok."]);
        assert!(!talk.texts.is_empty());
        assert_eq!(varbit(engine, pid, "lunar_skill_intro"), 1, "the race is on");
        for _ in 0..12 {
            engine.tick();
        }
        let (_, _, _, now) = npc_in(engine, "lunar_moon_dream_power_game_man", 27, 79);
        assert!(now as i32 > DREAM_Z as i32 + 23, "the Expert runs north, not {now}");

        for &(hx, hz) in &[(58u16, 29u16), (56, 35), (58, 40), (56, 45)] {
            let mut over = false;
            for _ in 0..30 {
                rs_test::life::set(engine.harness_player_mut(pid).unwrap(), 99 * rs_test::life::SCALE);
                engine.harness_telejump(pid, DREAM_X + hx, 2, DREAM_Z + hz - 1);
                for _ in 0..2 {
                    engine.tick();
                }
                click_loc(engine, &mut client, "lunar_dream_hurdles", hx, hz, 4);
                if at(engine, pid).1 > hz as i32 {
                    over = true;
                    break;
                }
            }
            assert!(over, "the hurdle at {hx},{hz} is cleared at 99 Agility");
        }
        assert_eq!(varbit(engine, pid, "lunar_skill_prog"), 5, "past the last hurdle before the Expert wins");

        let talk = dream_talk(engine, &mut client, "lunar_moon_dream_power_game_man", &[]);
        assert!(!talk.texts.is_empty());
        assert_eq!(square(engine, pid), (27, 79, 2));
        debrief(engine, &mut client, "lunar_skill_prog");
    });
}

#[test]
fn lunar_diplomacy_the_mimic_is_copied_five_times() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, pid) = in_dream(engine, "lunar_t4");
        go_to(engine, pid, DREAM_X + 37, 2, DREAM_Z + 23);
        click_loc(engine, &mut client, "quest_lunar_spring_music_multi", 37, 23, 4);
        let (x, z) = at(engine, pid);
        assert!((x - 45).abs() <= 3 && (z - 14).abs() <= 3, "at the music platform, not {x},{z}");

        let comps: Vec<i32> = ["yes", "no", "angry", "think", "wave", "cheer", "cry", "clap"]
            .iter()
            .map(|n| rs_test::names::com(&format!("emotes:emote_{n}")))
            .collect();
        let mimic = "lunar_moon_dream_music_game_man";
        let talk = dream_talk(engine, &mut client, mimic, &["Suppose I may as well have a go."]);
        assert!(!talk.texts.is_empty());
        for round in 0..5 {
            assert!(engine.harness_player(pid).is_some(), "the player is gone at the start of round {round}");
            assert_eq!(varbit(engine, pid, "lunar_emote_canmimic"), 1, "the Mimic has shown an emote");
            let idx = varbit(engine, pid, "lunar_emote_loc");
            assert!((0..8).contains(&idx), "the emote is one of eight, not {idx}");
            assert_eq!(varbit(engine, pid, "lunar_emote_prog"), round);
            let press = |engine: &mut Engine, client: &mut HarnessClient, comp: i32| {
                client.if_button(1, comp, 0xFFFF, rs_ver::TypeId::NULL);
                for i in 0..10 {
                    engine.tick();
                    assert!(engine.harness_player(client.pid).is_some(), "the player is gone {i} ticks after pressing {comp}");
                }
            };
            press(engine, &mut client, comps[((idx + 1) % 8) as usize]);
            assert_eq!(varbit(engine, pid, "lunar_emote_prog"), round, "a wrong emote wins nothing");
            assert!(engine.harness_player(pid).is_some(), "the player is gone after the wrong emote in round {round}");
            press(engine, &mut client, comps[idx as usize]);
            assert!(engine.harness_player(pid).is_some(), "the player is gone after the right emote in round {round}");
            assert_eq!(varbit(engine, pid, "lunar_emote_prog"), round + 1, "the right emote counts");
            if round < 4 {
                // Past the first, a word with him is no talk at all: he just shows the next emote.
                let (nid, nx, nlevel, nz) = npc_in(engine, mimic, 27, 79);
                go_to(engine, pid, nx, nlevel, nz);
                talk_to(&mut client, nid);
                for _ in 0..5 {
                    engine.tick();
                }
            }
        }
        let talk = dream_talk(engine, &mut client, mimic, &[]);
        assert!(!talk.texts.is_empty());
        assert_eq!(square(engine, pid), (27, 79, 2));
        debrief(engine, &mut client, "lunar_emote_prog");
    });
}

// ---- Part 5: Me, the return, the Oneiromancer and the rewards ----

const ATTACK: usize = 0;
const STRENGTH: usize = 2;
const HITPOINTS: usize = 3;
/// The xp of level 99, in tenths. With less, the first hit would open a level-up box.
const XP_99: i32 = 130_344_310;
const RUNECRAFT: usize = 20;

fn coord_of(engine: &Engine, pid: Pid) -> (u16, u16, u8) {
    let c = engine.harness_player(pid).unwrap().pathing.coord;
    (c.x(), c.z(), c.y())
}

/// The nid of `name` on the Me island, if it stands there.
fn on_island(engine: &Engine, name: &str) -> Option<Nid> {
    let id = engine.cache.npcs.get_by_debugname(name).unwrap().id;
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == id && n.npc.pathing.coord.x() / 64 == 28 && n.npc.pathing.coord.z() / 64 == 79)
        .map(|n| n.npc.uid.nid())
}

/// A click on the first combat style, which works out the attack roll and max hit from levels that
/// were set without `[changestat]`; without it the player fights like a level 1.
fn ready_to_fight(engine: &mut Engine, client: &mut HarnessClient) {
    client.if_button(1, com("combat_side:button1"), 0xFFFF, TypeId::NULL);
    engine.tick();
    client.packets();
}

fn finish_setup(engine: &mut Engine, who: &str) -> (HarnessClient, Pid) {
    let (client, pid) = in_dream(engine, who);
    for lesson in ["lunar_skill_prog", "lunar_tree_prog", "lunar_floor_prog", "lunar_dice_prog", "lunar_emote_prog", "lunar_num_prog"] {
        set_varbit(engine, pid, lesson, 6);
    }
    (client, pid)
}

#[test]
fn lunar_diplomacy_me_and_the_oneiromancer_complete_the_quest() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        // The bronze hatchet keeps the player out of the final battle.
        let (mut client, pid) = finish_setup(engine, "lunar_me1");
        give(engine, pid, 0, "bronze_axe");
        dream_talk(engine, &mut client, "lunar_moon_dream_man", &["Of course, I'm ready."]);
        assert_eq!(square(engine, pid), (27, 79, 2), "the hatchet bars the way");

        let (mut client, pid) = finish_setup(engine, "lunar_me2");
        wear(engine, pid, 3, "lunar_moonclan_liminal_staff");
        // Levels set directly: a level-up box would interrupt the talk.
        // Me hits as hard as the player and has as many life points.
        for stat in [ATTACK, STRENGTH, HITPOINTS] {
            let player = engine.harness_player_mut(pid).unwrap();
            player.stats.levels[stat] = 99;
            player.stats.base_levels[stat] = 99;
            player.stats.xp[stat] = XP_99;
        }
        ready_to_fight(engine, &mut client);
        // Before the talk: Me strikes as soon as it ends.
        set_varbit(engine, pid, "life_points", 990);
        dream_talk(engine, &mut client, "lunar_moon_dream_man", &["Of course, I'm ready."]);
        for _ in 0..3 {
            engine.tick();
        }
        assert_eq!(square(engine, pid), (28, 79, 2), "carried to the island");
        assert!(on_island(engine, "quest_lunar_mirror_of_player").is_some(), "Me stands there");

        // Both are moved about the platform.
        let start = coord_of(engine, pid);
        let mut moved = false;
        // A shuffle every 25 ticks; one of its three layouts is the start's own, so up to eight.
        for _ in 0..200 {
            set_varbit(engine, pid, "life_points", 990);
            client.send(ClientProt::NoTimeout, &[]);
            engine.tick();
            moved |= coord_of(engine, pid) != start;
            if moved {
                break;
            }
        }
        assert!(moved, "the player teleports around the platform");

        for _ in 0..80 {
            if quest(engine, pid) != 180 {
                break;
            }
            set_varbit(engine, pid, "life_points", 990);
            if let Some(me) = on_island(engine, "quest_lunar_mirror_of_player") {
                client.op_npc(2, me);
            }
            for _ in 0..5 {
                engine.tick();
            }
            client.packets();
        }
        for _ in 0..10 {
            engine.tick();
        }
        assert_eq!(quest(engine, pid), 185, "Me is beaten");
        assert_eq!(square(engine, pid), (27, 79, 2), "back with the Ethereal Man");
        assert!(on_island(engine, "quest_lunar_mirror_of_player").is_none(), "Me is gone");
        client.packets();

        let talk = dream_talk(engine, &mut client, "lunar_moon_dream_man", &[]);
        assert!(talk.said("I did it! I confronted myself!"), "{:?}", talk.texts);
        assert!(talk.said("Go read the book on the lecturn."), "{:?}", talk.texts);

        go_to(engine, pid, DREAM_X + 31, 2, DREAM_Z + 31);
        client.op_loc(1, DREAM_X + 31, DREAM_Z + 31, loc_named(engine, "lunar_dream_dream_plinth"));
        let book = converse(engine, &mut client, &["Yes"], 100);
        assert!(book.said("It seems to be my life story"), "{:?}", book.texts);
        assert!(book.said("Was it all a dream?"), "{:?}", book.texts);
        assert_eq!(square(engine, pid), (32, 61, 0), "the book wakes the player");

        wear(engine, pid, 2, "lunar_seal_of_passage");
        let (magic, runecraft) = {
            let stats = &engine.harness_player(pid).unwrap().stats;
            (stats.xp[MAGIC], stats.xp[RUNECRAFT])
        };
        let qp = engine.cache.varps.get_by_debugname("qp").unwrap().id;
        let points = engine.harness_player(pid).unwrap().vars.get(qp.g2()).as_int();
        let (oneiro, ox, olevel, oz) = npc_in(engine, "lunar_oneiromancer", 33, 60);
        go_to(engine, pid, ox, olevel, oz);
        client.packets();
        let talk = chat(engine, &mut client, oneiro, &[]);
        assert!(talk.said("I understand now!"), "{:?}", talk.texts);
        let mut packets = talk.packets;
        for _ in 0..3 {
            engine.tick();
            packets.extend(client.packets());
        }
        assert_eq!(quest(engine, pid), 190, "the quest is complete");
        // The 2011 reward scroll, from its picture (File:Lunar Diplomacy reward.png, 2010-03-22).
        let texts = rs_test::talk::settexts(&packets);
        for (line, want) in [
            ("quest_title_ver3", "You have completed 'Lunar Diplomacy'!"),
            ("quest_reward1_ver3", "2 Quest Points, 5000 Magic"),
            ("quest_reward2_ver3", "and Runecrafting XP, access"),
            ("quest_reward3_ver3", "to the Lunar Spellbook and 50"),
            ("quest_reward4_ver3", "Astral Runes!"),
        ] {
            let line_com = com(&format!("questscroll_ver3:{line}")) as u32;
            let shown = texts.iter().rev().find(|(c, _)| *c == line_com).map(|(_, t)| t.as_str());
            assert_eq!(shown, Some(want), "{line}");
        }
        let player = engine.harness_player(pid).unwrap();
        assert_eq!(player.stats.xp[MAGIC] - magic, 50_000, "5,000 Magic xp");
        assert_eq!(player.stats.xp[RUNECRAFT] - runecraft, 50_000, "5,000 Runecrafting xp");
        assert!(player.vars.get(qp.g2()).as_int() >= points + 2, "2 quest points");
        assert_eq!(held(engine, pid, "astralrune"), 50);
    });
}

#[test]
fn lunar_diplomacy_every_suqah_drops_its_hide_big_bones_and_grimy_herbs() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let names = ["lunar_suqka", "lunar_suqka2", "lunar_suqka3", "lunar_suqka4", "lunar_suqka5", "lunar_suqka6", "lunar_suqka7"];
        let (mut guam, mut marrentill) = (0, 0);
        let mut kills = 0;
        for name in names {
            let id = engine.cache.npcs.get_by_debugname(name).unwrap().id;
            let spawned = engine.npc_list.npcs.iter().flatten().filter(|n| n.npc.uid.id() == id).count().min(4);
            assert!(spawned > 0, "{name} is spawned");
            for i in 0..spawned {
                engine.harness_reset();
                let who = format!("lunar_sq{kills}");
                let mut client = engine.harness_login_returning(&who).expect("login");
                engine.tick();
                let pid = client.pid;
                let (nid, x, level, z) = engine
                    .npc_list
                    .npcs
                    .iter()
                    .flatten()
                    .filter(|n| n.npc.uid.id() == id)
                    .nth(i)
                    .map(|n| (n.npc.uid.nid(), n.npc.pathing.coord))
                    .map(|(nid, c)| (nid, c.x(), c.y(), c.z()))
                    .unwrap();
                // The others attack first, and whoever they fight cannot fight this one.
                world::calm(engine, x, z, 20);
                // A suqah hits up to 109, more than a new player has.
                for stat in [ATTACK, STRENGTH, HITPOINTS] {
                    let player = engine.harness_player_mut(pid).unwrap();
                    player.stats.levels[stat] = 99;
                    player.stats.base_levels[stat] = 99;
                    player.stats.xp[stat] = XP_99;
                }
                ready_to_fight(engine, &mut client);
                engine.get_npc_mut(nid).unwrap().npc.stats.levels[NpcStat::Hitpoints as usize] = 1;
                let (bx, bz) = beside(x, level, z);
                engine.harness_telejump(pid, bx, level, bz);
                for _ in 0..3 {
                    engine.tick();
                }
                let mut tile = (x, z);
                let mut dead = false;
                for tick in 0..200 {
                    let Some(npc) = engine.get_npc_mut(nid) else {
                        dead = true;
                        break;
                    };
                    if npc.npc.stats.levels[NpcStat::Hitpoints as usize] == 0 {
                        dead = true;
                        break;
                    }
                    tile = (npc.npc.pathing.coord.x(), npc.npc.pathing.coord.z());
                    if tick % 8 == 0 {
                        client.op_npc(2, nid);
                    }
                    set_varbit(engine, pid, "life_points", 990);
                    client.send(ClientProt::NoTimeout, &[]);
                    engine.tick();
                    client.packets();
                }
                assert!(dead, "{name} {i} dies");
                for _ in 0..10 {
                    engine.tick();
                    client.packets();
                }
                let mine = Some(rs_util::base37::to_userhash(&who));
                let lies = |obj: &str| {
                    let obj = obj_id(engine, obj);
                    engine
                        .zones
                        .zone(tile.0, level, tile.1)
                        .is_some_and(|zone| zone.get_obj(tile.0, tile.1, obj, mine).is_some())
                };
                assert!(lies("big_bones"), "{name} {i} leaves big bones");
                assert!(lies("suqka_hide_untanned"), "{name} {i} drops its hide");
                assert!(!lies("guam_leaf"), "{name} {i}: the herbs are grimy");
                guam += u32::from(lies("unidentified_guam"));
                marrentill += u32::from(lies("unidentified_marentill"));
                kills += 1;
            }
        }
        assert!(guam > 0 && marrentill > 0, "{guam} grimy guam and {marrentill} grimy marrentill in {kills} kills");
    });
}

#[test]
fn lunar_diplomacy_a_second_lunar_ore_cannot_be_mined() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        engine.harness_reset();
        let mut client = engine.harness_login_returning("lunar_ore1").expect("login");
        engine.tick();
        let pid = client.pid;
        set_varp(engine, pid, "lunar_quest", 180);
        harness_stat(engine, pid, MINING, 60);
        give(engine, pid, 0, "bronze_pickaxe");
        give(engine, pid, 1, "quest_lunar_magic_ore");
        let (x, z) = (32 * 64 + 24, 61 * 64 + 7);
        let rock = loc_named(engine, "lunar_mine_stalagmite_twin");
        engine.add_or_change_loc(CoordGrid::new(x + 2, 0, z), rock, LocShape::CentrepieceStraight, LocAngle::West, 1, 1, false, false, false, 0);
        go_to(engine, pid, x + 2, 0, z);
        client.packets();
        client.op_loc(1, x + 2, z, rock);
        let heard = said(engine, &mut client, 30);
        assert_eq!(held(engine, pid, "quest_lunar_magic_ore"), 1, "one ore at a time");
        assert!(heard.iter().any(|m| m == "You already have some special ore - you don't need any more."), "{heard:?}");
    });
}

#[test]
fn lunar_diplomacy_the_lunar_clothes_cannot_be_taken_off_in_the_dream() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, pid) = in_dream(engine, "lunar_undress");
        wear(engine, pid, 4, "lunar_torso");
        client.if_button(1, com("wornitems:torso"), u16::MAX, rs_ver::TypeId::NULL);
        let heard = said(engine, &mut client, 3);
        assert_eq!(held(engine, pid, "lunar_torso"), 0, "the top stays on");
        assert!(heard.iter().any(|m| m == "You can't take off your clothes in a dream. Sorry."), "{heard:?}");
    });
}
