//! Making History at 647 (`quests/quest_making_history`): part 1, the start and Jorral's hub;
//! part 2, Erin and the enchanted key; part 3, Droalak and Melina in Port Phasmatys.
//! Lines are the 2012-11 runescape.wiki transcript's (rs-majula-spec 647/quests/making_history.toml);
//! the varp layout is cache 786's (`makinghistory` 604: `makinghistory_prog` bits 0-2).

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::names::{BACKPACK, com};
use rs_test::{runner, server};
use rs_test::talk::{Conversation, converse, converse_to, settexts, talk_to};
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
        engine.tick();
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
        // The Restless Ghost.
        set_raw(engine, &client, "prieststart", 5);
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
    // The hub's menu is the first thing shown, so conversation reads from the first cycle.
    let more = converse(engine, client, choices, 400);
    assert!(more.unanswered.is_none(), "{:?}", more.unanswered);
    more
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
                "Ok, I'll",
                "A trader in Ardougne",
                "Got to go",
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
        let t = talk_jorral(engine, &mut client, &["What's the story so far?", "Got to go"]);
        says(&t, &["What do you mean? You've discovered nothing!"]);

        let mut client = login(engine, "mh_hub2", true, STARTED);
        let t = talk_jorral(
            engine,
            &mut client,
            &[
                "What do I need to do now?",
                "A ghost in Port Phasmatys",
                "Got to go",
            ],
        );
        says(&t, &["It's Droalak."]);

        let mut client = login(engine, "mh_hub4", true, STARTED);
        let t = talk_jorral(
            engine,
            &mut client,
            &[
                "What do I need to do now?",
                "A warrior in Rellekka",
                "Got to go",
            ],
        );
        says(&t, &["in Rellekka is a warrior called Dron"]);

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
        engine.tick();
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
fn talk_erin_start(engine: &mut Engine, client: &mut HarnessClient) -> rs_util::Nid {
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
        let t = talk_erin(engine, &mut client, &["Ask about the outpost."]);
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
            engine.tick();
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
        assert!(m.iter().any(|s| s.contains("warmer than last time")), "{m:?}");
        let m = feel(engine, &mut client, CHEST.0 + 20, CHEST.1);
        assert!(m.iter().any(|s| s.contains("burning hot")), "{m:?}");
        let m = feel(engine, &mut client, CHEST.0, CHEST.1);
        assert!(m.iter().any(|s| s.contains("It must be right below your feet.")), "{m:?}");
        let m = feel(engine, &mut client, CHEST.0 + 40, CHEST.1);
        assert!(m.iter().any(|s| s.contains("colder than last time")), "{m:?}");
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
        assert!(m.iter().any(|s| s.contains("already have the chest")), "{m:?}");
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
        assert!(m.iter().any(|s| s.contains("already have the journal")), "{m:?}");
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
        engine.tick();
        let texts: Vec<String> = settexts(&client.packets()).into_iter().map(|(_, t)| t).collect();
        assert!(texts.iter().any(|t| t.contains("Bennath")), "{texts:?}");
        no_errors(engine);

        let mut client = login(engine, "mh_journal2", true, STARTED | (TRADER_JOURNAL << 3));
        give(engine, &client, 0, "makinghistory_journal");
        let t = talk_jorral(engine, &mut client, &["Got to go"]);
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

// Part 3: Droalak and Melina (Port Phasmatys).

/// `^making_history_ghost_*`: varp bits 9-12.
const GHOST_SPOKEN: i32 = 1;
const GHOST_AMULET: i32 = 2;
const GHOST_SCROLL: i32 = 3;

fn ghost(engine: &Engine, client: &HarnessClient) -> i32 {
    (raw(engine, client) >> 9) & 15
}

/// `makinghistory_melina_pres` (bit 13): set once she has faded.
fn melina_gone(engine: &Engine, client: &HarnessClient) -> bool {
    (raw(engine, client) >> 13) & 1 == 1
}

fn wear_ghostspeak(engine: &mut Engine, client: &HarnessClient) {
    let o = obj_id(engine, "amulet_of_ghostspeak");
    let worn = engine.cache.invs.get_by_debugname("worn").unwrap().id;
    // The amulet's slot: wearpos front is 2.
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&worn)
        .unwrap()
        .set(2, o, 1);
}

