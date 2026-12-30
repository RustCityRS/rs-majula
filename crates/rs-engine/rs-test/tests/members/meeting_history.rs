//! Meeting History at 647 (`quests/quest_meeting_history`): part 1, the start and the quest list.
//! Lines are the 2016-04 and 2021 Wayback captures of the RuneScape Wiki quick guide transcript
//! (rs-majula-spec 647/quests/meeting_history.toml); progress is `hist_prog`, bits 0-4 of
//! `hist_main` (cache quest 142).

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::names::com;
use rs_test::talk::{Conversation, converse, settexts, talk_to};
use rs_test::{runner, world};
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

/// `^meeting_history_started`.
const STARTED: i32 = 5;

const ASK: &str = "Is there anything else";
const YES: &str = "I'm sure I'll enjoy";

fn varp(engine: &Engine, name: &str) -> TypeId {
    *engine
        .cache
        .varps
        .debugnames
        .get(name)
        .unwrap_or_else(|| panic!("no varp {name}"))
}

fn set_raw(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let v = varp(engine, name);
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(value));
}

fn prog(engine: &Engine, client: &HarnessClient) -> i32 {
    let v = varp(engine, "hist_main");
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int()
        & 31
}

fn settle(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) {
    for _ in 0..ticks {
        engine.tick();
    }
    client.packets();
}

/// A fresh login with Making History done, and Druidic Ritual done or not.
fn login(engine: &mut Engine, name: &str, druid: bool) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    // The Restless Ghost, Priest in Peril, Making History.
    set_raw(engine, &client, "prieststart", 5);
    set_raw(engine, &client, "priestperil", 60);
    set_raw(engine, &client, "makinghistory", 4);
    if druid {
        set_raw(engine, &client, "druidquest", 4);
    }
    client
}

fn no_errors(engine: &mut Engine) {
    let errors = engine.script_errors.take();
    assert!(errors.is_empty(), "no script errors: {errors:?}");
}

fn talk_jorral(engine: &mut Engine, client: &mut HarnessClient, choices: &[&str]) -> Conversation {
    let want = *engine
        .cache
        .npcs
        .debugnames
        .get("makinghistory_jorral")
        .expect("npc");
    let (nid, x, z) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .filter(|n| n.npc.uid.id() == want)
        .map(|n| {
            let c = n.npc.pathing.coord;
            (n.npc.uid.nid(), c.x(), c.z())
        })
        .next()
        .expect("Jorral is spawned");
    engine.harness_telejump(client.pid, x, 0, z - 1);
    settle(engine, client, 2);
    world::meet(engine, client.pid, nid);
    talk_to(client, nid);
    let more = converse(engine, client, choices, 400);
    assert!(more.unanswered.is_none(), "{:?}", more.unanswered);
    more
}

fn says(t: &Conversation, lines: &[&str]) {
    for line in lines {
        assert!(t.said(line), "transcript has {line:?}; got {:?}", t.texts);
    }
}

fn obj_id(engine: &Engine, name: &str) -> TypeId {
    *engine
        .cache
        .objs
        .debugnames
        .get(name)
        .unwrap_or_else(|| panic!("no obj {name}"))
}

fn give(engine: &mut Engine, client: &HarnessClient, inv: &str, slot: u16, name: &str) {
    let o = obj_id(engine, name);
    let inv = engine.cache.invs.get_by_debugname(inv).unwrap().id;
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot, o, 1);
}

fn clear(engine: &mut Engine, client: &HarnessClient, slot: u16) {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .delete_slot(slot);
}

fn total(engine: &Engine, client: &HarnessClient, inv: &str, name: &str) -> i32 {
    let o = obj_id(engine, name);
    let inv = engine.cache.invs.get_by_debugname(inv).unwrap().id;
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .map_or(0, |i| i.total(o) as i32)
}

fn held(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    total(engine, client, "inv", name)
}

