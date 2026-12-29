//! Garden of Tranquility at 647, part 1 (`quests/quest_garden_of_tranquility`): the start,
//! the list, the patches before the start and the Wise Old Man's diplomacy test.

#![cfg(all(since_647, before_742))]

use crate::client_packet;

use client_packet::ClientPacket;
use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, settexts, talk_to};
use rs_util::Nid;
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const BACKPACK: i32 = 149 << 16;
const QUIZ: i32 = 133 << 16;
const FARMING: usize = 19;
const RING_SLOT: u16 = 12;

fn id(engine: &Engine, kind: &str, name: &str) -> TypeId {
    let map = match kind {
        "npc" => &engine.cache.npcs.debugnames,
        "loc" => &engine.cache.locs.debugnames,
        "varp" => &engine.cache.varps.debugnames,
        "obj" => &engine.cache.objs.debugnames,
        _ => unreachable!(),
    };
    *map.get(name).unwrap_or_else(|| panic!("no {kind} {name}"))
}

fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    let v = id(engine, "varp", "garden_varp_1");
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int()
        & 63
}

fn set_stage(engine: &mut Engine, client: &HarnessClient, value: i32) {
    let v = id(engine, "varp", "garden_varp_1");
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(value));
}

fn settle(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) {
    for _ in 0..ticks {
        engine.tick();
    }
    client.packets();
}

fn login(engine: &mut Engine, name: &str, farming: u16) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.stats.levels[FARMING] = farming;
    player.stats.base_levels[FARMING] = farming;
    player.stats.xp[FARMING] = 8_000_000;
    client
}

fn no_errors(engine: &mut Engine) {
    let errors = engine.script_errors.take();
    assert!(errors.is_empty(), "no script errors: {errors:?}");
}

fn walkable(x: u16, level: u8, z: u16) -> bool {
    !rsmod::is_flagged(x, z, level, 0x100 | 0x200000)
}

/// Stands beside the npc (the one on the surface) and starts the talk.
fn approach(engine: &mut Engine, client: &mut HarnessClient, npc: &str) {
    let want = id(engine, "npc", npc);
    let (nid, x, z, level): (Nid, u16, u16, u8) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .filter(|n| n.npc.uid.id() == want && n.npc.pathing.coord.z() < 4000)
        .map(|n| {
            let c = n.npc.pathing.coord;
            (n.npc.uid.nid(), c.x(), c.z(), c.y())
        })
        .next()
        .unwrap_or_else(|| panic!("{npc} is spawned"));
    let at = [(1i16, 0i16), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
        .find(|&(ax, az)| walkable(ax, level, az))
        .expect("a tile beside the npc");
    engine.harness_telejump(client.pid, at.0, level, at.1);
    settle(engine, client, 2);
    talk_to(client, nid);
}

/// Puts `objs` in the backpack from slot 0.
fn carry(engine: &mut Engine, client: &HarnessClient, objs: &[&str]) {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let ids: Vec<TypeId> = objs.iter().map(|o| id(engine, "obj", o)).collect();
    let player = engine.harness_player_mut(client.pid).unwrap();
    let backpack = player.invs.get_mut(&inv).unwrap();
    for (slot, o) in ids.into_iter().enumerate() {
        backpack.set(slot as u16, o, 1);
    }
}

fn wear_ring(engine: &mut Engine, client: &HarnessClient, ring: &str) {
    let worn = engine.cache.invs.get_by_debugname("worn").unwrap().id;
    let ring = id(engine, "obj", ring);
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.invs.get_mut(&worn).unwrap().set(RING_SLOT, ring, 1);
}

fn total(engine: &Engine, client: &HarnessClient, inv: &str, obj: &str) -> i64 {
    let inv = engine.cache.invs.get_by_debugname(inv).unwrap().id;
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .map_or(0, |i| i.total(id(engine, "obj", obj)) as i64)
}

/// The texts set over the next few ticks.
fn look(engine: &mut Engine, client: &mut HarnessClient) -> Conversation {
    let mut t = Conversation::default();
    for _ in 0..4 {
        engine.tick();
        let packets = client.packets();
        t.texts
            .extend(settexts(&packets).into_iter().map(|(_, s)| s));
    }
    t
}

/// Clicks `answers` (0 = A) in the open test, then follows what comes after with `choices`.
fn take_test(
    engine: &mut Engine,
    client: &mut HarnessClient,
    answers: [i32; 7],
    choices: &[&str],
) -> Conversation {
    for (n, answer) in answers.into_iter().enumerate() {
        let mut p = ClientPacket::new();
        p.p4(QUIZ | answer).p2_alt3(65535).p2_alt1(65535);
        client.send(ClientProt::IfButton1, &p.finish());
        if n < 6 {
            let t = look(engine, client);
            assert!(t.said(&format!("{}/7", n + 2)), "{n}: {:?}", t.texts);
        }
    }
    let t = converse(engine, client, choices, 400);
    assert!(t.unanswered.is_none(), "{:?}", t.unanswered);
    t
}

const RIGHT: [i32; 7] = [0, 1, 0, 1, 2, 1, 2];

#[test]
fn ellamaria_starts_the_quest_and_gives_the_list() {
    let _g = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "gar_start", 25);
        approach(engine, &mut client, "ellamaria");
        let t = converse(engine, &mut client, &["I would be happy"], 400);
        assert!(t.unanswered.is_none(), "{:?}", t.unanswered);
        assert_eq!(stage(engine, &client), 10, "{:?}", t.texts);
        assert_eq!(total(engine, &client, "inv", "garden_list"), 1);
        no_errors(engine);
    });
}

