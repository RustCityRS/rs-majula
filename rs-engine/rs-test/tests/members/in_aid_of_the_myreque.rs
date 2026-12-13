//! In Aid of the Myreque at 647 (`quests/quest_myreque2`): Florin's gate talk and Aurel's store
//! talk, from the wikia transcript oldid=16604548 (2016 copy of the 2011 text).

#![cfg(since_647)]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, talk_to};
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

fn id(engine: &Engine, kind: &str, name: &str) -> TypeId {
    let id = match kind {
        "obj" => engine.cache.objs.get_by_debugname(name).map(|t| t.id),
        "npc" => engine.cache.npcs.get_by_debugname(name).map(|t| t.id),
        "varp" => engine.cache.varps.get_by_debugname(name).map(|t| t.id),
        _ => unreachable!(),
    };
    id.unwrap_or_else(|| panic!("no {kind} {name}"))
}

fn loc_id(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .locs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no loc {name}"))
        .id
}

fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    let v = id(engine, "varp", "myreque2_multivar");
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int()
}

fn give(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str) {
    let o = id(engine, "obj", name);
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
        engine.cycle();
    }
    client.packets();
}

/// A walkable tile beside (x, z) on `level`.
fn beside(x: u16, level: u8, z: u16) -> (u16, u16) {
    [(1i16, 0i16), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
        .find(|&(x, z)| !rsmod::is_flagged(x, z, level, 0x100 | 0x200000))
        .unwrap_or_else(|| panic!("a walkable tile beside {x}, {z}"))
}

/// Logs in with the quest at `stage`.
fn login(engine: &mut Engine, name: &str, stage: i32) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    let v = id(engine, "varp", "myreque2_multivar");
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(stage));
    client
}

/// Stands beside the npc of that name and talks to it, taking `choices`.
fn talk(
    engine: &mut Engine,
    client: &mut HarnessClient,
    name: &str,
    choices: &[&str],
) -> Conversation {
    let want = id(engine, "npc", name);
    let (nid, level, x, z) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == want)
        .map(|n| {
            (
                n.npc.uid.nid(),
                n.npc.pathing.coord.y(),
                n.npc.pathing.coord.x(),
                n.npc.pathing.coord.z(),
            )
        })
        .unwrap_or_else(|| panic!("{name} is spawned"));
    let (sx, sz) = beside(x, level, z);
    engine.harness_telejump(client.pid, sx, level, sz);
    settle(engine, client, 3);
    talk_to(client, nid);
    let talk = converse(engine, client, choices, 300);
    assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
    talk
}

fn says(t: &Conversation, lines: &[&str]) {
    for line in lines {
        assert!(
            t.said(line),
            "2011 shows {line:?}; {:?} (chat {:?})",
            t.texts,
            t.messages
        );
    }
}


#[test]
fn florin_turns_the_player_away_at_the_gate() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "myreque_helper", 0);
        let t = talk(engine, &mut client, "florin", &[]);
        says(
            &t,
            &["Get out of it! You'se aint commin' in in 'ere to get our's blood or's our food!"],
        );
    });
}

#[test]
fn aurel_sends_the_player_to_fix_the_store() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "myreque_helper", 60);
        let t = talk(engine, &mut client, "burgh_general_store_owner", &[]);
        says(
            &t,
            &["I thought you were fixing up my general store? First fix the roof, then the walls. After that, come and have a chat with me."],
        );
        assert_eq!(stage(engine, &client), 80, "store work started");
    });
}

#[test]
fn drezel_gives_the_library_key_once_pressed() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "myreque_helper", 380);
        let t = talk(engine, &mut client, "drezel", &["Veliaf told me about Ivandis."]);
        says(
            &t,
            &["Very well, but there is only so much I can do...I am still a priest of Saradomin remember. I know not if this will help, but please take this key, it will allow you access to a secret library. In there you may find what you're looking for, but I pray you never reveal this to me."],
        );
        assert_eq!(held(engine, &client, "burgh_key"), 1, "the strange key");
        assert_eq!(stage(engine, &client), 400, "key given");
    });
}

fn xp(engine: &Engine, client: &HarnessClient, skill: usize) -> i32 {
    engine.harness_player(client.pid).unwrap().stats.xp[skill]
}

fn finished_routes(engine: &mut Engine, client: &HarnessClient) {
    let v = id(engine, "varp", "routequest");
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(105));
}

#[test]
fn radigad_is_told_about_the_new_base() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "myreque_helper", 300);
        let t = talk(engine, &mut client, "radigad_ponfit", &[]);
        says(&t, &["Ok then, I will."]);
        assert_eq!(stage(engine, &client), 320, "band told");
    });
}

#[test]
fn ivan_sets_off_for_the_temple() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "myreque_helper", 320);
        let t = talk(engine, &mut client, "ivan", &[]);
        says(&t, &["Very well, I'm ready, lead the way."]);
        assert_eq!(stage(engine, &client), 360, "escorting");
    });
}

#[test]
fn the_rod_of_ivandis_finishes_the_quest() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "myreque_helper", 420);
        finished_routes(engine, &client);
        give(engine, &client, 0, "burgh_rod_command_final_10");
        let before = [0usize, 1, 2, 12].map(|s| xp(engine, &client, s));
        let t = talk(
            engine,
            &mut client,
            "route_veliaf_hurtz",
            &["Yes, I've come to give the Rod of Ivandis to you!"],
        );
        says(&t, &["I... I don't believe it! Could this truly be the Rod as used by Ivandis Seergaze? I do believe it is. Well, myreque_helper, you have certainly excelled yourself in this task. I believe you may be Myreque material even yet."]);
        settle(engine, &mut client, 10);
        assert_eq!(stage(engine, &client), 430, "complete");
        assert_eq!(held(engine, &client, "burgh_rod_command_final_10"), 0, "rod handed over");
        for (i, s) in [0usize, 1, 2, 12].into_iter().enumerate() {
            assert_eq!(xp(engine, &client, s) - before[i], 20000, "2000 xp in skill {s}");
        }
    });
}