/// Walks beside the named ghost (cache 786's map n57_54) and talks to it.
fn talk_ghost(engine: &mut Engine, client: &mut HarnessClient, npc: &str, choices: &[&str]) -> Conversation {
    let want = id(engine, "npc", npc);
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
        .unwrap_or_else(|| panic!("{npc} is spawned"));
    engine.harness_telejump(client.pid, x, 0, z - 1);
    settle(engine, client, 2);
    client.packets();
    talk_to(client, nid);
    converse(engine, client, choices, 400)
}

#[test]
fn droalak_asks_for_a_strung_sapphire_amulet() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "mh_droalak", true, STARTED);
        wear_ghostspeak(engine, &client);
        let t = talk_ghost(engine, &mut client, "makinghistory_droalak_multi", &[]);
        says(
            &t,
            &[
                "Wow. I haven't spoken to the living for... for... I don't remember how long.",
                "I do have a scroll which might interest you that describes the timeline of the outpost.",
                "OK, well perhaps you could give her a strung sapphire amulet, because this is what I gave her the day I left. Her name is Melina by the way.",
            ],
        );
        assert_eq!(ghost(engine, &client), GHOST_SPOKEN);
        no_errors(engine);
    });
}

#[test]
fn droalak_is_a_mumble_without_the_amulet_worn() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "mh_droalak_mute", true, STARTED);
        let t = talk_ghost(engine, &mut client, "makinghistory_droalak_multi", &[]);
        says(&t, &["wooo wooo"]);
        assert_eq!(ghost(engine, &client), 0);
        no_errors(engine);
    });
}

#[test]
fn melina_takes_the_amulet_and_fades() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "mh_melina", true, STARTED | (GHOST_SPOKEN << 9));
        wear_ghostspeak(engine, &client);
        give(engine, &client, 0, "strung_sapphire_amulet");
        let t = talk_ghost(engine, &mut client, "makinghistory_melina_multi", &[]);
        says(
            &t,
            &[
                "That I am. What's it to you?",
                "A sapphire amulet! He remembers! It's just like the one he gave me before he left.",
                "At last I feel complete. Farewell.",
            ],
        );
        assert_eq!(ghost(engine, &client), GHOST_AMULET);
        assert!(melina_gone(engine, &client), "Melina has faded");
        assert_eq!(held(engine, &client, "strung_sapphire_amulet"), 0);
        no_errors(engine);
    });
}

#[test]
fn droalak_gives_the_scroll() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "mh_scroll", true, STARTED | (GHOST_AMULET << 9) | (1 << 13));
        wear_ghostspeak(engine, &client);
        let t = talk_ghost(engine, &mut client, "makinghistory_droalak_multi", &[]);
        says(
            &t,
            &[
                "Excellent! I am so glad she believes me. I can finally rest in peace.",
                "Of course. Let me know if it was of any use and then I can be forever free.",
            ],
        );
        assert_eq!(ghost(engine, &client), GHOST_SCROLL);
        assert_eq!(held(engine, &client, "makinghistory_scroll1"), 1);
        no_errors(engine);
    });
}

// Part 4: Dron and Blanin (Rellekka).

/// `^making_history_warr_*`: varp bits 6-8.
const WARR_BLANIN: i32 = 1;
const WARR_FACTS: i32 = 2;
const WARR_STORY: i32 = 3;

fn warr(engine: &Engine, client: &HarnessClient) -> i32 {
    (raw(engine, client) >> 6) & 7
}

#[test]
fn dron_sends_the_player_to_blanin() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "mh_dron_none", true, STARTED);
        let t = talk_ghost(engine, &mut client, "makinghistory_dron", &[]);
        says(&t, &["Look, I don't have time for weaklings, if you want conversation, talk to my brother Blanin!"]);
        assert_eq!(warr(engine, &client), WARR_BLANIN);
        no_errors(engine);
    });
}

