//! Barbarian firemaking at 647 (`skill_firemaking/scripts/barbarian_firemaking.rs2`): Otto
//! Godblessed teaches it, and a strung bow lights logs where a tinderbox did. Lines: RuneScape
//! Wiki, Transcript:Barbarian_Training; refusals and levels: Barbarian Training, 2011-05-06.

#![cfg(all(since_647, before_742))]

use rs_engine::harness::HarnessClient;
use rs_engine::Engine;
use rs_pack::cache::VarValue;
use rs_test::runner;
use rs_test::server::messages;
use rs_test::talk::{Conversation, converse, talk_to};
use rs_test::world;
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const BACKPACK: i32 = 149 << 16;
const FIREMAKING: usize = 11;
const LEARNED: &str =
    "You feel you have learned more of barbarian ways. Otto might wish to talk to you more.";

fn id(engine: &Engine, kind: &str, name: &str) -> TypeId {
    let map = match kind {
        "obj" => &engine.cache.objs.debugnames,
        "npc" => &engine.cache.npcs.debugnames,
        "varp" => &engine.cache.varps.debugnames,
        _ => unreachable!(),
    };
    *map.get(name).unwrap_or_else(|| panic!("no {kind} {name}"))
}

/// `%brut_fire`: bits 4 and 5 of `brut_base_1`.
fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    let v = id(engine, "varp", "brut_base_1");
    let base = engine.harness_player(client.pid).unwrap().vars.get(v.g2()).as_int();
    (base >> 4) & 3
}

fn set_stage(engine: &mut Engine, client: &HarnessClient, stage: i32) {
    let v = id(engine, "varp", "brut_base_1");
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(stage << 4));
}

fn login(engine: &mut Engine, name: &str, level: u16) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.stats.levels[FIREMAKING] = level;
    player.stats.base_levels[FIREMAKING] = level;
    client
}

fn settle(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) {
    for _ in 0..ticks {
        engine.tick();
    }
    client.packets();
}

fn no_errors(engine: &mut Engine) {
    let errors = engine.script_errors.take();
    assert!(errors.is_empty(), "no script errors: {errors:?}");
}

fn give(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str) {
    let o = id(engine, "obj", name);
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    let bag = engine.harness_player_mut(client.pid).unwrap().invs.get_mut(&inv).unwrap();
    bag.set(slot, o, 1);
}

fn held(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let o = id(engine, "obj", name);
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    engine.harness_player(client.pid).unwrap().invs.get(&inv).unwrap().total(o) as i32
}

fn slot_of(engine: &Engine, client: &HarnessClient, name: &str) -> u16 {
    let o = id(engine, "obj", name);
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    let bag = engine.harness_player(client.pid).unwrap().invs.get(&inv).unwrap();
    (0..28)
        .find(|&slot| bag.has_at(slot, o))
        .unwrap_or_else(|| panic!("{name} is held"))
}

fn xp(engine: &Engine, client: &HarnessClient) -> i32 {
    engine.harness_player(client.pid).unwrap().stats.xp[FIREMAKING]
}

fn talk(engine: &mut Engine, client: &mut HarnessClient, choices: &[&str]) -> Conversation {
    let want = id(engine, "npc", "brut_otto");
    let nid = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == want)
        .map(|n| n.npc.uid.nid())
        .expect("Otto is spawned");
    world::meet(engine, client.pid, nid);
    settle(engine, client, 2);
    talk_to(client, nid);
    let talk = converse(engine, client, choices, 300);
    assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
    talk
}

/// Uses `used` on `target` (`OPHELDT`) on open ground by Otto's oak, and returns the chat of
/// the next `ticks` ticks, stopping once the logs have burnt.
fn use_on(
    engine: &mut Engine,
    client: &mut HarnessClient,
    used: &str,
    target: &str,
) -> Vec<String> {
    engine.harness_telejump(client.pid, 2500, 0, 3500);
    settle(engine, client, 3);
    let (us, ts) = (slot_of(engine, client, used), slot_of(engine, client, target));
    let (uo, to) = (id(engine, "obj", used), id(engine, "obj", target));
    client.if_button_t(BACKPACK, us, uo, BACKPACK, ts, to);
    let start = xp(engine, client);
    let mut chat = Vec::new();
    for _ in 0..200 {
        engine.tick();
        chat.extend(messages(&client.packets()).into_iter().map(|m| m.2));
        if xp(engine, client) != start {
            break;
        }
    }
    settle(engine, client, 3);
    chat
}

