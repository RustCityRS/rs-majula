//! The Path of Glouphrie at 647 (`quests/quest_path_glouphrie`): the start, Golrie, King Bolren after
//! the device and Gianne jnr. Dialogue is the wiki transcript's (oldid 6944735).

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, settexts, talk_to};
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const STARTED: i32 = 1;
const GOLRIE_TOLD: i32 = 2;
const DEVICE_FIXED: i32 = 3;
const WATCHER_DEAD: i32 = 4;
const GIANNE: i32 = 5;

fn id(engine: &Engine, kind: &str, name: &str) -> TypeId {
    let map = match kind {
        "obj" => &engine.cache.objs.debugnames,
        "npc" => &engine.cache.npcs.debugnames,
        "varp" => &engine.cache.varps.debugnames,
        _ => unreachable!(),
    };
    *map.get(name).unwrap_or_else(|| panic!("no {kind} {name}"))
}

/// `pog_var1`: the quest `pog_main` is bits 0-8.
fn var1(engine: &Engine, client: &HarnessClient) -> i32 {
    let v = id(engine, "varp", "pog_var1");
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int()
}

fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    var1(engine, client) & 511
}

fn set_var(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let v = id(engine, "varp", name);
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(value));
}

fn login(engine: &mut Engine, name: &str, var1: i32, ready: bool) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    set_var(engine, &client, "pog_var1", var1);
    if ready {
        set_var(engine, &client, "treequest", 9);
        set_var(engine, &client, "waterfall_quest", 10);
        set_var(engine, &client, "eyeglo_var1", 60);
        for stat in [2usize, 4, 16, 17, 18] {
            engine.harness_add_xp(client.pid, stat, 14_000_000);
        }
        settle(engine, &mut client, 20);
    }
    client
}

fn settle(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) {
    for _ in 0..ticks {
        engine.cycle();
    }
    client.packets();
}

fn walkable(x: u16, level: u8, z: u16) -> bool {
    !rsmod::is_flagged(x, z, level, 0x100 | 0x200000)
}

fn held(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let o = id(engine, "obj", name);
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap()
        .total(o) as i32
}

/// Talks to a spawned npc from each walkable tile near it in turn, until one reaches it.
fn talk_near(
    engine: &mut Engine,
    client: &mut HarnessClient,
    npc: &str,
    choices: &[&str],
) -> Conversation {
    let want = id(engine, "npc", npc);
    for attempt in 0..16usize {
        let (nid, x, z, level) = engine
            .npc_list
            .npcs
            .iter()
            .flatten()
            .filter(|n| n.npc.uid.id() == want)
            .map(|n| {
                let c = n.npc.pathing.coord;
                (n.npc.uid.nid(), c.x(), c.z(), c.y())
            })
            .next()
            .unwrap_or_else(|| panic!("{npc} is spawned"));
        let tiles: Vec<(u16, u16)> = (1i16..=2)
            .flat_map(|r| [(r, 0), (-r, 0), (0, r), (0, -r), (r, r), (-r, -r), (r, -r), (-r, r)])
            .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
            .filter(|&(ax, az)| walkable(ax, level, az))
            .collect();
        assert!(!tiles.is_empty(), "a tile near {npc}");
        let at = tiles[attempt % tiles.len()];
        engine.harness_telejump(client.pid, at.0, level, at.1);
        settle(engine, client, 2);
        talk_to(client, nid);
        let mut first: Vec<String> = Vec::new();
        for _ in 0..10 {
            engine.cycle();
            first.extend(
                settexts(&client.packets())
                    .into_iter()
                    .map(|(_, t)| t)
                    .filter(|t| !t.starts_with("Congratulations!") && !t.starts_with("You have now reached") && t != "Gnome King"),
            );
            if !first.is_empty() {
                break;
            }
        }
        if !first.is_empty() {
            let more = converse(engine, client, choices, 400);
            assert!(more.unanswered.is_none(), "{:?}", more.unanswered);
            let mut t = more;
            first.append(&mut t.texts);
            t.texts = first;
            return t;
        }
    }
    panic!("{npc} was never reached");
}

fn said(t: &Conversation, lines: &[&str]) {
    for line in lines {
        assert!(t.said(line), "the transcript has {line:?}; got {:?}", t.texts);
    }
}

fn no_errors(engine: &mut Engine) {
    let errors = engine.script_errors.take();
    assert!(errors.is_empty(), "no script errors: {errors:?}");
}


/// King Bolren, told the watcher is evil, sends the player to look for an anti-illusion device.
#[test]
fn bolren_starts_the_quest() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "pg_start", 0, true);
        let t = talk_near(engine, &mut client, "king_bolren", &[]);
        said(&t, &["Ah, you've met Dumpling.", "just ask around."]);
        assert_eq!(stage(engine, &client), STARTED);
        no_errors(engine);
    });
}

/// Without the requirements King Bolren talks as he always did and nothing starts.
#[test]
fn bolren_will_not_start_it_unprepared() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "pg_unready", 0, false);
        let _ = talk_near(engine, &mut client, "king_bolren", &["I'll leave you to it then."]);
        assert_eq!(stage(engine, &client), 0);
        no_errors(engine);
    });
}

/// Golrie points the player at the storeroom.
#[test]
fn golrie_sends_the_player_to_the_storeroom() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "pg_golrie", STARTED, true);
        let t = talk_near(engine, &mut client, "golrie_waterfall_quest", &[]);
        said(&t, &["Oh, no. I'm just toying with them.", "Oh, certainly."]);
        assert_eq!(stage(engine, &client), GOLRIE_TOLD);
        no_errors(engine);
    });
}

/// With the creature unmasked Bolren asks for it to be killed; once dead he points to Gianne jnr.
#[test]
fn bolren_after_the_device() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "pg_fixed", DEVICE_FIXED, true);
        let t = talk_near(engine, &mut client, "king_bolren", &[]);
        said(&t, &["That creature is not what it seems.", "Please get rid of it"]);
        assert_eq!(stage(engine, &client), DEVICE_FIXED);
        set_var(engine, &client, "pog_var1", WATCHER_DEAD);
        let t = talk_near(engine, &mut client, "king_bolren", &[]);
        said(&t, &["I apologise for not believing you.", "Aluft Gianne jnr."]);
        assert_eq!(stage(engine, &client), GIANNE);
        no_errors(engine);
    });
}

/// Gianne jnr. gives the coordinates of Longramble.
#[test]
fn gianne_gives_the_coordinates() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "pg_gianne", GIANNE, true);
        let t = talk_near(engine, &mut client, "gianne_jnr", &[]);
        said(&t, &["2 degrees, 7 minutes south; 3 degrees, 7 minutes west.", "tangled toads' legs"]);
        no_errors(engine);
    });
}