#[test]
fn blanin_gives_the_facts_and_repeats_them() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "mh_blanin", true, STARTED | (WARR_BLANIN << 6));
        let t = talk_ghost(engine, &mut client, "makinghistory_blanin", &[]);
        says(
            &t,
            &[
                "That I am. Why? Has he killed one of your family?",
                "his, erm... pet cat is called Fluffy.",
                "Dron won't talk to anyone unless they know him well - he's a secretive guy.",
            ],
        );
        assert_eq!(warr(engine, &client), WARR_FACTS);
        let t = talk_ghost(engine, &mut client, "makinghistory_blanin", &[]);
        says(&t, &["Making progress?", "Just remember those points when you speak to Dron."]);
        assert_eq!(warr(engine, &client), WARR_FACTS);
        no_errors(engine);
    });
}

#[test]
fn the_right_answers_get_dron_to_tell_the_story() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "mh_dron_quiz", true, STARTED | (WARR_FACTS << 6));
        let t = talk_ghost(
            engine,
            &mut client,
            "makinghistory_dron",
            &[
                "I'm after important answers.",
                "Why, you're the famous warrior Dron!",
                "An iron mace.",
                "Breakfast.",
                "Lunch.",
                "Bunnies.",
                "Red.",
                "36.",
                "8.",
                "Fifth and Fourth",
                "Northeast side of town",
                "Blanin.",
                "Fluffy.",
                "12, but what does that have to do with anything?",
            ],
        );
        says(
            &t,
            &[
                "Everything! Besides, it's 13!",
                "Very well, you seem to know me quite well, I'll answer your questions best I can.",
                "They both then decided to unite under Guthix.",
                "BE GONE!",
            ],
        );
        assert_eq!(warr(engine, &client), WARR_STORY);
        no_errors(engine);
    });
}

#[test]
fn a_wrong_answer_ends_the_talk() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "mh_dron_wrong", true, STARTED | (WARR_FACTS << 6));
        let t = talk_ghost(
            engine,
            &mut client,
            "makinghistory_dron",
            &[
                "I'm after important answers.",
                "Why, you're the famous warrior Dron!",
                "An iron axe.",
            ],
        );
        assert!(
            ["Don't waste my time!", "Leave me alone!", "Wrong, wrong, wrong", "You know nothing"].iter().any(|l| t.said(l)),
            "{:?}",
            t.texts
        );
        assert!(!t.said("What do I usually eat for tea?"));
        assert_eq!(warr(engine, &client), WARR_FACTS);
        no_errors(engine);
    });
}

#[test]
fn dron_and_blanin_after_the_story() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "mh_dron_after", true, STARTED | (WARR_STORY << 6));
        let t = talk_ghost(engine, &mut client, "makinghistory_dron", &[]);
        says(&t, &["You have your answers, now go away!"]);
        let t = talk_ghost(engine, &mut client, "makinghistory_blanin", &[]);
        says(&t, &["That's one less thing to worry about.", "Glad I could help."]);
        assert_eq!(warr(engine, &client), WARR_STORY);
        no_errors(engine);
    });
}

// Part 5: Jorral's hand-ins and the letter.

const TRADER_LETTER: i32 = 5;
const WARR_DONE: i32 = 4;
const GHOST_DONE: i32 = 4;

#[test]
fn jorral_takes_the_scroll_and_tells_the_story_so_far() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "mh_scrollin", true, STARTED | (TRADER_DONE << 3) | (GHOST_SCROLL << 9));
        give(engine, &client, 0, "makinghistory_scroll1");
        let t = talk_jorral(engine, &mut client, &["What's the story so far?", "Got to go"]);
        says(
            &t,
            &[
                "I have been in contact with the ghost you suggested, and I've recovered this:",
                "So there was a great battle at the outpost.",
                "This must be the time of 'The Dreadful Years of Tragedy'",
            ],
        );
        assert!(t.messages.iter().any(|m| m.contains("Jorral skims over the contents of the scroll.")), "{:?}", t.messages);
        assert_eq!(ghost(engine, &client), GHOST_DONE);
        assert_eq!(held(engine, &client, "makinghistory_scroll1"), 0);
        no_errors(engine);

        let mut client = login(engine, "mh_story0", true, STARTED);
        let t = talk_jorral(engine, &mut client, &["What's the story so far?", "Got to go"]);
        says(&t, &["What do you mean? You've discovered nothing!"]);
        let mut client = login(engine, "mh_story1", true, STARTED | (TRADER_DONE << 3));
        let t = talk_jorral(engine, &mut client, &["What's the story so far?", "Got to go"]);
        says(&t, &["From the journal you received detailing the experiences of a follower of Zamorak"]);
        let mut client = login(engine, "mh_story2", true, STARTED | (TRADER_DONE << 3) | (WARR_DONE << 6));
        let t = talk_jorral(engine, &mut client, &["What's the story so far?", "Got to go"]);
        says(&t, &["settled their differences and decided to worship Guthix."]);
        no_errors(engine);
    });
}

