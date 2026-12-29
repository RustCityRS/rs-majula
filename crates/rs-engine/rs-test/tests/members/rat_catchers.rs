//! Rat Catchers at 2011: quest config 67 (2 quest points, done at `ratcatch_var` = 127).
//! Stage values between 5 and 127 are content's own (`quests/quest_rat_catchers`).

#![cfg(since_647)]

use std::sync::Mutex;

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::runner;
use rs_test::talk::{converse, talk_to};
use rs_ver::TypeId;

static TURN: Mutex<()> = Mutex::new(());

/// Jimmy Dazzler (n40_51 tile 2,56) and Hooknosed Jack (n51_53 tile 4,8), cache 786's spawns.
const JIMMY: (u16, u16) = (2562, 3320);
const JACK: (u16, u16) = (3268, 3400);
const JOE: (u16, u16) = (2930, 10213);

fn id(engine: &Engine, kind: &str, name: &str) -> TypeId {
    let id = match kind {
        "obj" => engine.cache.objs.get_by_debugname(name).map(|t| t.id),
        "npc" => engine.cache.npcs.get_by_debugname(name).map(|t| t.id),
        "loc" => engine.cache.locs.get_by_debugname(name).map(|t| t.id),
        "varp" => engine.cache.varps.get_by_debugname(name).map(|t| t.id),
        _ => unreachable!(),
    };
    id.unwrap_or_else(|| panic!("no {kind} {name}"))
}


fn varp(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let v = id(engine, "varp", name);
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int()
}

/// Bits `from..=to` of varp 1178, `wolf_var`: `wolf_quest` 1-10, `wolf_trapdoor` 11-12,

fn held(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let o = id(engine, "obj", name);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap()
        .total(o) as i32
}

fn settle(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) {
    for _ in 0..ticks {
        engine.tick();
    }
    client.packets();
}


fn beside(x: u16, level: u8, z: u16) -> (u16, u16) {
    [(1i16, 0i16), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
        .find(|&(x, z)| !rsmod::is_flagged(x, z, level, 0x100 | 0x200000))
        .unwrap_or_else(|| panic!("a walkable tile beside {x}, {z}"))
}

fn ratcatch(engine: &Engine, client: &HarnessClient) -> i32 {
    varp(engine, client, "main_ratcatch_var") & 0xFF
}

fn start_at(engine: &mut Engine, name: &str, stage: i32, at: (u16, u16)) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    let v = id(engine, "varp", "main_ratcatch_var");
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(stage));
    let (x, z) = beside(at.0, 0, at.1);
    engine.harness_telejump(client.pid, x, 0, z);
    settle(engine, &mut client, 3);
    client
}

fn click(engine: &Engine, client: &mut HarnessClient, npc_name: &str) {
    let want = id(engine, "npc", npc_name);
    let nid = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == want)
        .map(|n| n.npc.uid.nid())
        .unwrap_or_else(|| panic!("{npc_name} is spawned"));
    talk_to(client, nid);
}

fn talk(engine: &mut Engine, client: &mut HarnessClient, npc_name: &str) {
    click(engine, client, npc_name);
    let t = converse(engine, client, &[], 400);
    assert!(t.unanswered.is_none(), "{:?}", t.unanswered);
}

/// Talk-to on an npc that says nothing here (no sourced line): only the walk and the script run.
fn talk_silent(engine: &mut Engine, client: &mut HarnessClient, npc_name: &str) {
    click(engine, client, npc_name);
    settle(engine, client, 10);
}

#[test]
fn jimmy_dazzler_hands_over_the_directions() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = start_at(engine, "rc_jimmy", 15, JIMMY);
        talk_silent(engine, &mut client, "vc_jimmy_dazzler");
        assert_eq!(ratcatch(engine, &client), 20, "directions given");
        assert_eq!(held(engine, &client, "ratcatchers_party_directions"), 1);
    });
}

#[test]
fn hooknosed_jack_sets_the_poison_job() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = start_at(engine, "rc_jack", 30, JACK);
        talk_silent(engine, &mut client, "vc_hooknosed_jack");
        assert_eq!(ratcatch(engine, &client), 35, "poison job set");
    });
}

#[test]
fn smokin_joe_takes_the_report_after_the_two_cat_job() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = start_at(engine, "rc_joe", 70, JOE);
        talk(engine, &mut client, "vc_smokin_joe");
        assert_eq!(ratcatch(engine, &client), 75, "sent to The Face");
    });
}