#[test]
fn below_farming_25_the_quest_does_not_start() {
    let _g = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "gar_low", 24);
        approach(engine, &mut client, "ellamaria");
        let t = converse(engine, &mut client, &["I would be happy"], 400);
        assert!(t.unanswered.is_none(), "{:?}", t.unanswered);
        assert!(!t.texts.is_empty());
        assert_eq!(stage(engine, &client), 0);
        assert_eq!(total(engine, &client, "inv", "garden_list"), 0);
        no_errors(engine);
    });
}

#[test]
fn reading_the_list_shows_the_items() {
    let _g = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "gar_list", 25);
        carry(engine, &client, &["garden_list"]);
        set_stage(engine, &client, 10);
        settle(engine, &mut client, 3);
        let mut p = ClientPacket::new();
        p.p4(BACKPACK)
            .p2_alt3(id(engine, "obj", "garden_list").int())
            .p2_alt1(0);
        client.send(ClientProt::IfButton1, &p.finish());
        let t = look(engine, &mut client);
        assert!(
            t.said("Delphiniums (see Elstan near Falador)"),
            "{:?}",
            t.texts
        );
        assert!(t.said("A statue of a king from outside Lumbridge Castle."));
        no_errors(engine);
    });
}

#[test]
fn a_patch_before_the_start_belongs_to_the_palace() {
    let _g = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "gar_patch", 25);
        let loc = id(engine, "loc", "garden_delphinium_patch");
        // The bed is walled in places, so take the first side that reaches one of its tiles.
        let mut found = None;
        for (patch, stand) in [
            ((3227, 3474), (3228, 3474)),
            ((3227, 3474), (3227, 3473)),
            ((3227, 3476), (3228, 3476)),
            ((3225, 3478), (3225, 3479)),
            ((3225, 3475), (3224, 3475)),
        ] {
            engine.harness_telejump(client.pid, stand.0, 0, stand.1);
            settle(engine, &mut client, 3);
            client.op_loc(2, patch.0, patch.1, loc);
            let t = converse(engine, &mut client, &[], 60);
            if !t.messages.iter().any(|m| m == "I can't reach that!") {
                found = Some((patch, t));
                break;
            }
        }
        let (patch, t) = found.expect("a delphinium patch can be reached");
        assert!(
            t.said("property of Varrock palace"),
            "{:?} {:?}",
            t.texts,
            t.messages
        );
        client.op_loc(1, patch.0, patch.1, loc);
        let t = converse(engine, &mut client, &[], 60);
        assert!(
            t.said("doing with that patch"),
            "{:?} {:?}",
            t.texts,
            t.messages
        );
        no_errors(engine);
    });
}

#[test]
fn passing_the_diplomacy_test_charms_the_worn_ring() {
    let _g = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "gar_pass", 25);
        wear_ring(engine, &client, "ring_of_charos");
        set_stage(engine, &client, 10);
        approach(engine, &mut client, "wom_multi");
        let t = converse(engine, &mut client, &[], 400);
        assert!(t.said("1/7"), "{:?}", t.texts);
        let t = take_test(engine, &mut client, RIGHT, &["Thanks for your help"]);
        assert!(t.said("Congratulations"), "{:?}", t.texts);
        assert_eq!(total(engine, &client, "worn", "ring_of_charos_unlocked"), 1);
        assert_eq!(total(engine, &client, "worn", "ring_of_charos"), 0);
        assert_eq!(stage(engine, &client), 20);
        no_errors(engine);
    });
}

#[test]
fn a_wrong_answer_leaves_the_ring_and_the_test_can_be_retaken() {
    let _g = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "gar_fail", 25);
        carry(engine, &client, &["ring_of_charos"]);
        set_stage(engine, &client, 10);
        approach(engine, &mut client, "wom_multi");
        let t = converse(engine, &mut client, &[], 400);
        assert!(t.said("1/7"), "{:?}", t.texts);
        let mut wrong = RIGHT;
        wrong[6] = 0;
        take_test(engine, &mut client, wrong, &["Oh well"]);
        assert_eq!(total(engine, &client, "inv", "ring_of_charos"), 1);
        assert_eq!(total(engine, &client, "inv", "ring_of_charos_unlocked"), 0);
        assert_eq!(stage(engine, &client), 17);
        approach(engine, &mut client, "wom_multi");
        let t = converse(engine, &mut client, &[], 400);
        assert!(t.said("retake"), "{:?}", t.texts);
        take_test(engine, &mut client, RIGHT, &["Thanks for your help"]);
        assert_eq!(total(engine, &client, "inv", "ring_of_charos_unlocked"), 1);
        assert_eq!(total(engine, &client, "inv", "ring_of_charos"), 0);
        no_errors(engine);
    });
}