#[test]
fn the_last_piece_gets_the_letter() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let raw = STARTED | (TRADER_DONE << 3) | (WARR_STORY << 6) | (GHOST_DONE << 9);
        let mut client = login(engine, "mh_letter", true, raw);
        let t = talk_jorral(engine, &mut client, &[]);
        says(
            &t,
            &[
                "I've talked to the warrior.",
                "Well done, that's another piece of the puzzle.",
                "It all makes sense now, I never realised there was quite so much history to this place",
                "Then I suppose you want ME to deliver it to the king?",
                "You've got that right!",
            ],
        );
        assert_eq!(warr(engine, &client), WARR_DONE);
        assert_eq!(trader(engine, &client), TRADER_LETTER);
        assert_eq!(held(engine, &client, "makinghistory_letter1"), 1);
        assert_eq!(prog(engine, &client), STARTED);
        no_errors(engine);
    });
}

#[test]
fn jorral_with_the_letter_lost_or_held() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let raw = STARTED | (TRADER_LETTER << 3) | (WARR_DONE << 6) | (GHOST_DONE << 9);
        let mut client = login(engine, "mh_letter_held", true, raw);
        give(engine, &client, 0, "makinghistory_letter1");
        let t = talk_jorral(engine, &mut client, &[]);
        says(&t, &["Have you taken that letter to King Lathas in Ardougne yet?", "Any time soon would be great."]);
        assert_eq!(held(engine, &client, "makinghistory_letter1"), 1);

        let mut client = login(engine, "mh_letter_lost", true, raw);
        let t = talk_jorral(engine, &mut client, &[]);
        says(&t, &["Don't suppose you could give me the letter again?", "Ok. Just don't lose it again"]);
        assert_eq!(held(engine, &client, "makinghistory_letter1"), 1);

        let mut client = login(engine, "mh_letter_full", true, raw);
        for slot in 0..28 {
            give(engine, &client, slot, "bronze_dagger");
        }
        let t = talk_jorral(engine, &mut client, &[]);
        says(&t, &["Well I would give you the letter if you had space to carry it."]);
        assert_eq!(held(engine, &client, "makinghistory_letter1"), 0);
        no_errors(engine);
    });
}

// Part 6: King Lathas, the delivery and the end.

const TRADER_REPLY: i32 = 6;
const COMPLETE: i32 = 4;
const CRAFTING: usize = 12;
const PRAYER: usize = 5;

fn xp(engine: &Engine, client: &HarnessClient, skill: usize) -> i32 {
    engine.harness_player(client.pid).unwrap().stats.xp[skill]
}

fn varp_qp(engine: &Engine, client: &HarnessClient) -> i32 {
    let v = id(engine, "varp", "qp");
    engine.harness_player(client.pid).unwrap().vars.get(v.g2()).as_int()
}

fn coins_held(engine: &Engine, client: &HarnessClient) -> i32 {
    held(engine, client, "coins")
}

/// Talks to King Lathas (the first one spawned).
fn talk_lathas(engine: &mut Engine, client: &mut HarnessClient, choices: &[&str]) -> Conversation {
    let want = id(engine, "npc", "king_lathas");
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
        .expect("King Lathas is spawned");
    // The king stands on the castle's first floor (map n40_51, level 1).
    engine.harness_telejump(client.pid, x, 1, z - 1);
    settle(engine, client, 2);
    talk_to(client, nid);
    let more = converse(engine, client, choices, 400);
    assert!(more.unanswered.is_none(), "{:?}", more.unanswered);
    more
}

