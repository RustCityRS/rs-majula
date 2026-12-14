//! The Temple at Senntisten at 647 (`quests/quest_senntisten`; rs-majula-spec
//! 647/quests/senntisten.toml). Each stage is entered by setting `mah4_main` directly. The
//! dialogue is the 2013 wiki transcript's (oldid=8364301).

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

const STARTED: i32 = 10;
const TOLD_OF_NABANIK: i32 = 20;
const GOT_CERTIFICATE: i32 = 30;
const IN_TEMPLE: i32 = 50;
const MISSIONS_GIVEN: i32 = 60;
const ITEMS_HANDED: i32 = 65;
const GOT_RELIC: i32 = 70;
const COMPLETE: i32 = 90;

fn var(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let v = id(engine, "varp", name);
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int()
}

fn set_var(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let v = id(engine, "varp", name);
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(value));
}

fn login(engine: &mut Engine, name: &str, stage: i32) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    // mah1_quest (bits 0-9 of mah1_perm1) 100 shows Ali; mah4_main is bits 0-6 of mah4_base1.
    set_var(engine, &client, "mah1_perm1", 100);
    set_var(engine, &client, "mah4_base1", stage);
    client
}

/// mah4_main: bits 0-6 of mah4_base1.
fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    var(engine, client, "mah4_base1") & 127
}

fn no_errors(engine: &mut Engine) {
    let errors = engine.script_errors.take();
    assert!(errors.is_empty(), "no script errors: {errors:?}");
}

fn walkable(x: u16, level: u8, z: u16) -> bool {
    !rsmod::is_flagged(x, z, level, 0x100 | 0x200000)
}

fn tele(engine: &mut Engine, client: &mut HarnessClient, (x, z): (u16, u16), level: u8) {
    assert!(
        walkable(x, level, z),
        "({x}, {z}) on level {level} is walkable"
    );
    engine.harness_telejump(client.pid, x, level, z);
    settle(engine, client, 3);
}

/// Every spawned npc of that name: its nid, tile and level.
fn npcs(engine: &Engine, name: &str) -> Vec<(u16, u16, u16, u8)> {
    let want = id(engine, "npc", name);
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .filter(|n| n.npc.uid.id() == want)
        .map(|n| {
            let c = n.npc.pathing.coord;
            (n.npc.uid.nid(), c.x(), c.z(), c.y())
        })
        .collect()
}

/// Talks to an npc that wanders or stands in a cell: from each walkable tile near it in turn,
/// until one reaches it.
fn talk_near(
    engine: &mut Engine,
    client: &mut HarnessClient,
    npc: &str,
    choices: &[&str],
) -> Conversation {
    let mut last = Conversation::default();
    for attempt in 0..12usize {
        let (nid, x, z, level) = npcs(engine, npc)
            .into_iter()
            .next()
            .unwrap_or_else(|| panic!("{npc} is spawned"));
        let tiles: Vec<(u16, u16)> = (1i16..=2)
            .flat_map(|r| {
                [
                    (r, 0),
                    (-r, 0),
                    (0, r),
                    (0, -r),
                    (r, r),
                    (-r, -r),
                    (r, -r),
                    (-r, r),
                ]
            })
            .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
            .filter(|&(ax, az)| walkable(ax, level, az))
            .collect();
        assert!(!tiles.is_empty(), "a tile near {npc}");
        let at = tiles[attempt % tiles.len()];
        engine.harness_telejump(client.pid, at.0, level, at.1);
        settle(engine, client, 2);
        talk_to(client, nid);
        // A short look first: a talk that never starts must not idle the client out. The
        // first box's lines are kept for what the talk said.
        let mut first: Vec<String> = Vec::new();
        let mut chat: Vec<String> = Vec::new();
        for _ in 0..10 {
            engine.cycle();
            let packets = client.packets();
            first.extend(settexts(&packets).into_iter().map(|(_, t)| t));
            chat.extend(
                HarnessClient::game_messages(&packets)
                    .into_iter()
                    .map(|(_, m)| m),
            );
            if !first.is_empty() {
                break;
            }
        }
        last = Conversation::default();
        last.messages = chat;
        if !first.is_empty() {
            let more = converse(engine, client, choices, 300);
            assert!(more.unanswered.is_none(), "{:?}", more.unanswered);
            first.extend(more.texts);
            last.texts = first;
            last.messages.extend(more.messages);
            return last;
        }
    }
    panic!("{npc} was never reached: {:?}", last.messages);
}

