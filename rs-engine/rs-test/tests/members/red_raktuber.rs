//! Hunt for Red Raktuber at 647, part 1 (`quests/quest_red_raktuber`): Larry's start in the
//! zoo's straitjacket, the footprint at Witchaven, the Chief Zookeeper and the release. Stage
//! numbers follow the cache's multinpc and multiloc ranges on `peng_rak_quest`.

#![cfg(all(since_647, before_742))]

use crate::client_packet;

use client_packet::ClientPacket;
use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, settexts, talk_to};
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const THIEVING: usize = 17;
const HUNTER: usize = 21;
const CONSTRUCTION: usize = 22;

/// `peng_rak_quest` stages: Larry shown (1), started, footprint inspected, Larry released.
const SHOWN: i32 = 1;
const STARTED: i32 = 10;
const FOUND: i32 = 15;
const RELEASED: i32 = 25;

const COLD_WAR_COMPLETE: i32 = 135;
const SEA_SLUG_COMPLETE: i32 = 12;

const FOOTPRINT: (u16, u16) = (2704, 3274);

fn varp_id(engine: &Engine, name: &str) -> TypeId {
    *engine
        .cache
        .varps
        .debugnames
        .get(name)
        .unwrap_or_else(|| panic!("no varp {name}"))
}

fn var(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let v = varp_id(engine, name);
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int()
}

fn set_var(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let v = varp_id(engine, name);
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(value));
}

/// A varbit stored in the low byte of its varp (`peng_quest` and `peng_rak_quest`: bits 0-7).
fn set_low_byte(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let old = var(engine, client, name);
    set_var(engine, client, name, (old & !0xff) | value);
}

fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    var(engine, client, "peng_rak_main") & 0xff
}

fn settle(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) {
    for _ in 0..ticks {
        engine.cycle();
    }
    client.packets();
}

fn login(engine: &mut Engine, name: &str, stage: i32, ready: bool) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    set_low_byte(engine, &client, "peng_rak_main", stage);
    if ready {
        set_low_byte(engine, &client, "peng_var", COLD_WAR_COMPLETE);
        set_var(engine, &client, "seaslugquest", SEA_SLUG_COMPLETE);
        let p = engine.harness_player_mut(client.pid).unwrap();
        for (skill, level) in [(THIEVING, 38), (CONSTRUCTION, 45), (HUNTER, 45)] {
            p.stats.levels[skill] = level;
            p.stats.base_levels[skill] = level;
        }
    }
    client
}

fn no_errors(engine: &mut Engine) {
    let errors = engine.script_errors.take();
    assert!(errors.is_empty(), "no script errors: {errors:?}");
}

fn npc_nid(engine: &Engine, name: &str) -> (u16, u16, u16) {
    let want = *engine.cache.npcs.debugnames.get(name).unwrap();
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == want)
        .map(|n| {
            let c = n.npc.pathing.coord;
            (n.npc.uid.nid(), c.x(), c.z())
        })
        .unwrap_or_else(|| panic!("{name} is spawned"))
}

fn walkable(x: u16, z: u16) -> bool {
    !rsmod::is_flagged(x, z, 0, 0x100 | 0x200000)
}

/// Walkable tiles within two of (x, z), nearest first.
fn near(x: u16, z: u16) -> Vec<(u16, u16)> {
    let mut tiles: Vec<(i16, i16)> = Vec::new();
    for dx in -2i16..=2 {
        for dz in -2i16..=2 {
            if dx != 0 || dz != 0 {
                tiles.push((dx, dz));
            }
        }
    }
    tiles.sort_by_key(|&(dx, dz)| dx.abs().max(dz.abs()));
    tiles
        .into_iter()
        .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
        .filter(|&(ax, az)| walkable(ax, az))
        .collect()
}

fn talk(engine: &mut Engine, client: &mut HarnessClient, npc: &str, choices: &[&str]) -> Conversation {
    let (nid, x, z) = npc_nid(engine, npc);
    let tiles = near(x, z);
    assert!(!tiles.is_empty(), "a tile near {npc}");
    let mut seen: Vec<String> = Vec::new();
    for (ax, az) in tiles {
        engine.harness_telejump(client.pid, ax, 0, az);
        settle(engine, client, 8);
        talk_to(client, nid);
        let mut first: Vec<String> = Vec::new();
        for _ in 0..10 {
            engine.cycle();
            let packets = client.packets();
            first.extend(settexts(&packets).into_iter().map(|(_, t)| t));
            seen.extend(
                HarnessClient::game_messages(&packets)
                    .into_iter()
                    .map(|(_, m)| format!("({ax},{az}) {m}")),
            );
            if first.iter().any(|t| !t.contains("Ballad")) {
                break;
            }
        }
        first.retain(|t| !t.contains("Ballad"));
        if !first.is_empty() {
            let mut out = converse(engine, client, choices, 400);
            first.extend(out.texts);
            out.texts = first;
            return out;
        }
    }
    panic!("{npc} at ({x},{z}) was never reached: {seen:?} {:?}", engine.script_errors.take());
}

