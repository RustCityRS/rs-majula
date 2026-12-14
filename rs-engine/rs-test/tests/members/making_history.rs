//! Making History at 647 (`quests/quest_making_history`): part 1, the start and Jorral's hub;
//! part 2, Erin and the enchanted key.
//! Lines are the 2012-11 runescape.wiki transcript's (rs-majula-spec 647/quests/making_history.toml);
//! the varp layout is cache 786's (`makinghistory` 604: `makinghistory_prog` bits 0-2).

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::names::BACKPACK;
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
    let texts: Vec<String> = Vec::new();
    // The hub's menu is the first thing shown, so conversation reads from the first cycle.
    let more = converse(engine, client, choices, 400);
    assert!(more.unanswered.is_none(), "{:?}", more.unanswered);
    let mut t = Conversation::default();
    t.texts = texts;
    t.texts.extend(more.texts.iter().cloned());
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

// Part 2: Erin and the enchanted key.

/// `^making_history_trader_*`, in bits 3-5 of the varp.
const TRADER_KEY: i32 = 1;
const TRADER_CHEST: i32 = 2;
const TRADER_JOURNAL: i32 = 3;
const TRADER_DONE: i32 = 4;
/// The chest's tile (2011 wiki gives none; the current wiki's, flagged for Tyler).
const CHEST: (u16, u16) = (2442, 3139);

fn trader(engine: &Engine, client: &HarnessClient) -> i32 {
    (raw(engine, client) >> 3) & 7
}

fn obj_id(engine: &Engine, name: &str) -> TypeId {
    *engine
        .cache
        .objs
        .debugnames
        .get(name)
        .unwrap_or_else(|| panic!("no obj {name}"))
}

fn give(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str) {
    let o = obj_id(engine, name);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot, o, 1);
}

fn held(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let o = obj_id(engine, name);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap()
        .total(o) as i32
}

fn messages(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) -> Vec<String> {
    let mut out = Vec::new();
    for _ in 0..ticks {
        engine.cycle();
        out.extend(
            HarnessClient::game_messages(&client.packets())
                .into_iter()
                .map(|(_, t)| t),
        );
    }
    out
}

fn tele(engine: &mut Engine, client: &mut HarnessClient, x: u16, z: u16) {
    engine.harness_telejump(client.pid, x, 0, z);
    settle(engine, client, 3);
}

fn op_held1(engine: &Engine, client: &mut HarnessClient, name: &str, slot: u16) {
    client.if_button(1, BACKPACK, slot, obj_id(engine, name));
}

/// Walks beside Erin and talks to her; returns her nid.
fn talk_erin_start(engine: &mut Engine, client: &mut HarnessClient) -> u16 {
    let want = id(engine, "npc", "silver_merchant");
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
        .expect("Erin is spawned");
    engine.harness_telejump(client.pid, x, 0, z - 1);
    settle(engine, client, 2);
    client.packets();
    talk_to(client, nid);
    nid
}

fn talk_erin(engine: &mut Engine, client: &mut HarnessClient, choices: &[&str]) -> Conversation {
    talk_erin_start(engine, client);
    converse(engine, client, choices, 400)
}

#[test]
fn erin_lends_the_enchanted_key() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "mh_erin", true, STARTED);
        let t = talk_erin(engine, &mut client, &["Are you Erin?"]);
        says(
            &t,
            &[
                "That I am. What do you want? You realise I'm working here.",
                "That can only cause chaos!",
                "Why not, I can't use it anyway. Try feeling its change in temperature as you walk around.",
            ],
        );
        assert_eq!(trader(engine, &client), TRADER_KEY);
        assert_eq!(held(engine, &client, "makinghistory_key"), 1);
        no_errors(engine);
    });
}

#[test]
fn erin_will_not_talk_to_a_thief() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "mh_erin_thief", true, STARTED);
        // marketthief_silver: bit 4 of the marketthief varp (cache 786's varp 174).
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .vars
            .set(174, VarValue::Int(1 << 4));
        // Erin only calls out overhead: no dialogue opens, so there is nothing to converse with.
        let t = talk_erin_start(engine, &mut client);
        let _ = t;
        for _ in 0..6 {
            engine.cycle();
        }
        let texts: Vec<String> = settexts(&client.packets()).into_iter().map(|(_, x)| x).collect();
        assert!(
            !texts.iter().any(|x| x.contains("Silver! Silver!") || x.contains("That I am")),
            "{texts:?}"
        );
        assert_eq!(trader(engine, &client), 0);
        assert_eq!(held(engine, &client, "makinghistory_key"), 0);
        no_errors(engine);
    });
}

