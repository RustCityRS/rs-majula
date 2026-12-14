//! Lunar Diplomacy, part 1: Lokar Searunner's start in Rellekka, Brundt's seal of passage and the
//! sail to the Pirates' Cove (dialogue: 2013 transcript, rev 8495653, quest unchanged since).

#![cfg(since_530)]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::names::BACKPACK;
use rs_test::runner;
use rs_test::talk::{converse, talk_to};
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

fn npc(engine: &Engine, name: &str) -> (u16, u16, u16) {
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

fn set_varp(engine: &mut Engine, pid: u16, name: &str, value: i32) {
    let varp = engine.cache.varps.get_by_debugname(name).unwrap().id;
    engine
        .harness_player_mut(pid)
        .unwrap()
        .vars
        .set(varp.g2(), VarValue::Int(value));
}

fn quest(engine: &Engine, pid: u16) -> i32 {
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
fn visitor(engine: &mut Engine, who: &str, name: &str, fit: bool) -> (HarnessClient, u16) {
    engine.harness_reset();
    let (nid, x, z) = npc(engine, name);
    let client = engine.harness_login_returning(who).expect("login");
    engine.cycle();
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
        engine.cycle();
    }
    client.packets();
    (client, nid)
}

fn seals(engine: &Engine, pid: u16) -> u32 {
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
            engine.cycle();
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
fn npc_in(engine: &Engine, name: &str, sx: u16, sz: u16) -> (u16, u16, u8, u16) {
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

fn held(engine: &Engine, pid: u16, name: &str) -> u32 {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let obj = obj_id(engine, name);
    engine.harness_player(pid).unwrap().invs.get(&inv).unwrap().total(obj)
}

fn give(engine: &mut Engine, pid: u16, slot: u16, name: &str) {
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

fn set_varbit(engine: &mut Engine, pid: u16, name: &str, value: i32) {
    let bit = engine.cache.varpbits.get_by_debugname(name).unwrap();
    let (varp, lsb, msb) = (bit.basevar, bit.start_bit as u32, bit.end_bit as u32);
    let width = msb - lsb + 1;
    let mask = ((1i64 << width) - 1) as i32;
    let vars = &mut engine.harness_player_mut(pid).unwrap().vars;
    let cur = vars.get(varp).as_int();
    vars.set(varp, VarValue::Int((cur & !(mask << lsb)) | ((value & mask) << lsb)));
}

fn varbit(engine: &Engine, pid: u16, name: &str) -> i32 {
    let bit = engine.cache.varpbits.get_by_debugname(name).unwrap();
    let (lsb, width) = (bit.start_bit as u32, bit.end_bit as u32 - bit.start_bit as u32 + 1);
    let cur = engine.harness_player(pid).unwrap().vars.get(bit.basevar).as_int();
    (cur >> lsb) & ((1i64 << width) - 1) as i32
}

/// A player with the seal, on the Lady Zay at the cove, beside npc `name`, at quest stage `stage`.
fn aboard(engine: &mut Engine, who: &str, name: &str, stage: i32) -> (HarnessClient, u16) {
    engine.harness_reset();
    let (nid, x, level, z) = npc_in(engine, name, 34, 59);
    let mut client = engine.harness_login_returning(who).expect("login");
    engine.cycle();
    let (sx, sz) = beside(x, level, z);
    engine.harness_telejump(client.pid, sx, level, sz);
    set_varp(engine, client.pid, "lunar_quest", stage);
    give(engine, client.pid, 0, "lunar_seal_of_passage");
    for _ in 0..3 {
        engine.cycle();
    }
    client.packets();
    (client, nid)
}

fn chat(engine: &mut Engine, client: &mut HarnessClient, nid: u16, choices: &[&str]) -> rs_test::talk::Conversation {
    talk_to(client, nid);
    let talk = converse(engine, client, choices, 600);
    assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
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
            engine.cycle();
        }
        let talk = chat(engine, &mut client, jack, &[]);
        assert!(talk.said("Oh, I'm sooooo scared now."), "{:?}", talk.texts);
        assert_eq!(quest(engine, pid), 45);
        // Back to the captain: "Hello again".
        let (_, x, level, z) = npc_in(engine, "lunar_pirate_captain", 34, 59);
        let (sx, sz) = beside(x, level, z);
        engine.harness_telejump(pid, sx, level, sz);
        for _ in 0..3 {
            engine.cycle();
        }
        let talk = chat(engine, &mut client, bentley, &[]);
        assert!(talk.said("Hello again."), "{:?}", talk.texts);
        assert_eq!(quest(engine, pid), 50);
        // Jack again: the jinx.
        let (_, jx, jl, jz) = npc_in(engine, "lunar_pirate_navigator_multi", 34, 59);
        let (sx, sz) = beside(jx, jl, jz);
        engine.harness_telejump(pid, sx, jl, sz);
        for _ in 0..3 {
            engine.cycle();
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
                engine.cycle();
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
            engine.cycle();
        }
        assert_eq!(held(engine, pid, "bullseye_lantern_unlit_lunar_quest"), 1);
        assert_eq!(held(engine, pid, "bullseye_lantern_lens_lunar_quest"), 0);
        let unlit = obj_id(engine, "bullseye_lantern_unlit_lunar_quest");
        let tinder = obj_id(engine, "tinderbox");
        client.if_button_t(BACKPACK, 3, tinder, BACKPACK, 1, unlit);
        for _ in 0..4 {
            engine.cycle();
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
                engine.cycle();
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
            engine.cycle();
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