#[test]
fn king_lathas_reads_the_letter_and_replies() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let raw = STARTED | (TRADER_LETTER << 3) | (WARR_DONE << 6) | (GHOST_DONE << 9);
        let mut client = login(engine, "mh_lathas", true, raw);
        give(engine, &client, 0, "makinghistory_letter1");
        let t = talk_lathas(engine, &mut client, &["Jorral and the outpost"]);
        says(
            &t,
            &[
                "Excuse me. I have been asked to hand you this from Jorral at the outpost.",
                "makes for a convincing case.",
                "Take this letter back to him with my kind regards.",
            ],
        );
        // youtube.com/watch?v=aki67Pfh42A 4:55-4:59.
        assert!(t.messages.iter().any(|m| m == "The King reads the letter."), "{:?}", t.messages);
        assert_eq!(trader(engine, &client), TRADER_REPLY);
        assert_eq!(held(engine, &client, "makinghistory_letter1"), 0);
        assert_eq!(held(engine, &client, "makinghistory_letter2"), 1);

        // Waiting.
        let t = talk_lathas(engine, &mut client, &["Jorral and the outpost"]);
        says(&t, &["Have you taken that letter to Jorral yet?", "I'm working on it!"]);

        // Letter lost: missing, then another.
        let mut client = login(engine, "mh_lathas_lost", true, STARTED | (TRADER_REPLY << 3) | (WARR_DONE << 6) | (GHOST_DONE << 9));
        let t = talk_lathas(engine, &mut client, &["Jorral and the outpost"]);
        says(&t, &["Excuse me sire, but I seem to have lost that letter you gave me.", "Very well, take another."]);
        assert_eq!(held(engine, &client, "makinghistory_letter2"), 1);

        // Jorral's letter missing at the first visit.
        let mut client = login(engine, "mh_lathas_none", true, raw);
        let t = talk_lathas(engine, &mut client, &["Jorral and the outpost"]);
        says(&t, &["Ooops, I had a letter, but I don't have it with me - be right back!"]);
        assert_eq!(trader(engine, &client), TRADER_LETTER);
        no_errors(engine);
    });
}

#[test]
fn jorral_takes_the_kings_letter_and_the_quest_ends() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let raw = STARTED | (TRADER_REPLY << 3) | (WARR_DONE << 6) | (GHOST_DONE << 9);
        // Without the letter: sent back.
        let mut client = login(engine, "mh_deliver_lost", true, raw);
        let t = talk_jorral(engine, &mut client, &[]);
        says(&t, &["But I seem to have lost it.", "Perhaps he will give you another one."]);
        assert_eq!(prog(engine, &client), STARTED);

        let mut client = login(engine, "mh_deliver", true, raw);
        give(engine, &client, 0, "makinghistory_letter2");
        let (qp, crafting, prayer) = (varp_qp(engine, &client), xp(engine, &client, CRAFTING), xp(engine, &client, PRAYER));
        let t = talk_jorral(engine, &mut client, &[]);
        says(
            &t,
            &[
                "I've been to see the king and he gave me this letter.",
                "You've saved the outpost!",
                "Take a look at the artefacts in the new museum room.",
            ],
        );
        settle(engine, &mut client, 6);
        assert_eq!(prog(engine, &client), COMPLETE);
        assert_eq!(held(engine, &client, "makinghistory_letter2"), 0);
        assert_eq!(coins_held(engine, &client), 750);
        // The count is made afresh (the harness prerequisites add their own points first).
        assert!(varp_qp(engine, &client) - qp >= 3, "the quest points include the 3");
        assert_eq!(xp(engine, &client, CRAFTING) - crafting, 10000, "1000 Crafting xp");
        assert_eq!(xp(engine, &client, PRAYER) - prayer, 10000, "1000 Prayer xp");
        no_errors(engine);
    });
}

// Part 7: after the quest, and the museum (cache 786's map n38_52).

