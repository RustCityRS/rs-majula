//! Creature of Fenkenstrain at 647, part 1 (`quests/quest_creature_of_fenkenstrain`): the
//! signpost, the interview, the start and the repeat menu.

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

const LIFE: u16 = 1240;
const SIGNPOST: (u16, u16) = (3488, 3485);
const QUEST_INTRO: i32 = 178;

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
    set_var(engine, &client, "fenk_quest", stage);
    client
}

fn no_errors(engine: &mut Engine) {
    let errors = engine.script_errors.take();
    assert!(errors.is_empty(), "no script errors: {errors:?}");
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


fn settle(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) {
    for _ in 0..ticks {
        engine.cycle();
    }
    client.packets();
}

/// `OPLOC1`/`OPLOC2` on a loc, taking `choices`.
fn op_loc(
    engine: &mut Engine,
    client: &mut HarnessClient,
    op: u8,
    loc: &str,
    (x, z): (u16, u16),
    choices: &[&str],
) -> Conversation {
    let loc = id(engine, "loc", loc);
    let mut p = ClientPacket::new();
    if op == 1 {
        p.p2_alt1(z as i32)
            .p2_alt1(loc.int())
            .p1(0)
            .p2_alt2(x as i32);
        client.send(ClientProt::OpLoc1, &p.finish());
    } else {
        p.p2_alt1(loc.int())
            .p1_alt2(0)
            .p2_alt2(z as i32)
            .p2_alt3(x as i32);
        client.send(ClientProt::OpLoc2, &p.finish());
    }
    shown(engine, client, choices)
}

/// What an op shows: a short look first (an op that only writes to the chat must not idle the
/// client out), then the boxes, taking `choices`.
fn shown(engine: &mut Engine, client: &mut HarnessClient, choices: &[&str]) -> Conversation {
    let mut first: Vec<String> = Vec::new();
    let mut chat: Vec<String> = Vec::new();
    for _ in 0..12 {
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
    let mut t = Conversation {
        messages: chat,
        ..Default::default()
    };
    if !first.is_empty() {
        let more = converse(engine, client, choices, 400);
        assert!(more.unanswered.is_none(), "{:?}", more.unanswered);
        first.extend(more.texts);
        t.messages.extend(more.messages);
    }
    t.texts = first;
    t
}

/// Level 99 in every skill and full life.
fn seasoned(engine: &mut Engine, client: &HarnessClient) {
    let player = engine.harness_player_mut(client.pid).unwrap();
    for skill in 0..player.stats.levels.len() {
        player.stats.levels[skill] = 99;
        player.stats.base_levels[skill] = 99;
        player.stats.xp[skill] = 130_344_310;
    }
    let bit0 = player.vars.get(LIFE).as_int() & 1;
    player.vars.set(LIFE, VarValue::Int((990 << 1) | bit0));
}

fn walkable(x: u16, level: u8, z: u16) -> bool {
    !rsmod::is_flagged(x, z, level, 0x100 | 0x200000)
}

fn id(engine: &Engine, kind: &str, name: &str) -> TypeId {
    let map = match kind {
        "npc" => &engine.cache.npcs.debugnames,
        "loc" => &engine.cache.locs.debugnames,
        "varp" => &engine.cache.varps.debugnames,
        _ => unreachable!(),
    };
    *map.get(name).unwrap_or_else(|| panic!("no {kind} {name}"))
}

/// Stands beside the npc and starts the talk; the caller converses (nothing is drained first).
fn approach(engine: &mut Engine, client: &mut HarnessClient, npc: &str) {
    let (nid, x, z, level) = npcs(engine, npc)[0];
    let at = [(1i16, 0i16), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
        .find(|&(ax, az)| walkable(ax, level, az))
        .expect("a tile beside the npc");
    engine.harness_telejump(client.pid, at.0, level, at.1);
    settle(engine, client, 2);
    talk_to(client, nid);
}

fn ready(engine: &mut Engine, name: &str, stage: i32) -> HarnessClient {
    let mut client = login(engine, name, stage);
    seasoned(engine, &client);
    set_var(engine, &client, "priestperil", 61);
    set_var(engine, &client, "haunted", 5);
    settle(engine, &mut client, 5);
    client
}

fn read_signpost(engine: &Engine, client: &HarnessClient) -> bool {
    (var(engine, client, "fenk_flags") >> 23) & 1 == 1
}

#[test]
fn the_signpost_is_read_and_sets_its_flag() {
    let _g = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = ready(engine, "fenk_sign", 0);
        engine.harness_telejump(client.pid, SIGNPOST.0, 0, SIGNPOST.1 - 1);
        settle(engine, &mut client, 3);
        assert!(!read_signpost(engine, &client));
        let t = op_loc(engine, &mut client, 1, "fenk_signpost", SIGNPOST, &[]);
        assert!(!t.texts.is_empty(), "the note is shown");
        assert!(read_signpost(engine, &client), "fenk_read_signpost is set");
        assert_eq!(var(engine, &client, "fenk_quest"), 0);
        no_errors(engine);
    });
}

#[test]
fn the_interview_opens_the_window_and_yes_starts_the_quest() {
    let _g = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = ready(engine, "fenk_start", 0);
        approach(engine, &mut client, "fenk_fenkenstrain");
        let t = converse(
            engine,
            &mut client,
            &["Yes, if it pays well.", "Braindead.", "Grave-digging."],
            300,
        );
        assert!(t.unanswered.is_none(), "{:?}", t.unanswered);
        assert!(
            engine
                .harness_player(client.pid)
                .unwrap()
                .is_interface_open(QUEST_INTRO as u16),
            "the quest-start window opens; {:?}",
            t.texts
        );
        assert_eq!(var(engine, &client, "fenk_quest"), 0);
        client.if_button(1, (QUEST_INTRO << 16) | 73, 0xFFFF, TypeId::NULL);
        for _ in 0..2 {
            engine.cycle();
        }
        let more = converse(engine, &mut client, &[], 60);
        let errors = engine.script_errors.take();
        assert_eq!(
            var(engine, &client, "fenk_quest"),
            1,
            "texts {:?} chat {:?} errors {errors:?} window {}",
            more.texts,
            more.messages,
            engine
                .harness_player(client.pid)
                .unwrap()
                .is_interface_open(QUEST_INTRO as u16)
        );
        assert!(more.said("just the"), "{:?}", more.texts);
        no_errors(engine);
    });
}

#[test]
fn a_wrong_interview_answer_does_not_start_it() {
    let _g = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = ready(engine, "fenk_wrong", 0);
        talk_near(
            engine,
            &mut client,
            "fenk_fenkenstrain",
            &["Yes, if it pays well.", "Stunning.", "Combat."],
        );
        assert_eq!(var(engine, &client, "fenk_quest"), 0);
        no_errors(engine);
    });
}

#[test]
fn the_started_repeat_menu_answers_and_loops() {
    let _g = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = ready(engine, "fenk_repeat", 1);
        approach(engine, &mut client, "fenk_fenkenstrain");
        // The menu is the first box: its options are set on the tick it opens, so converse
        // takes it from the start. Option 3 ends the talk.
        let t = converse(engine, &mut client, &["Why do you want to make a creature?"], 300);
        assert!(t.unanswered.is_none(), "{:?}", t.unanswered);
        assert!(!t.texts.is_empty());
        assert_eq!(var(engine, &client, "fenk_quest"), 1);
        no_errors(engine);
    });
}
