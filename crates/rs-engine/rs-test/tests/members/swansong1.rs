//! Swan Song at 647 (`quests/quest_swansong1`): requirements, Herman's start, Kathy Corkat's boat
//! and the Wise Old Man's runes. Lines are read off https://www.youtube.com/watch?v=F1Puo92Bfec;
//! the spec is rs-majula-spec 647/quests/swansong1.toml.

#![cfg(all(since_647, before_742))]

use rs_engine::harness::HarnessClient;
use rs_engine::Engine;
use rs_util::Pid;
use rs_pack::cache::VarValue;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, talk_to};
use rs_test::world;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const COLONY: (u16, u16) = (2357, 3640);

fn set_var(engine: &mut Engine, pid: Pid, name: &str, value: i32) {
    let v = *engine.cache.varps.debugnames.get(name).unwrap();
    engine
        .harness_player_mut(pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(value));
}

fn set_varbit(engine: &mut Engine, pid: Pid, name: &str, value: i32) {
    let bit = engine.cache.varpbits.get_by_debugname(name).unwrap();
    let (varp, lsb, msb) = (bit.basevar, bit.start_bit as u32, bit.end_bit as u32);
    let mask = ((1i64 << (msb - lsb + 1)) - 1) as i32;
    let vars = &mut engine.harness_player_mut(pid).unwrap().vars;
    let cur = vars.get(varp).as_int();
    vars.set(varp, VarValue::Int((cur & !(mask << lsb)) | ((value & mask) << lsb)));
}

fn stage(engine: &Engine, pid: Pid) -> i32 {
    let bit = engine.cache.varpbits.get_by_debugname("swansong").unwrap();
    let cur = engine.harness_player(pid).unwrap().vars.get(bit.basevar).as_int();
    (cur >> bit.start_bit) & ((1 << (bit.end_bit - bit.start_bit + 1)) - 1)
}

fn set_obj(engine: &mut Engine, pid: Pid, inv: &str, slot: u16, name: &str, count: u32) {
    let o = *engine.cache.objs.debugnames.get(name).unwrap();
    let inv = *engine.cache.invs.debugnames.get(inv).unwrap();
    engine
        .harness_player_mut(pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot, o, count);
}

fn held(engine: &Engine, pid: Pid, name: &str) -> i64 {
    let o = *engine.cache.objs.debugnames.get(name).unwrap();
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    engine
        .harness_player(pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap()
        .total(o) as i64
}

fn login(engine: &mut Engine, name: &str) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    for _ in 0..10 {
        engine.tick();
    }
    client.packets();
    let pid = client.pid;
    set_var(engine, pid, "qp", 155);
    set_varbit(engine, pid, "garden_quest", 60);
    set_var(engine, pid, "varplayer_416", 285);
    client
}

/// Talks to the npc of that placed type, taking `choices`.
fn talk(engine: &mut Engine, client: &mut HarnessClient, npc: &str, choices: &[&str]) -> Conversation {
    let want = *engine.cache.npcs.debugnames.get(npc).unwrap();
    let nid = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == want)
        .map(|n| n.npc.uid.nid())
        .unwrap_or_else(|| panic!("{npc} is spawned"));
    world::meet(engine, client.pid, nid);
    for _ in 0..2 {
        engine.tick();
    }
    client.packets();
    talk_to(client, nid);
    let talk = converse(engine, client, choices, 300);
    assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
    let errors = engine.script_errors.take();
    assert!(errors.is_empty(), "no script errors: {errors:?}");
    talk
}

fn says(t: &Conversation, lines: &[&str]) {
    for line in lines {
        assert!(t.said(line), "{line:?} missing from {:?}", t.texts);
    }
}

fn at_colony(engine: &Engine, pid: Pid) {
    let at = engine.harness_player(pid).unwrap().pathing.coord;
    assert!(
        at.x().abs_diff(COLONY.0) <= 3 && at.z().abs_diff(COLONY.1) <= 3,
        "at the colony, not ({}, {})",
        at.x(),
        at.z()
    );
}

const BOAT: [&str; 3] = ["Can you take me downstream", "I'm not afraid", "Alright, I'll pay."];
const HERMAN: [&str; 3] = ["What's the rush?", "Do you need any help?", "I'm a brave adventurer!"];