/// `makinghistory_droalak_pres` (bit 14) and `makinghistory_objloc` (bit 20).
const DROALAK_PRES: i32 = 1 << 14;
const OBJLOC: i32 = 1 << 20;

/// Studies a museum loc from the tile north of it and answers what it asks.
fn study(engine: &mut Engine, client: &mut HarnessClient, loc: &str, at: (u16, u8, u16), from: u16, choices: &[&str]) -> Conversation {
    let want = engine
        .cache
        .locs
        .get_by_debugname(loc)
        .unwrap_or_else(|| panic!("no loc {loc}"))
        .id;
    let (x, level, z) = at;
    engine.harness_telejump(client.pid, x, level, from);
    settle(engine, client, 3);
    client.op_loc(1, x, z, want);
    converse(engine, client, choices, 100)
}

#[test]
fn delivery_puts_the_displays_up() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let start = STARTED | (TRADER_REPLY << 3) | (WARR_DONE << 6) | (GHOST_DONE << 9);
        let mut client = login(engine, "mh_displays", true, start);
        give(engine, &client, 0, "makinghistory_letter2");
        talk_jorral(engine, &mut client, &[]);
        settle(engine, &mut client, 6);
        assert_eq!(raw(engine, &client) & OBJLOC, OBJLOC, "the displays are up");
        no_errors(engine);
        // A fresh login: the one who delivered still has the reward boxes to click away.
        let mut client = login(engine, "mh_after", true, COMPLETE | OBJLOC);
        let t = talk_jorral(engine, &mut client, &[]);
        says(&t, &["How's the outpost?", "Feel free to browse the room next door!"]);
        no_errors(engine);
    });
}

#[test]
fn droalak_hears_how_it_went_and_fades() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "mh_rest", true, COMPLETE | OBJLOC);
        wear_ghostspeak(engine, &client);
        let t = talk_ghost(engine, &mut client, "makinghistory_droalak_multi", &[]);
        says(
            &t,
            &[
                "I have delivered the scroll; you can rest in peace now.",
                "Thanks for telling me! I've been waiting for ages!",
                "Bye!",
            ],
        );
        assert_eq!(raw(engine, &client) & DROALAK_PRES, DROALAK_PRES, "Droalak has faded");
        no_errors(engine);
    });
}

#[test]
fn the_museum_can_be_studied() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "mh_museum", true, COMPLETE | OBJLOC);
        let bookcase = (2434, 0, 3344);
        for (book, line) in [
            ("The History of the Outpost.", "Approximately 140"),
            ("The Times of Lathas.", "You pick up a new looking book"),
            ("The Mysterious Adventurer.", "Word is spreading"),
        ] {
            let t = study(engine, &mut client, "makinghistory_bookcase_multiloc", bookcase, 3345, &[book]);
            says(&t, &[line]);
            if book == "The Mysterious Adventurer." {
                // youtube.com/watch?v=Zx3kY_imHmk 15:12: "'Book Of Cogs', He has talked".
                says(&t, &["', He has talked"]);
            }
        }
        for (loc, at, from, line) in [
            ("makinghistory_shield_display_multiloc", (2437, 0, 3344), 3345, "a giant shield"),
            ("makinghistory_large_display1_multiloc", (2435, 0, 3343), 3344, "The helm worn by Wally"),
            // A wall runs along this case's north side.
            ("makinghistory_large_display2_multiloc", (2434, 1, 3349), 3348, "flag of Saradomin"),
        ] {
            let t = study(engine, &mut client, loc, at, from, &[]);
            says(&t, &[line]);
        }
        no_errors(engine);
    });
}

/// View on the quest list's row 71: every line of the journal's four scroll boxes.
fn journal(engine: &mut Engine, client: &mut HarnessClient) -> String {
    client.if_button(1, com("questlist_v4:quests"), 71, TypeId::NULL);
    let mut texts = Vec::new();
    for _ in 0..3 {
        engine.tick();
        texts.extend(settexts(&client.packets()).into_iter().map(|(_, t)| t));
    }
    engine.harness_close_modal(client.pid);
    texts.join(" ")
}

