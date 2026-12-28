//! Royal Trouble at 2011: the 2009 quest, as cache 786 holds it (quest 127, done at `royal_quest`
//! = 30, 1 quest point). Rewards are the 2011 wiki's (Royal Trouble, 21 May 2011,
//! oldid=550654): 1 quest point, 20,000 coins, 5,000 Agility, Slayer and Constitution XP.
//! The 20,000 coins are Queen Sigrid's, at the crate hand-in (https://youtu.be/2IRkRYI1NdI).
//! The stage values between 10 and 30 are content's own (`quests/quest_royal_trouble`).

#![cfg(since_647)]

use std::sync::Mutex;

use rs_engine::Engine;
use rs_engine::counters::{self, COUNTERS};
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::runner;
use rs_test::talk::{converse, talk_to};
use rs_util::Nid;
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

fn give(engine: &mut Engine, client: &HarnessClient, slot: u16, obj: &str) {
    let o = id(engine, "obj", obj);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    engine.harness_player_mut(client.pid).unwrap().invs.get_mut(&inv).unwrap().set(slot.into(), o, 1);
}

fn held(engine: &Engine, client: &HarnessClient, obj: &str) -> i32 {
    let o = id(engine, "obj", obj);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    engine.harness_player(client.pid).unwrap().invs.get(&inv).unwrap().total(o) as i32
}

/// Varp `misc_quest`: Throne of Miscellania is done at 100.
fn set_throne(engine: &mut Engine, client: &HarnessClient, value: i32) {
    let v = id(engine, "varp", "misc_quest");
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

fn npc_nid(engine: &Engine, name: &str) -> Nid {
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

/// Talks to `npc` and answers its boxes with `choices`.
fn talk(engine: &mut Engine, client: &mut HarnessClient, npc: &str, choices: &[&str]) -> Vec<String> {
    let errors = counters::get(&COUNTERS.script_errors);
    let nid = npc_nid(engine, npc);
    talk_to(client, nid);
    let said = converse(engine, client, choices, 400).texts;
    settle(engine, client, 10);
    assert_eq!(counters::get(&COUNTERS.script_errors), errors, "{npc}");
    said
}

fn heard(said: &[String], line: &str) -> bool {
    // Chat boxes wrap long lines with their own breaks.
    said.join(" ").replace("<br>", " ").contains(line)
}

#[test]
fn advisor_ghrim_starts_the_quest() {
    let _g = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "royal_a", 0);
        let choices = ["Has anything been happening", "Very well, I'll sort it out."];
        talk(engine, &mut client, "misc_advisor_ghrim", &choices);
        assert_eq!(stage(engine, &client), 0, "Throne of Miscellania is needed");
        set_throne(engine, &client, 100);
        let said = talk(engine, &mut client, "misc_advisor_ghrim", &choices);
        assert!(heard(&said, "Interesting that you should ask that"), "{said:?}");
        assert_eq!(stage(engine, &client), 10, "the quest is started");
    });
}

#[test]
fn king_vargas_asks_for_an_investigation() {
    let _g = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "royal_d", 10);
        let said = talk(engine, &mut client, "misc_king_vargas", &["Right away"]);
        assert!(heard(&said, "You'll have to excuse me"), "{said:?}");
        assert!(heard(&said, "capable hands"), "{said:?}");
        assert_eq!(stage(engine, &client), 10);
    });
}

#[test]
fn queen_sigrid_pays_then_king_vargas_finishes() {
    let _g = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "royal_b", 10);
        give(engine, &client, 0, "royal_box");
        // Queen Sigrid in Etceteria (n40_60.jm2: 1 52 37).
        engine.harness_telejump(client.pid, 2612, 1, 3877);
        settle(engine, &mut client, 3);
        let said = talk(engine, &mut client, "misc_queen_sigrid", &[]);
        assert!(heard(&said, "give my letter to Vargas"), "{said:?}");
        assert_eq!(stage(engine, &client), 20);
        assert_eq!(held(engine, &client, "coins"), 20_000);
        assert_eq!(held(engine, &client, "royal_letter"), 1);
        assert_eq!(held(engine, &client, "royal_box"), 0);
        assert_eq!(held(engine, &client, "royal_box_afterquest"), 1);

        engine.harness_telejump(client.pid, VARGAS.0 + 1, 1, VARGAS.1);
        settle(engine, &mut client, 3);
        talk(engine, &mut client, "misc_king_vargas", &[]);
        assert_eq!(stage(engine, &client), 30, "the quest is complete");
        assert_eq!(held(engine, &client, "royal_letter"), 0);
        assert_eq!(held(engine, &client, "coins"), 20_000, "Vargas pays none");
    });
}
