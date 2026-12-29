//! Npcs and items two quests share, on the tree that carries both quests: the one trigger has to
//! serve each. The lines are the quests' own (quest_ics, quest_contact, quest_handsand, quest_roots).

// 647 only: the quests' scripts live in content/647 alone.
#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::names::BACKPACK;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, talk_to};
use rs_ver::TypeId;

fn obj(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .objs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no obj {name}"))
        .id
}

fn login(engine: &mut Engine, name: &str) -> HarnessClient {
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 5);
    client
}

fn settle(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) {
    for _ in 0..ticks {
        engine.tick();
        client.packets();
    }
}

fn set(engine: &mut Engine, client: &HarnessClient, varp: &str, value: i32) {
    let v = engine.cache.varps.get_by_debugname(varp).unwrap().id;
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(value));
}

fn give(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str) {
    let o = obj(engine, name);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot, o, 1);
}

fn held(engine: &Engine, client: &HarnessClient, name: &str) -> bool {
    let o = obj(engine, name);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let invs = &engine.harness_player(client.pid).unwrap().invs;
    invs.get(&inv).unwrap().total(o) > 0
}

fn use_on(engine: &mut Engine, client: &mut HarnessClient, from: (u16, &str), to: (u16, &str)) {
    let (a, b) = (obj(engine, from.1), obj(engine, to.1));
    client.if_button_t(BACKPACK, from.0, a, BACKPACK, to.0, b);
    settle(engine, client, 4);
}

fn talk(engine: &mut Engine, client: &mut HarnessClient, npc: &str) -> Conversation {
    let want = engine.cache.npcs.get_by_debugname(npc).unwrap().id;
    let (nid, x, z, level) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .filter(|n| n.npc.uid.id() == want)
        .map(|n| {
            let c = n.npc.pathing.coord;
            (n.npc.uid.nid(), c.x(), c.z(), c.y())
        })
        .next()
        .unwrap_or_else(|| panic!("{npc} is spawned"));
    for (dx, dz) in [(1i16, 0i16), (-1, 0), (0, 1), (0, -1)] {
        let at = (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz));
        if rsmod::is_flagged(at.0, at.1, level, 0x100 | 0x200000) {
            continue;
        }
        engine.harness_telejump(client.pid, at.0, level, at.1);
        settle(engine, client, 6);
        talk_to(client, nid);
        let t = converse(engine, client, &[], 400);
        if !t.texts.is_empty() {
            return t;
        }
    }
    panic!("could not talk to {npc}");
}

/// Sophanem's High Priest is a multi npc: its own trigger runs, not its child's, so the line for
/// Icthlarin's Little Helper has to be reached from Contact!'s handler.
#[test]
fn the_high_priest_serves_icthlarins_little_helper_and_contact() {
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "shared_priest");
        for (stage, line) in [
            (1, "plunder the houses of the dead"),
            (5, "managed to return the jar yet"),
            (8, "helped the embalmer and the carpenter"),
            (26, "no quests available"),
        ] {
            set(engine, &client, "main_ics_var", stage);
            let t = talk(engine, &mut client, "ics_little_hipriest_town");
            assert!(t.said(line), "stage {stage}: {:?}", t.texts);
        }
    });
}

#[test]
fn jex_serves_icthlarins_little_helper_until_contact_starts() {
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "shared_jex");
        set(engine, &client, "main_ics_var", 8);
        let t = talk(engine, &mut client, "jex");
        assert!(t.said("preparation for the burial ceremony"), "{:?}", t.texts);
        set(engine, &client, "main_ics_var", 26);
        set(engine, &client, "contact_master", 10);
        let t = talk(engine, &mut client, "jex");
        assert!(t.said("Climb down the ladder"), "{:?}", t.texts);
    });
}

/// Back to my Roots brings Zavistic a second hand once The Hand in the Sand is done.
#[test]
fn zavistic_takes_back_to_my_roots_hand() {
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "shared_zavistic");
        set(engine, &client, "handsand", 160);
        give(engine, &client, 0, "handsand2_hand");
        let t = talk(engine, &mut client, "zogre_human_zavistic_rarve");
        assert!(t.said("bring Clarence home"), "{:?}", t.texts);
        assert!(!held(engine, &client, "handsand2_hand"));
    });
}

/// Items with a trigger of their own on both sides, used in both orders.
#[test]
fn shared_items_work_in_both_orders() {
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "shared_items");
        for (a, b, made) in [
            ("handsand_pink_dye", "bullseye_lantern_lens", "handsand_rose_lens"),
            ("bullseye_lantern_lens_lunar_quest", "bullseye_lantern_unlit", "bullseye_lantern_unlit_lunar_quest"),
            ("sapphire", "bullseye_lantern_unlit", "tog_sapphire_lantern_unlit"),
            ("suqka_tooth", "pestle_and_mortar", "lunar_groundtooth"),
        ] {
            for (from, to) in [((0, a), (1, b)), ((1, b), (0, a))] {
                let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
                engine.harness_player_mut(client.pid).unwrap().invs.get_mut(&inv).unwrap().clear();
                give(engine, &client, 0, a);
                give(engine, &client, 1, b);
                use_on(engine, &mut client, from, to);
                assert!(held(engine, &client, made), "{} on {}", from.1, to.1);
                // Shut the box the result may have opened (a client silent for 100 ticks is logged out).
                converse(engine, &mut client, &[], 10);
            }
        }
    });
}
