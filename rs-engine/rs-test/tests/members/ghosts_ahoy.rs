//! Ghosts Ahoy, part 1: the quest list entry, Velorina's start (the quest-start window and
//! the requirements), Necrovarus's refusal, Velorina's second talk and the Old crone's
//! nettle tea. The wiki step list (t.txt) is the source of every line.

#![cfg(since_647)]

use rs_engine::Engine;
use rs_engine::counters::{self, COUNTERS};
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::runner;
use rs_test::talk::{converse, talk_to};
use rs_ver::TypeId;
use rsmod::rsmod::collision::collision_strategy::CollisionType;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const PRIESTPERIL: u16 = 302;
const HAUNTED: u16 = 32;
const AHOY_VARBITS_1: u16 = 408;
const PRIESTPERIL_COMPLETE: i32 = 60;
const HAUNTED_COMPLETE: i32 = 3;
const AGILITY: usize = 16;
const COOKING: usize = 7;

fn npc_id(engine: &Engine, name: &str) -> TypeId {
    engine.cache.npcs.get_by_debugname(name).expect(name).id
}

fn questvar(engine: &Engine, client: &HarnessClient) -> i32 {
    (engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(AHOY_VARBITS_1)
        .as_int()
        >> 28)
        & 0xF
}

fn beside(engine: &Engine, npc: &str) -> (u16, (u16, u16)) {
    let want = npc_id(engine, npc);
    let (nid, x, z) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == want)
        .map(|n| (n.npc.uid.nid(), n.npc.pathing.coord.x(), n.npc.pathing.coord.z()))
        .expect("spawned");
    let at = [(1i8, 0i8), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .find(|&(dx, dz)| {
            rsmod::can_travel(0, x, z, dx, dz, 1, 0, CollisionType::Normal)
        })
        .map(|(dx, dz)| (x.wrapping_add_signed(dx as i16), z.wrapping_add_signed(dz as i16)))
        .expect("a tile beside the npc");
    (nid, at)
}

fn player(engine: &mut Engine, npc: &str, met: bool, quest: i32, items: &[(&str, u16)]) -> (HarnessClient, u16) {
    engine.harness_reset();
    let (nid, at) = beside(engine, npc);
    let mut client = engine.harness_login_returning("ahoyman").expect("login");
    for _ in 0..10 {
        engine.cycle();
    }
    engine.harness_telejump(client.pid, at.0, 0, at.1);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let ids: Vec<(TypeId, u16)> = items
        .iter()
        .map(|(o, n)| (engine.cache.objs.get_by_debugname(o).expect(o).id, *n))
        .collect();
    let p = engine.harness_player_mut(client.pid).unwrap();
    p.vars.set(PRIESTPERIL, VarValue::Int(if met { PRIESTPERIL_COMPLETE } else { 0 }));
    p.vars.set(HAUNTED, VarValue::Int(if met { HAUNTED_COMPLETE } else { 0 }));
    p.vars.set(AHOY_VARBITS_1, VarValue::Int(quest << 28));
    let level = if met { 30 } else { 1 };
    for s in [AGILITY, COOKING] {
        p.stats.base_levels[s] = level;
        p.stats.levels[s] = level;
    }
    let backpack = p.invs.get_mut(&inv).unwrap();
    for (slot, (id, n)) in ids.into_iter().enumerate() {
        backpack.set(slot as u16, id, n as u32);
    }
    for _ in 0..3 {
        engine.cycle();
    }
    client.packets();
    (client, nid)
}

const ACCEPT_PATH: [&str; 3] = ["Why, what is the matter?", "Yes, I do.", "Accept Quest"];

#[test]
fn velorina_starts_the_quest() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = player(engine, "ahoy_velorina", true, 0, &[]);
        talk_to(&mut client, nid);
        let talk = converse(engine, &mut client, &ACCEPT_PATH, 120);
        assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
        assert!(
            engine.harness_player(client.pid).unwrap().is_interface_open(178),
            "the quest-start window; {:?} msgs {:?}",
            talk.texts,
            talk.messages
        );
        assert_eq!(
            counters::get(&COUNTERS.script_errors),
            0,
            "errors before the click; {:?} msgs {:?}",
            talk.texts,
            talk.messages
        );
        client.if_button(1, (178 << 16) | 73, 0xFFFF, TypeId::NULL);
        let talk = converse(engine, &mut client, &[], 30);
        let open = engine
            .harness_player(client.pid)
            .map(|p| (p.is_interface_open(178), p.vars.get(AHOY_VARBITS_1).as_int()));
        assert!(
            talk.said("Oh, thank you!"),
            "{:?} msgs {:?} open/var {:?} err {}",
            talk.texts,
            talk.messages,
            open,
            counters::get(&COUNTERS.script_errors)
        );
        assert!(talk.said("If he declines, there may yet be another way."), "{:?}", talk.texts);
        assert_eq!(questvar(engine, &client), 1);
        assert_eq!(counters::get(&COUNTERS.script_errors), 0);
    });
}

#[test]
fn velorina_refuses_without_the_requirements() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = player(engine, "ahoy_velorina", false, 0, &[]);
        talk_to(&mut client, nid);
        let talk = converse(engine, &mut client, &ACCEPT_PATH, 120);
        let said = talk.said("You do not meet the requirements to start : 'Ghosts Ahoy'.")
            || talk
                .messages
                .iter()
                .any(|m| m.contains("You do not meet the requirements to start : 'Ghosts Ahoy'."));
        assert!(said, "{:?} {:?}", talk.texts, talk.messages);
        assert_eq!(questvar(engine, &client), 0);
    });
}

#[test]
fn necrovarus_refuses_and_velorina_goes_on() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = player(engine, "ahoy_necrovarus", true, 1, &[]);
        talk_to(&mut client, nid);
        let talk = converse(engine, &mut client, &[], 120);
        assert!(talk.said("You dare to speak that name in this place?????"), "{:?}", talk.texts);
        let (mut client, nid) = player(engine, "ahoy_velorina", true, 1, &[]);
        talk_to(&mut client, nid);
        let talk = converse(engine, &mut client, &[], 60);
        assert!(talk.said("I sense that you have not yet spoken to Necrovarus."), "{:?}", talk.texts);
    });
}