#[test]
fn kathy_rows_to_the_colony_for_50_coins() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "sw_boat");
        let pid = client.pid;
        set_obj(engine, pid, "inv", 0, "coins", 120);
        let t = talk(engine, &mut client, "swan_boat_boatwoman", &BOAT);
        says(&t, &["Oh dear, oh dear, oh dear...", "for 50 shiny coins", "rows you down the river to the sea"]);
        assert_eq!(held(engine, pid, "coins"), 70);
        at_colony(engine, pid);
    });
}

#[test]
fn a_worn_ring_of_charos_gets_the_boat_free() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "sw_charm");
        let pid = client.pid;
        set_obj(engine, pid, "inv", 0, "coins", 120);
        set_obj(engine, pid, "worn", 12, "ring_of_charos_unlocked", 1);
        let t = talk(engine, &mut client, "swan_boat_boatwoman", &["Can you take me downstream", "I'm not afraid", "[Charm]"]);
        says(&t, &["you shouldn't tease a poor girl so!", "rows you down the river to the sea"]);
        assert_eq!(held(engine, pid, "coins"), 120);
        at_colony(engine, pid);
    });
}

#[test]
fn herman_takes_nobody_who_lacks_the_requirements() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        for (name, what, value) in [("sw_noqp", "qp", 100), ("sw_nogarden", "garden_quest", 50), ("sw_nofavour", "varplayer_416", 280)] {
            let mut client = login(engine, name);
            let pid = client.pid;
            if what == "garden_quest" {
                set_varbit(engine, pid, what, value);
            } else {
                set_var(engine, pid, what, value);
            }
            let t = talk(engine, &mut client, "swan_multioutside", &HERMAN);
            says(&t, &["let's have a look at you"]);
            assert!(!t.said("gratefully accepts"), "{what}: {:?}", t.texts);
            assert_eq!(stage(engine, pid), 0, "{what}");
        }
    });
}

#[test]
fn herman_starts_and_the_wise_old_man_takes_the_runes() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "sw_start");
        let pid = client.pid;
        let t = talk(engine, &mut client, "swan_multioutside", &HERMAN);
        says(&t, &["155 Quest Points is really rather a lot", "Herman talks about the Wise Old Man's adventures", "watch out for the sea trolls"]);
        assert_eq!(stage(engine, pid), 10);

        // Without the runes he asks for them and takes nothing.
        set_obj(engine, pid, "inv", 0, "bloodrune", 5);
        let ask = ["Would you like to go on a quest?"];
        let t = talk(engine, &mut client, "wom_multi", &ask);
        says(&t, &["Saving this colony shall be my swan song.", "5 Blood runes, 10 Lava runes and 10 Mist runes"]);
        assert!(!t.said("hand 'em over"), "{:?}", t.texts);
        assert_eq!(stage(engine, pid), 20);
        assert_eq!(held(engine, pid, "bloodrune"), 5);

        set_obj(engine, pid, "inv", 1, "lavarune", 11);
        set_obj(engine, pid, "inv", 2, "mistrune", 10);
        let t = talk(engine, &mut client, "wom_multi", &ask);
        says(&t, &["Ok, hand 'em over.", "I'll see you outside the Colony."]);
        assert_eq!(stage(engine, pid), 30);
        assert_eq!((held(engine, pid, "bloodrune"), held(engine, pid, "lavarune"), held(engine, pid, "mistrune")), (0, 1, 0));
    });
}

#[test]
fn runes_already_carried_go_over_in_the_first_talk() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "sw_ready");
        let pid = client.pid;
        set_varbit(engine, pid, "swansong", 10);
        for (slot, rune, n) in [(0, "bloodrune", 5), (1, "lavarune", 10), (2, "mistrune", 10)] {
            set_obj(engine, pid, "inv", slot, rune, n);
        }
        let t = talk(engine, &mut client, "wom_multi", &["Would you like to go on a quest?"]);
        says(&t, &["I just happen to have those with me!", "Sometimes I amaze even myself.", "I'll see you outside the Colony."]);
        assert_eq!(stage(engine, pid), 30);
    });
}
