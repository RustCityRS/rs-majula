//! Rune Mechanics at 2011 (cache 786 quest 171, `rm_quest` 5 started, 35 complete): the
//! registration, the journal and Apprentice Clerval's first talk.
//!
//! Lines are the runescape.wiki Transcript:Rune_Mechanics (the quest's only dialogue source);
//! requirements and start are the 2011 wiki's (Rune Mechanics, oldid 550884, 2011-05-06).

#![cfg(all(since_647, before_742))]

use std::sync::Mutex;

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_pack::cache::varp::VarPlayerScope;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, talk_to};
use rs_ver::TypeId;

static TURN: Mutex<()> = Mutex::new(());

const MAGIC: usize = 6;
const RUNECRAFT: usize = 20;
const CONSTRUCTION: usize = 22;

fn id(engine: &Engine, kind: &str, name: &str) -> TypeId {
    let id = match kind {
        "npc" => engine.cache.npcs.get_by_debugname(name).map(|t| t.id),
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

fn set_varp(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let v = id(engine, "varp", name);
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(value));
}

/// `rm_quest`: bits 0-5 of varp `rm_main` (varbit 7050's twin in cache 786).
fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    varp(engine, client, "rm_main") & 0x3F
}

fn settle(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) {
    for _ in 0..ticks {
        engine.cycle();
    }
    client.packets();
}

fn set_level(engine: &mut Engine, client: &HarnessClient, stat: usize, level: u16) {
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.stats.levels[stat] = level;
    player.stats.base_levels[stat] = level;
}

/// Logs in with the skill requirements and the two quests as asked.
fn login(engine: &mut Engine, name: &str, reqs: bool) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    let (magic, rc, con) = if reqs { (27, 20, 25) } else { (26, 20, 25) };
    set_level(engine, &client, MAGIC, magic);
    set_level(engine, &client, RUNECRAFT, rc);
    set_level(engine, &client, CONSTRUCTION, con);
    set_varp(engine, &client, "runemysteries", 6);
    // Wolf Whistle done: `wolf_quest` 110 in bits 1-10 of `wolf_var`.
    set_varp(engine, &client, "wolf_var", 110 << 1);
    client
}

/// Talks to Apprentice Clerval from a walkable tile beside him.
fn talk(engine: &mut Engine, client: &mut HarnessClient, choices: &[&str]) -> Conversation {
    let want = id(engine, "npc", "rm_clerval");
    let (nid, x, level, z) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .filter(|n| n.npc.uid.id() == want)
        .map(|n| {
            let c = n.npc.pathing.coord;
            (n.npc.uid.nid(), c.x(), c.y(), c.z())
        })
        .next()
        .expect("Apprentice Clerval is spawned");
    let (bx, bz) = [(1i16, 0i16), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
        .find(|&(x, z)| !rsmod::is_flagged(x, z, level, 0x100 | 0x200000))
        .expect("a walkable tile beside Clerval");
    engine.harness_telejump(client.pid, bx, level, bz);
    settle(engine, client, 3);
    talk_to(client, nid);
    let talk = converse(engine, client, choices, 400);
    assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
    talk
}

fn says(t: &Conversation, lines: &[&str]) {
    for line in lines {
        assert!(t.said(line), "the transcript has {line:?}; {:?} (chat {:?})", t.texts, t.messages);
    }
}

fn no_script_errors(engine: &mut Engine, what: &str) {
    let errors = engine.script_errors.take();
    assert!(errors.is_empty(), "{what}: {errors:?}");
}

/// The quest's progress is bits of varp `rm_main`, the client's own; a save keeps only perm
/// varps.
#[test]
fn rune_mechanics_varp_is_saved() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let varp = engine
            .cache
            .varps
            .get_by_debugname("rm_main")
            .expect("rm_main is registered");
        assert_eq!(varp.scope, VarPlayerScope::Perm);
    });
}

#[test]
fn clerval_starts_rune_mechanics_when_the_requirements_are_met() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "rm_starter", true);
        assert_eq!(stage(engine, &client), 0);
        let t = talk(engine, &mut client, &["Accept Quest"]);
        says(
            &t,
            &[
                "Hello.",
                "Hello?",
                "What are you doing down here?",
                "Well, I'm supposed to be training my magic, but I got a bit...distracted. I came down here to think.",
                "What are you thinking about?",
                "What exactly is so fascinating about them?",
                "They're walking, talking ROCKS!",
                "Will you do it?",
                "Okay, okay. I'll go talk to the other wizards for you. Any in particular I should speak to?",
                "Hurray!",
            ],
        );
        assert_eq!(stage(engine, &client), 5, "Rune Mechanics started");
        no_script_errors(engine, "the start");
    });
}

#[test]
fn clerval_refuses_below_the_requirements() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "rm_gated", false);
        let t = talk(engine, &mut client, &["Accept Quest"]);
        assert!(
            t.messages
                .iter()
                .any(|m| m == "You do not meet the requirements to start : 'Rune Mechanics'."),
            "{:?}",
            t.messages
        );
        assert_eq!(stage(engine, &client), 0, "not started");
        no_script_errors(engine, "the refusal");
    });
}

#[test]
fn clerval_lets_the_player_decline() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "rm_decliner", true);
        let t = talk(engine, &mut client, &["Not Right Now"]);
        says(
            &t,
            &[
                "If you want to build something, do the legwork yourself.",
                "Oh, okay. Well, it was nice speaking to you.",
            ],
        );
        assert_eq!(stage(engine, &client), 0, "not started");
        no_script_errors(engine, "declining");
    });
}
