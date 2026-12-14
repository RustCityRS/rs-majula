//! The Darkness of Hallowvale at 647 (`quests/quest_myq3`) part 1: start, boat, chute, push.
//! From the wikia transcript of the quest (2011 text).

#![cfg(since_647)]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::names::BACKPACK;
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
    let v = id(engine, "varp", "myreque_3_main_var");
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
    let v = id(engine, "varp", "myreque_3_main_var");
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(stage));
    let v = id(engine, "varp", "myreque2_multivar");
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(430));
    let v = id(engine, "varp", "routequest");
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(105));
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


fn flags(engine: &Engine, client: &HarnessClient) -> i32 {
    let v = id(engine, "varp", "myreque3_multivar");
    engine.harness_player(client.pid).unwrap().vars.get(v.g2()).as_int()
}

fn set_flags(engine: &mut Engine, client: &HarnessClient, value: i32) {
    let v = id(engine, "varp", "myreque3_multivar");
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(value));
}

const BOAT: (u16, u16) = (3523, 3177);
const CHUTE: (u16, u16) = (3523, 3175);

/// Uses `item` (slot 0) on the loc, or takes `op` on it when `item` is empty, from beside it.
fn at_loc(
    engine: &mut Engine,
    client: &mut HarnessClient,
    at: (u16, u16),
    loc: &str,
    op: u8,
    item: Option<&str>,
) -> Vec<String> {
    let l = loc_id(engine, loc);
    let mut stands = Vec::new();
    for dz in -3i16..=3 {
        for dx in -3i16..=3 {
            let (x, z) = (at.0.wrapping_add_signed(dx), at.1.wrapping_add_signed(dz));
            if !rsmod::is_flagged(x, z, 0, 0x100 | 0x200000) {
                stands.push((x, z));
            }
        }
    }
    stands.sort_by_key(|&(x, z)| (x.abs_diff(at.0) + z.abs_diff(at.1)));
    let o = item.map(|name| id(engine, "obj", name));
    for (sx, sz) in stands {
        engine.harness_telejump(client.pid, sx, 0, sz);
        settle(engine, client, 2);
        match o {
            Some(o) => client.op_loc_t(at.0, at.1, l, BACKPACK, 0, o),
            None => client.op_loc(op, at.0, at.1, l),
        }
        let mut said = Vec::new();
        for _ in 0..8 {
            engine.cycle();
            said.extend(
                HarnessClient::game_messages(&client.packets())
                    .into_iter()
                    .map(|(_, t)| t),
            );
        }
        if !said.is_empty() {
            return said;
        }
    }
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    let found: Vec<u8> = (0u8..4)
        .filter(|&y| engine.zones.loc_at(at.0, y, at.1, l).is_some())
        .collect();
    panic!(
        "{loc} (levels with it {found:?}) op {op} at {at:?}: no message from any stand tile; last at {},{},{}; script errors {}",
        c.x(),
        c.y(),
        c.z(),
        rs_engine::counters::get(&rs_engine::counters::COUNTERS.script_errors)
    );
}

fn fill(engine: &mut Engine, client: &HarnessClient) {
    give(engine, client, 0, "woodplank");
    let o = id(engine, "obj", "nails_bronze");
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(1, o, 4);
}

fn said(lines: &[String], want: &str) {
    assert!(lines.iter().any(|l| l == want), "2011 shows {want:?}; got {lines:?}");
}

#[test]
fn veliaf_starts_the_quest() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "myq3_helper", 0);
        let _t = talk(
            engine,
            &mut client,
            "veliaf_hurtz_3539",
            &["Is there something I can do to help out?", "Accept Quest", "Okay, thanks."],
        );
        assert_eq!(stage(engine, &client), 10, "quest started");
    });
}

#[test]
fn veliaf_repeats_the_task() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "myq3_helper", 10);
        let t = talk(engine, &mut client, "veliaf_hurtz_3539", &[]);
        says(
            &t,
            &["Well, we need you to find a way into the Sanguinesti region and see if you can make contact with any members of the Sanguinesti order of the Myreque."],
        );
    });
}

#[test]
fn the_boat_is_fixed_with_a_plank_and_nails() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "myq3_helper", 10);
        let m = at_loc(engine, &mut client, BOAT, "sang_boat_broken_multiloc", 1, None);
        said(&m, "This boat looks pretty broken and in need of a serious overhaul. It's missing a plank and four nails.");
        fill(engine, &client);
        let m = at_loc(engine, &mut client, BOAT, "sang_boat_broken_multiloc", 1, Some("woodplank"));
        said(&m, "You manage to fix the boat. You feel it's a good job, well done.");
        assert_eq!(flags(engine, &client) & 3, 1, "boat fixed");
        assert_eq!(held(engine, &client, "woodplank"), 0);
        assert_eq!(held(engine, &client, "nails_bronze"), 0);
    });
}

#[test]
fn the_chute_is_fixed_then_the_boat_pushed() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "myq3_helper", 10);
        set_flags(engine, &client, 1);
        let m = at_loc(engine, &mut client, CHUTE, "sang_boathouse_chute_broken_multiloc", 1, None);
        said(&m, "This chute looks like it's in pretty poor condition. You don't think you'll get the boat down it in this state. It looks like it might need one plank and four nails to repair.");
        let m = at_loc(engine, &mut client, BOAT, "sang_boat_broken_multiloc", 2, None);
        said(&m, "The boat slipway down to the sea looks like it will break the boat.");
        fill(engine, &client);
        let m = at_loc(engine, &mut client, CHUTE, "sang_boathouse_chute_broken_multiloc", 1, Some("woodplank"));
        said(&m, "You manage to fix the chute. You feel it's a good job, well done.");
        assert_eq!(flags(engine, &client) >> 2 & 1, 1, "chute fixed");
        let m = at_loc(engine, &mut client, BOAT, "sang_boat_broken_multiloc", 2, None);
        said(&m, "You prepare to push the boat down the slipway.");
        assert_eq!(flags(engine, &client) >> 3 & 1, 1, "boat in the water");
    });
}