fn inspect(engine: &mut Engine, client: &mut HarnessClient) -> Conversation {
    let loc = *engine.cache.locs.debugnames.get("peng_rak_multi_footprint_front").unwrap();
    let mut seen: Vec<String> = Vec::new();
    for (ax, az) in near(FOOTPRINT.0, FOOTPRINT.1) {
        engine.harness_telejump(client.pid, ax, 0, az);
        settle(engine, client, 8);
        let mut p = ClientPacket::new();
        p.p2_alt1(FOOTPRINT.1 as i32)
            .p2_alt1(loc.int())
            .p1(0)
            .p2_alt2(FOOTPRINT.0 as i32);
        client.send(ClientProt::OpLoc1, &p.finish());
        let mut out = Conversation::default();
        for _ in 0..12 {
            engine.cycle();
            let packets = client.packets();
            out.texts
                .extend(settexts(&packets).into_iter().map(|(_, t)| t));
            seen.extend(
                HarnessClient::game_messages(&packets)
                    .into_iter()
                    .map(|(_, m)| format!("({ax},{az}) {m}")),
            );
            if out.texts.iter().any(|t| !t.contains("Ballad")) {
                break;
            }
        }
        out.texts.retain(|t| !t.contains("Ballad"));
        if !out.texts.is_empty() {
            let more = converse(engine, client, &[], 300);
            out.texts.extend(more.texts);
            out.messages.extend(more.messages);
            return out;
        }
    }
    panic!("the footprint was never reached: {seen:?} {:?}", engine.script_errors.take());
}

fn says(t: &Conversation, lines: &[&str]) {
    for line in lines {
        assert!(t.said(line), "later wiki has {line:?}; got {:?}", t.texts);
    }
}

#[test]
fn larry_wants_the_requirements_met() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "rak_req", SHOWN, false);
        let t = talk(
            engine,
            &mut client,
            "peng_rak_multi_larry_zoo",
            &["Accept Quest"],
        );
        says(&t, &["The other zookeepers put me in this jacket"]);
        assert_eq!(stage(engine, &client), SHOWN, "not started without the requirements");
        no_errors(engine);
    });
}

#[test]
fn larry_starts_the_quest() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "rak_start", SHOWN, true);
        let t = talk(
            engine,
            &mut client,
            "peng_rak_multi_larry_zoo",
            &["Accept Quest"],
        );
        says(
            &t,
            &[
                "Okay, I'll help you.",
                "I was at the coast of Witchaven.",
                "WAIT! Before you go, can you scratch my nose?",
            ],
        );
        assert_eq!(stage(engine, &client), STARTED);
        let t = talk(engine, &mut client, "peng_rak_multi_larry_zoo", &[]);
        says(&t, &["Go to Witchaven and prove I'm not crazy!"]);
        no_errors(engine);
    });
}

#[test]
fn the_footprint_gives_hunter_experience() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "rak_print", STARTED, true);
        let before = engine.harness_player(client.pid).unwrap().stats.xp[HUNTER];
        let t = inspect(engine, &mut client);
        says(&t, &["This is a massive footprint!", "I better go tell Larry"]);
        let after = engine.harness_player(client.pid).unwrap().stats.xp[HUNTER];
        assert_eq!(after - before, 3000, "300 Hunter experience");
        assert_eq!(stage(engine, &client), FOUND);
        let t = inspect(engine, &mut client);
        says(&t, &["I need to tell Larry what I've found here."]);
        assert_eq!(
            engine.harness_player(client.pid).unwrap().stats.xp[HUNTER],
            after,
            "no second reward"
        );
        no_errors(engine);
    });
}

#[test]
fn the_zookeeper_releases_larry() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "rak_free", FOUND, true);
        let t = talk(engine, &mut client, "peng_rak_multi_zoo_keeper", &[]);
        says(&t, &["Can I help you,"]);
        let t = talk(engine, &mut client, "peng_rak_multi_larry_zoo", &[]);
        says(
            &t,
            &[
                "I've seen a footprint!",
                "Don't make me put you back in the monkey cage, Larry.",
                "You're free to go, Larry.",
                "Feed him to the penguins, for all I care.",
            ],
        );
        assert_eq!(stage(engine, &client), RELEASED);
        no_errors(engine);
    });
}