/// The journal shows the recorded lines, and only its title for a state no recording shows.
#[test]
fn the_journal_shows_only_recorded_lines() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "mh_qj_none", true, 0);
        let text = journal(engine, &mut client);
        assert!(text.contains("Making History") && !text.contains("Jorral"), "{text}");
        let raw = STARTED | (TRADER_CHEST << 3) | (WARR_STORY << 6) | (GHOST_AMULET << 9);
        let mut client = login(engine, "mh_qj_late", true, raw);
        let text = journal(engine, &mut client);
        for line in [
            "I must take the chest's contents to Jorral",
            "I must go tell Droalak my progress with Melina",
            "I need to talk to Jorral about the information I learnt.",
        ] {
            assert!(text.contains(line), "{line:?}: {text}");
        }
        no_errors(engine);
    });
}

/// "Viewing the outpost": five captions, each in its own box.
#[test]
fn the_outpost_view_shows_one_caption_at_a_time() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "mh_view", true, 0);
        let want = id(engine, "npc", "makinghistory_jorral");
        let nid = engine
            .npc_list
            .npcs
            .iter()
            .flatten()
            .find(|n| n.npc.uid.id() == want)
            .map(|n| n.npc.uid.nid())
            .expect("Jorral is spawned");
        tele(engine, &mut client, 2437, 3346);
        talk_to(&mut client, nid);
        let caption = "With many occupants over the years,";
        let t = converse_to(engine, &mut client, &["Tell me more."], Some(caption), 400);
        assert!(t.said(caption), "{:?}", t.texts);
        assert!(!t.said("the building has seen much action."), "{:?}", t.texts);
        // The side tabs are blank for the view (youtube.com/watch?v=h7wyhX7dVyY).
        let tab = com("toplevel:side0") as i32;
        assert!(server::closes(&t.packets).contains(&tab), "the side tabs are shut");
        let t = converse(engine, &mut client, &["Ok, I'll", "A trader in Ardougne", "Got to go"], 400);
        assert!(t.unanswered.is_none(), "{:?}", t.unanswered);
        says(
            &t,
            &[
                "the building has seen much action.",
                "It started life as an outpost.",
                "Its sole purpose: to see incoming armies",
                "before they saw the city of Ardougne.",
                "If all goes well",
            ],
        );
        assert!(
            server::subs(&t.packets).iter().any(|&(_, parent)| parent == tab),
            "the side tabs are back"
        );
        assert_eq!(prog(engine, &client), STARTED);
        no_errors(engine);
    });
}

/// Drozal's journal pages as the 2011 book shows them: six spreads, eleven lines a page.
#[test]
fn drozals_journal_turns_its_six_spreads() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "mh_pages", true, STARTED | (TRADER_JOURNAL << 3));
        give(engine, &client, 0, "makinghistory_journal");
        op_held1(engine, &mut client, "makinghistory_journal", 0);
        let mut spreads = Vec::new();
        for spread in 0..6 {
            if spread > 0 {
                client.if_button(1, com("book_small:right_arrow"), 0xFFFF, TypeId::NULL);
            }
            engine.tick();
            let texts: Vec<String> = settexts(&client.packets()).into_iter().map(|(_, t)| t).collect();
            spreads.push(texts);
        }
        let has = |spread: usize, line: &str| {
            assert!(
                spreads[spread].iter().any(|t| t == line),
                "spread {spread} has {line:?}: {:?}",
                spreads[spread]
            )
        };
        has(0, "---1st Bennath");
        has(0, "My life is full of changes");
        has(0, "ultimate power and");
        has(0, "I can hardly wait!");
        has(1, "---15th Bennath");
        has(1, "---20th Bennath");
        has(2, "stealthily setting fire to");
        has(2, "---32nd Bennath");
        has(3, "could invent.");
        has(3, "---20th Raktuber");
        has(4, "such an attack.");
        has(4, "---28th Raktuber");
        has(5, "threat though.");
        client.if_button(1, com("book_small:left_arrow"), 0xFFFF, TypeId::NULL);
        engine.tick();
        let back = settexts(&client.packets());
        assert!(back.iter().any(|(_, t)| t == "---28th Raktuber"), "{back:?}");
        no_errors(engine);
    });
}