#[test]
fn the_key_feels_hotter_and_colder() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "mh_feel", true, STARTED | (TRADER_KEY << 3));
        give(engine, &client, 0, "makinghistory_key");
        let feel = |engine: &mut Engine, client: &mut HarnessClient, x: u16, z: u16| {
            tele(engine, client, x, z);
            op_held1(engine, client, "makinghistory_key", 0);
            messages(engine, client, 3)
        };
        let m = feel(engine, &mut client, CHEST.0 + 700, CHEST.1);
        assert!(m.iter().any(|s| s.contains("cold")), "{m:?}");
        let m = feel(engine, &mut client, CHEST.0 + 200, CHEST.1);
        assert!(m.iter().any(|s| s.contains("warm")), "{m:?}");
        assert!(m.iter().any(|s| s.contains("hotter")), "{m:?}");
        let m = feel(engine, &mut client, CHEST.0 + 20, CHEST.1);
        assert!(m.iter().any(|s| s.contains("burning hot")), "{m:?}");
        let m = feel(engine, &mut client, CHEST.0, CHEST.1);
        assert!(m.iter().any(|s| s.contains("steaming")), "{m:?}");
        let m = feel(engine, &mut client, CHEST.0 + 40, CHEST.1);
        assert!(m.iter().any(|s| s.contains("colder")), "{m:?}");
        no_errors(engine);
    });
}

#[test]
fn digging_finds_the_chest_and_the_key_opens_it() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "mh_dig", true, STARTED | (TRADER_KEY << 3));
        give(engine, &client, 0, "makinghistory_key");
        give(engine, &client, 1, "spade");
        // Away from the chest the spade finds nothing.
        tele(engine, &mut client, CHEST.0 + 10, CHEST.1);
        op_held1(engine, &mut client, "spade", 1);
        messages(engine, &mut client, 8);
        assert_eq!(held(engine, &client, "makinghistory_chest"), 0);
        tele(engine, &mut client, CHEST.0, CHEST.1);
        op_held1(engine, &mut client, "spade", 1);
        messages(engine, &mut client, 8);
        assert_eq!(held(engine, &client, "makinghistory_chest"), 1);
        assert_eq!(trader(engine, &client), TRADER_CHEST);
        // The key says so.
        op_held1(engine, &mut client, "makinghistory_key", 0);
        let m = messages(engine, &mut client, 3);
        assert!(m.iter().any(|s| s.contains("already found the chest")), "{m:?}");
        // The key used on the chest.
        let o = obj_id(engine, "makinghistory_chest");
        let k = obj_id(engine, "makinghistory_key");
        client.if_button_t(BACKPACK, 0, k, BACKPACK, 2, o);
        messages(engine, &mut client, 8);
        assert_eq!(held(engine, &client, "makinghistory_journal"), 1);
        assert_eq!(held(engine, &client, "makinghistory_chest"), 0);
        assert_eq!(held(engine, &client, "makinghistory_key"), 1, "the key is kept");
        assert_eq!(trader(engine, &client), TRADER_JOURNAL);
        op_held1(engine, &mut client, "makinghistory_key", 0);
        let m = messages(engine, &mut client, 3);
        assert!(m.iter().any(|s| s.contains("already found the journal")), "{m:?}");
        no_errors(engine);
    });
}

#[test]
fn the_journal_reads_and_jorral_takes_it() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "mh_journal", true, STARTED | (TRADER_JOURNAL << 3));
        give(engine, &client, 0, "makinghistory_journal");
        op_held1(engine, &mut client, "makinghistory_journal", 0);
        engine.cycle();
        let texts: Vec<String> = settexts(&client.packets()).into_iter().map(|(_, t)| t).collect();
        assert!(texts.iter().any(|t| t.contains("Bennath")), "{texts:?}");
        no_errors(engine);

        let mut client = login(engine, "mh_journal2", true, STARTED | (TRADER_JOURNAL << 3));
        give(engine, &client, 0, "makinghistory_journal");
        let t = talk_jorral(engine, &mut client, &[]);
        says(&t, &["Good work. Let's see what it says."]);
        assert_eq!(trader(engine, &client), TRADER_DONE);
        assert_eq!(held(engine, &client, "makinghistory_journal"), 0);
        no_errors(engine);

        let mut client = login(engine, "mh_journal3", true, STARTED | (TRADER_DONE << 3));
        give(engine, &client, 0, "makinghistory_key");
        op_held1(engine, &mut client, "makinghistory_key", 0);
        let m = messages(engine, &mut client, 3);
        assert!(m.iter().any(|s| s.contains("already delivered the journal")), "{m:?}");
        no_errors(engine);
    });
}