fn journal(engine: &mut Engine, client: &mut HarnessClient) -> String {
    client.if_button(1, com("questlist_v4:quests"), 141, TypeId::NULL);
    let mut texts = Vec::new();
    for _ in 0..3 {
        engine.tick();
        texts.extend(settexts(&client.packets()).into_iter().map(|(_, t)| t));
    }
    engine.harness_close_modal(client.pid);
    texts.join(" ")
}

#[test]
fn meeting_history_needs_druidic_ritual() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "hist_noreq", false);
        let t = talk_jorral(engine, &mut client, &[]);
        says(&t, &["How's the outpost?", "It's perfectly good."]);
        assert!(!t.said(ASK), "{:?}", t.texts);
        assert_eq!(prog(engine, &client), 0);
        no_errors(engine);
    });
}

#[test]
fn meeting_history_starts_at_jorral() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "hist_start", true);
        give(engine, &client, "inv", 0, "makinghistory_key");
        let t = talk_jorral(engine, &mut client, &[ASK, YES]);
        says(
            &t,
            &[
                "Is there anything else I can help you with?",
                "papers that talk of an enchanted key",
                "Which gets hotter and colder?",
                "Why, yes! How'd you know?",
                "the key and I go way back",
                "They may be a load of nonsense.",
                "Here's a copy of the important notes.",
            ],
        );
        assert_eq!(prog(engine, &client), STARTED);
        assert_eq!(held(engine, &client, "hist_keynotes"), 1);
        assert_eq!(held(engine, &client, "hist_key_new"), 1);
        assert_eq!(held(engine, &client, "makinghistory_key"), 0, "the old key");
        let text = journal(engine, &mut client);
        assert!(text.contains("Meeting History"), "{text}");
        no_errors(engine);
    });
}

#[test]
fn meeting_history_declined_stays_unstarted() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "hist_decline", true);
        let t = talk_jorral(engine, &mut client, &[ASK, "Actually, I've had my fill"]);
        says(&t, &["That's disappointing."]);
        assert_eq!(prog(engine, &client), 0);
        assert_eq!(held(engine, &client, "hist_keynotes"), 0);
        no_errors(engine);

        let t = talk_jorral(engine, &mut client, &["How's the outpost?"]);
        says(&t, &["It's perfectly good."]);
        no_errors(engine);
    });
}

#[test]
fn meeting_history_speak_again_replaces_lost_items() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "hist_again", true);
        set_raw(engine, &client, "hist_main", STARTED);
        let t = talk_jorral(engine, &mut client, &[]);
        says(
            &t,
            &[
                "I lost the notes you gave me",
                "Please don't make me write them out again.",
            ],
        );
        assert_eq!(held(engine, &client, "hist_keynotes"), 1);
        assert_eq!(held(engine, &client, "hist_key_new"), 1);

        let t = talk_jorral(engine, &mut client, &[]);
        says(
            &t,
            &[
                "Anything to report?",
                "I want to investigate further",
                "I look forward to it.",
            ],
        );
        assert_eq!(held(engine, &client, "hist_keynotes"), 1);
        assert_eq!(held(engine, &client, "hist_key_new"), 1);
        no_errors(engine);
    });
}

#[test]
fn meeting_history_full_backpack_keeps_items_for_later() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "hist_full", true);
        for slot in 0..28 {
            give(engine, &client, "inv", slot, "bronze_dagger");
        }
        talk_jorral(engine, &mut client, &[ASK, YES]);
        assert_eq!(prog(engine, &client), STARTED);
        assert_eq!(held(engine, &client, "hist_keynotes"), 0);
        assert_eq!(held(engine, &client, "hist_key_new"), 0);

        clear(engine, &client, 0);
        clear(engine, &client, 1);
        talk_jorral(engine, &mut client, &[]);
        assert_eq!(held(engine, &client, "hist_keynotes"), 1);
        assert_eq!(held(engine, &client, "hist_key_new"), 1);
        no_errors(engine);
    });
}