fn has(chat: &[String], line: &str) -> bool {
    chat.iter().any(|m| m == line)
}

#[test]
fn otto_teaches_bow_fires_and_hears_of_the_first() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "bf_otto", 35);
        let t = talk(
            engine,
            &mut client,
            &[
                "You think so?",
                "My mind is ready for your Firemaking wisdom, please instruct me.",
                "I have no more questions at this time.",
            ],
        );
        assert!(t.said("this process you will require a strung bow"), "{:?}", t.texts);
        assert_eq!(stage(engine, &client), 1);

        let t = talk(
            engine,
            &mut client,
            &[
                "My mind is ready for your Firemaking wisdom, please instruct me.",
                "I have no more questions at this time.",
            ],
        );
        assert!(t.said("Please take this book"), "{:?}", t.texts);
        assert!(t.said("By now you know my response."), "{:?}", t.texts);
        assert_eq!(held(engine, &client, "brut_logbook_main"), 1);

        give(engine, &client, 1, "oak_logs");
        give(engine, &client, 2, "shortbow");
        let before = xp(engine, &client);
        let chat = use_on(engine, &mut client, "shortbow", "oak_logs");
        assert_eq!(xp(engine, &client) - before, 600, "{chat:?}");
        assert_eq!(held(engine, &client, "oak_logs"), 0);
        assert_eq!(held(engine, &client, "shortbow"), 1);
        assert!(has(&chat, LEARNED), "{chat:?}");
        assert_eq!(stage(engine, &client), 2);

        let t = talk(
            engine,
            &mut client,
            &[
                "My mind is ready for your Firemaking wisdom, please instruct me.",
                "I have no more questions at this time.",
            ],
        );
        assert!(t.said("Fine news indeed"), "{:?}", t.texts);
        assert_eq!(stage(engine, &client), 3);
        no_errors(engine);
    });
}

#[test]
fn a_bow_needs_the_bow_level_and_the_lesson() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "bf_level", 34);
        give(engine, &client, 0, "oak_logs");
        give(engine, &client, 1, "shortbow");
        let chat = use_on(engine, &mut client, "oak_logs", "shortbow");
        assert!(has(&chat, "Nothing interesting happens."), "untaught: {chat:?}");

        set_stage(engine, &client, 1);
        let chat = use_on(engine, &mut client, "oak_logs", "shortbow");
        assert!(
            has(&chat, "You need a Firemaking level of 35 to burn Oak logs."),
            "{chat:?}"
        );
        assert_eq!(held(engine, &client, "oak_logs"), 1);
        no_errors(engine);
    });
}

#[test]
fn dark_and_crystal_bows_refuse() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "bf_refuse", 99);
        set_stage(engine, &client, 1);
        give(engine, &client, 0, "oak_logs");
        give(engine, &client, 1, "darkbow");
        give(engine, &client, 2, "roving_crystal_bow_new");
        let chat = use_on(engine, &mut client, "darkbow", "oak_logs");
        assert!(
            has(&chat, "The innate darkness of the bow sucks all the heat from your firemaking attempt. You realise that this type of bow is useless for firelighting."),
            "{chat:?}"
        );
        let chat = use_on(engine, &mut client, "roving_crystal_bow_new", "oak_logs");
        assert!(
            has(&chat, "The bow resists all attempts to light the fire. It seems that the sentient tools of the elves don't approve of you burning down forests."),
            "{chat:?}"
        );
        assert_eq!(held(engine, &client, "oak_logs"), 1);
        no_errors(engine);
    });
}
