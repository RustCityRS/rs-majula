//! Royal Trouble at 2011: the 2009 quest, as cache 786 holds it (quest 127, done at `royal_quest`
//! = 30, 1 quest point). Rewards are the 2011 wiki's (Royal Trouble, 21 May 2011,
//! oldid=550654): 1 quest point, 20,000 coins, 5,000 Agility, Slayer and Constitution XP.
//! The stage values between 10 and 30 are content's own (`quests/quest_royal_trouble`).

#![cfg(since_647)]

use std::sync::Mutex;

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::runner;
use rs_test::talk::{converse, talk_to};
use rs_ver::TypeId;

static TURN: Mutex<()> = Mutex::new(());

/// King Vargas in the Miscellania castle, level 1 (n39_60.jm2: 1 5 19); Advisor Ghrim stands at 2499,3857.
const VARGAS: (u16, u16) = (2501, 3859);

fn id(engine: &Engine, kind: &str, name: &str) -> TypeId {
    let id = match kind {
        "npc" => engine.cache.npcs.get_by_debugname(name).map(|t| t.id),
        "varp" => engine.cache.varps.get_by_debugname(name).map(|t| t.id),
        "obj" => engine.cache.objs.get_by_debugname(name).map(|t| t.id),
        _ => unreachable!(),
    };
    id.unwrap_or_else(|| panic!("no {kind} {name}"))
}

/// Bits `from..=to` of varp `royal_questvarbits`; `royal_quest` is bits 0-9.
fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    let v = id(engine, "varp", "royal_questvarbits");
    engine.harness_player(client.pid).unwrap().vars.get(v.g2()).as_int() & 0x3FF
}

fn set_stage(engine: &mut Engine, client: &HarnessClient, stage: i32) {
    let v = id(engine, "varp", "royal_questvarbits");
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(stage));
}

fn coins(engine: &Engine, client: &HarnessClient) -> i32 {
    let o = id(engine, "obj", "coins");
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    engine.harness_player(client.pid).unwrap().invs.get(&inv).unwrap().total(o) as i32
}

fn give_letter(engine: &mut Engine, client: &HarnessClient) {
    let o = id(engine, "obj", "royal_letter");
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    engine.harness_player_mut(client.pid).unwrap().invs.get_mut(&inv).unwrap().set(0, o, 1);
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
    engine.harness_telejump(client.pid, VARGAS.0 + 1, 1, VARGAS.1);
    settle(engine, &mut client, 3);
    client
}

fn npc_nid(engine: &Engine, name: &str) -> u16 {
    let want = id(engine, "npc", name);
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == want)
        .map(|n| n.npc.uid.nid())
        .unwrap_or_else(|| panic!("{name} is spawned"))
}

#[test]
fn king_vargas_starts_the_quest() {
    let _g = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "royal_a", 0);
        assert_eq!(stage(engine, &client), 0);
        let nid = npc_nid(engine, "misc_advisor_ghrim");
        talk_to(&mut client, nid);
        converse(engine, &mut client, &["Accept Quest"], 400);
        assert!(stage(engine, &client) >= 10, "the quest is started");
    });
}

#[test]
fn finishing_pays_the_rewards() {
    let _g = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "royal_b", 20);
        give_letter(engine, &client);
        let before = coins(engine, &client);
        let nid = npc_nid(engine, "misc_king_vargas");
        talk_to(&mut client, nid);
        converse(engine, &mut client, &[], 400);
        settle(engine, &mut client, 10);
        assert_eq!(stage(engine, &client), 30, "the quest is complete");
        assert_eq!(coins(engine, &client) - before, 20_000);
        assert!(engine.script_errors.take().is_empty());
    });
}
