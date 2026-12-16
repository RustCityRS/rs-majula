//! The Eyes of Glouphrie at 647 (`quests/quest_eyes_glouphrie`): the start, Hazelmere's mind-meld
//! and the sabotage. Dialogue is the wiki transcript's (oldid 6687909).

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, settexts, talk_to};
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const STARTED: i32 = 10;
const LOOKED_AROUND: i32 = 20;
const SPOKE_HAZELMERE: i32 = 30;
const SABOTAGED: i32 = 40;

fn id(engine: &Engine, kind: &str, name: &str) -> TypeId {
    let map = match kind {
        "obj" => &engine.cache.objs.debugnames,
        "npc" => &engine.cache.npcs.debugnames,
        "varp" => &engine.cache.varps.debugnames,
        _ => unreachable!(),
    };
    *map.get(name).unwrap_or_else(|| panic!("no {kind} {name}"))
}

/// `eyeglo_var1`: the quest is bits 0-5, `eyeglo_machine_broken` bits 10-11.
fn var1(engine: &Engine, client: &HarnessClient) -> i32 {
    let v = id(engine, "varp", "eyeglo_var1");
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int()
}

fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    var1(engine, client) & 63
}

fn set_var(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let v = id(engine, "varp", name);
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(value));
}

fn login(engine: &mut Engine, name: &str, var1: i32) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    set_var(engine, &client, "eyeglo_var1", var1);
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
            first.extend(settexts(&client.packets()).into_iter().map(|(_, t)| t));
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

/// Brimstail tells of Glouphrie and, asked, sends the player to look in the next cave.
#[test]
fn brimstail_starts_the_quest() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "eg_start", 0);
        let t = talk_near(
            engine,
            &mut client,
            "gnome_brimstail",
            &[
                "What's that cute creature wandering around?",
                "Yes, that sounds fascinating...",
                "Oh, yes I love a bit of History.",
                "Of course!",
            ],
        );
        said(&t, &["Oh Izzie? He's my pet.", "have a careful look around at everything in the next cave"]);
        assert_eq!(stage(engine, &client), STARTED);
        no_errors(engine);
    });
}

/// Having seen the bowl, Brimstail is told of the other room and sends the player to Hazelmere.
#[test]
fn brimstail_sends_the_player_to_hazelmere() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "eg_room", STARTED);
        set_var(engine, &client, "eyeglo_var2", 1 << 24);
        let t = talk_near(
            engine,
            &mut client,
            "gnome_brimstail",
            &["Of course, I'd love to!"],
        );
        said(&t, &["I've had a look in the other room now.", "visit Hazelmere for me"]);
        assert_eq!(stage(engine, &client), LOOKED_AROUND);
        no_errors(engine);
    });
}

/// Hazelmere speaks in the player's mind and gives a crystal disc.
#[test]
fn hazelmere_gives_the_disc() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "eg_haz", LOOKED_AROUND);
        let t = talk_near(engine, &mut client, "grandtree_hazelmere_multi", &[]);
        said(&t, &["Not bad for a human.", "Here, take this.", "Maybe it will help you."]);
        assert_eq!(stage(engine, &client), SPOKE_HAZELMERE);
        assert_eq!(held(engine, &client, "eyeglo_violet_pentagon"), 1);
        no_errors(engine);
    });
}

/// Told Hazelmere's story, Brimstail finds the machine broken.
#[test]
fn the_machine_is_sabotaged() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "eg_sab", SPOKE_HAZELMERE);
        let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
        let disc = id(engine, "obj", "eyeglo_violet_pentagon");
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .invs
            .get_mut(&inv)
            .unwrap()
            .set(0, disc, 1);
        let t = talk_near(engine, &mut client, "gnome_brimstail", &[]);
        said(&t, &["I sense sabotage..."]);
        assert_eq!(stage(engine, &client), SABOTAGED);
        assert_eq!((var1(engine, &client) >> 10) & 3, 1, "the machine is broken");
        no_errors(engine);
    });
}
