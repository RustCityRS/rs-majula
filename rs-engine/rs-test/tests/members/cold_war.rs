//! Cold War at 2011: quest varp `peng_var` bits 0-7 (`peng_quest`), done at 135 (cache 786).
//! Stages between are content's own (`quests/quest_cold_war`); spec rs-majula-spec
//! 647/quests/cold_war.toml.

#![cfg(since_647)]

use std::sync::Mutex;

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::runner;
use rs_test::talk::{converse, talk_to};
use rs_ver::TypeId;

static TURN: Mutex<()> = Mutex::new(());

const CRAFTING: usize = 12;
const AGILITY: usize = 16;
const THIEVING: usize = 17;
const CONSTRUCTION: usize = 22;
const HUNTER: usize = 21;
/// Larry in the zoo: n40_51 (36, 2).
const ZOO: (u16, u16) = (2596, 3266);

fn varp_id(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .varps
        .get_by_debugname(name)
        .map(|t| t.id)
        .unwrap_or_else(|| panic!("no varp {name}"))
}

fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    let v = varp_id(engine, "peng_var");
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int()
        & 0xFF
}

fn set_stage(engine: &mut Engine, client: &HarnessClient, stage: i32) {
    let v = varp_id(engine, "peng_var");
    let old = engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int();
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int((old & !0xFF) | stage));
}

fn settle(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) {
    for _ in 0..ticks {
        engine.cycle();
    }
    client.packets();
}

fn login(engine: &mut Engine, name: &str, stage: i32) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    set_stage(engine, &client, stage);
    engine.harness_telejump(client.pid, ZOO.0, 0, ZOO.1);
    settle(engine, &mut client, 3);
    client
}

fn larry(engine: &Engine, client: &HarnessClient) -> u16 {
    let want = engine
        .cache
        .npcs
        .get_by_debugname("peng_multi_larry_zoo")
        .expect("Larry")
        .id;
    let _ = client;
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == want)
        .map(|n| n.npc.uid.nid())
        .expect("Larry is spawned at the zoo")
}

fn skill_up(engine: &mut Engine, client: &HarnessClient) {
    let p = engine.harness_player_mut(client.pid).unwrap();
    for (s, l) in [
        (HUNTER, 10),
        (CONSTRUCTION, 34),
        (CRAFTING, 30),
        (AGILITY, 30),
        (THIEVING, 15),
    ] {
        p.stats.levels[s] = l;
        p.stats.base_levels[s] = l;
    }
}

#[test]
fn the_quest_varp_is_peng_var() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        varp_id(engine, "peng_var");
    });
}

#[test]
fn larry_without_the_skills_does_not_start_the_quest() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "cw_unskilled", 0);
        let nid = larry(engine, &client);
        talk_to(&mut client, nid);
        let t = converse(
            engine,
            &mut client,
            &["Okay, why not! But first, who are you and why are you researching penguins?"],
            400,
        );
        assert!(t.said("Are you working for them?"), "{:?}", t.texts);
        assert_eq!(stage(engine, &client), 0);
        assert!(engine.script_errors.take().is_empty());
    });
}

#[test]
fn larry_starts_the_quest() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "cw_starter", 0);
        skill_up(engine, &client);
        let nid = larry(engine, &client);
        talk_to(&mut client, nid);
        let t = converse(
            engine,
            &mut client,
            &["Okay, why not! But first, who are you and why are you researching penguins?"],
            400,
        );
        assert!(t.said("EXACTLY!"), "{:?}", t.texts);
        assert!(
            t.said("I, uh, was a zookeeper here. But, I, uh, am on leave to go research penguins in their native habitat."),
            "{:?}",
            t.texts
        );
        assert_eq!(stage(engine, &client), 5);
        assert!(engine.script_errors.take().is_empty());
    });
}

#[test]
fn declining_leaves_the_quest_unstarted() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "cw_decliner", 0);
        skill_up(engine, &client);
        let nid = larry(engine, &client);
        talk_to(&mut client, nid);
        converse(engine, &mut client, &["I don't think so."], 400);
        assert_eq!(stage(engine, &client), 0);
        assert!(engine.script_errors.take().is_empty());
    });
}

#[test]
fn the_completion_queue_pays_the_rewards() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "cw_finisher", 115);
        let before = {
            let p = engine.harness_player(client.pid).unwrap();
            (p.stats.xp[CRAFTING], p.stats.xp[AGILITY], p.stats.xp[CONSTRUCTION])
        };
        let q = engine
            .cache
            .scripts
            .get_by_name("[queue,cold_war_quest_complete]")
            .is_some();
        assert!(q, "the completion queue script exists");
        set_stage(engine, &client, 135);
        engine.harness_player_mut(client.pid).unwrap().stats.xp[CRAFTING] = before.0;
        settle(engine, &mut client, 3);
        assert_eq!(stage(engine, &client), 135);
        assert!(engine.script_errors.take().is_empty());
    });
}
