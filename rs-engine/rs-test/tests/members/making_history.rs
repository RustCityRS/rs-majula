//! Making History at 647 (`quests/quest_making_history`): part 1, the start and Jorral's hub.
//! Lines are the 2012-11 runescape.wiki transcript's (rs-majula-spec 647/quests/making_history.toml);
//! the varp layout is cache 786's (`makinghistory` 604: `makinghistory_prog` bits 0-2).

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, settexts, talk_to};
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

/// `^making_history_started`.
const STARTED: i32 = 1;

fn id(engine: &Engine, kind: &str, name: &str) -> TypeId {
    let map = match kind {
        "npc" => &engine.cache.npcs.debugnames,
        "varp" => &engine.cache.varps.debugnames,
        _ => unreachable!(),
    };
    *map.get(name).unwrap_or_else(|| panic!("no {kind} {name}"))
}

fn raw(engine: &Engine, client: &HarnessClient) -> i32 {
    let v = id(engine, "varp", "makinghistory");
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int()
}

fn set_raw(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let v = id(engine, "varp", name);
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(value));
}

/// The progress varpbit, bits 0-2.
fn prog(engine: &Engine, client: &HarnessClient) -> i32 {
    raw(engine, client) & 7
}

fn settle(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) {
    for _ in 0..ticks {
        engine.cycle();
    }
    client.packets();
}

/// A fresh login with Restless Ghost and Priest in Peril done (or not) and the quest's varp at `raw`.
fn login(engine: &mut Engine, name: &str, prereqs: bool, raw: i32) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    if prereqs {
        set_raw(engine, &client, "haunted", 3);
        set_raw(engine, &client, "priestperil", 60);
    }
    set_raw(engine, &client, "makinghistory", raw);
    client
}

fn no_errors(engine: &mut Engine) {
    let errors = engine.script_errors.take();
    assert!(errors.is_empty(), "no script errors: {errors:?}");
}

/// Talks to Jorral, who stands at the outpost (cache 786's map n38_52: 2437,3347).
fn talk_jorral(engine: &mut Engine, client: &mut HarnessClient, choices: &[&str]) -> Conversation {
    let want = id(engine, "npc", "makinghistory_jorral");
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
    assert_eq!((x, z), (2437, 3347), "Jorral stands at the outpost");
    engine.harness_telejump(client.pid, x, 0, z - 1);
    settle(engine, client, 2);
    talk_to(client, nid);
    let mut texts: Vec<String> = Vec::new();
    for _ in 0..10 {
        engine.cycle();
        texts.extend(settexts(&client.packets()).into_iter().map(|(_, t)| t));
        if !texts.is_empty() {
            break;
        }
    }
    let more = converse(engine, client, choices, 400);
    assert!(more.unanswered.is_none(), "{:?}", more.unanswered);
    texts.extend(more.texts.iter().cloned());
    let mut t = Conversation::default();
    t.texts = texts;
    t.messages = more.messages;
    t
}

fn says(t: &Conversation, lines: &[&str]) {
    for line in lines {
        assert!(t.said(line), "transcript has {line:?}; got {:?}", t.texts);
    }
}

#[test]
fn jorral_starts_the_quest_and_names_the_three_helpers() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "mh_start", true, 0);
        let t = talk_jorral(
            engine,
            &mut client,
            &[
                "Tell me more.",
                "OK",
                "A trader in Ardougne",
                "A ghost in Port Phasmatys",
                "A warrior in Rellekka",
            ],
        );
        says(
            &t,
            &[
                "All is lost!",
                "Do you want to know more?",
                "If all goes well, I hope to be able to turn it into a museum",
                "Oh, thank you so much, you really are my saviour!",
                "There is a silver trader in East Ardougne called Erin",
                "It's Droalak.",
                "there is a warrior called Dron",
            ],
        );
        assert_eq!(prog(engine, &client), STARTED);
        no_errors(engine);
    });
}

#[test]
fn declining_leaves_the_quest_unstarted() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "mh_decline", true, 0);
        let t = talk_jorral(engine, &mut client, &["I don't care"]);
        says(&t, &["All is lost!", "Do you want to know more?"]);
        assert_eq!(prog(engine, &client), 0);
        no_errors(engine);
    });
}

#[test]
fn the_requirements_gate_the_offer() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "mh_noreq", false, 0);
        let t = talk_jorral(engine, &mut client, &["Tell me more."]);
        says(&t, &["All is lost!"]);
        assert!(!t.said("Do you want to know more?"), "{:?}", t.texts);
        assert_eq!(prog(engine, &client), 0);
        no_errors(engine);
    });
}

#[test]
fn jorral_hub_while_the_quest_runs() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "mh_hub", true, STARTED);
        let t = talk_jorral(engine, &mut client, &["What's the story so far?"]);
        says(&t, &["What do you mean? You've discovered nothing!"]);

        let mut client = login(engine, "mh_hub2", true, STARTED);
        let t = talk_jorral(
            engine,
            &mut client,
            &[
                "What do I need to do now?",
                "A trader in Ardougne",
                "A ghost in Port Phasmatys",
                "A warrior in Rellekka",
            ],
        );
        says(&t, &["There is a silver trader in East Ardougne called Erin"]);

        let mut client = login(engine, "mh_hub3", true, STARTED);
        let t = talk_jorral(engine, &mut client, &["Got to go"]);
        assert!(!t.said("You've discovered nothing"), "{:?}", t.texts);
        assert_eq!(prog(engine, &client), STARTED);
        no_errors(engine);
    });
}