fn id(engine: &Engine, kind: &str, name: &str) -> TypeId {
    let map = match kind {
        "obj" => &engine.cache.objs.debugnames,
        "npc" => &engine.cache.npcs.debugnames,
        "loc" => &engine.cache.locs.debugnames,
        "varp" => &engine.cache.varps.debugnames,
        _ => unreachable!(),
    };
    *map.get(name).unwrap_or_else(|| panic!("no {kind} {name}"))
}

fn give(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str) {
    let o = id(engine, "obj", name);
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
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
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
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

fn says(t: &Conversation, lines: &[&str]) {
    for line in lines {
        assert!(
            t.said(line),
            "289 has {line:?}; {:?} (chat {:?})",
            t.texts,
            t.messages
        );
    }
}

fn tells(t: &Conversation, line: &str) {
    assert!(
        t.messages.iter().any(|m| m == line),
        "289 has {line:?}; chat {:?} (texts {:?})",
        t.messages,
        t.texts
    );
}

fn coord(engine: &Engine, client: &HarnessClient) -> (u16, u16) {
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    (c.x(), c.z())
}

/// Ali the Wise starts the quest and sends the player to Dr Nabanik.
#[test]
fn ali_starts_the_quest() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "sn_start", 0);
        let t = talk_near(
            engine,
            &mut client,
            "mah1_ali_the_wise_multi",
            &[
                "Zaros sounds like a worthy deity to me.",
                "See you later, then.",
            ],
        );
        says(&t, &["How goes the research?"]);
        assert_eq!(stage(engine, &client), STARTED, "{:?}", t.texts);
        no_errors(engine);
    });
}

/// Azzanadra gives the two missions when the player is in the temple.
#[test]
fn azzanadra_gives_the_missions() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "sn_missions", IN_TEMPLE);
        let t = talk_near(
            engine,
            &mut client,
            "azzanadra_9047",
            &[
                "Is there anything I can do to help?",
                "Okay, what do I need to do?",
            ],
        );
        assert_eq!(stage(engine, &client), MISSIONS_GIVEN, "{:?}", t.texts);
        no_errors(engine);
    });
}

/// With the Barrows icon and the Frostenhorn in the pack, handing them in moves the quest on.
#[test]
fn artefacts_are_handed_in() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "sn_items", MISSIONS_GIVEN);
        give(engine, &client, 0, "mah4_artefact_barrows");
        give(engine, &client, 1, "mah4_artefact_fort");
        talk_near(
            engine,
            &mut client,
            "azzanadra_9047",
            &[
                "I have something here for you.",
                "What does the Frostenhorn do?",
            ],
        );
        assert_eq!(stage(engine, &client), ITEMS_HANDED);
        assert_eq!(held(engine, &client, "mah4_artefact_barrows"), 0);
        assert_eq!(held(engine, &client, "mah4_artefact_fort"), 0);
        no_errors(engine);
    });
}

/// The devious assassin gives up the Relic.
#[test]
fn assassin_gives_the_relic() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "sn_relic", ITEMS_HANDED);
        talk_near(
            engine,
            &mut client,
            "mah4_devious_assassin_multi",
            &["Mask or no mask, I remember you."],
        );
        assert_eq!(stage(engine, &client), GOT_RELIC);
        assert_eq!(held(engine, &client, "mah4_artefact_assassin"), 1);
        no_errors(engine);
    });
}

/// The Relic returned, Azzanadra rewards the player: the quest is complete.
#[test]
fn relic_returned_completes_the_quest() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "sn_done", GOT_RELIC);
        give(engine, &client, 0, "mah4_artefact_assassin");
        talk_near(
            engine,
            &mut client,
            "azzanadra_9047",
            &[
                "Anyway, what now?",
                "I'm not interested, I just want a reward.",
                "Boring! Get on with it!",
                "I'm glad I could help.",
            ],
        );
        assert_eq!(stage(engine, &client), COMPLETE);
        assert_eq!(held(engine, &client, "mah4_reward_lamp"), 1);
        assert_eq!(held(engine, &client, "mah4_reward_lamp_combat"), 2);
        assert_eq!(held(engine, &client, "mah4_zaros_hymnal"), 1);
        no_errors(engine);
    });
}
