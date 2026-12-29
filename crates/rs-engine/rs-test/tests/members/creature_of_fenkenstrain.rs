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
use rs_test::world;
use rs_util::Nid;
use rs_ver::TypeId;
use std::sync::Mutex;


static TURN: Mutex<()> = Mutex::new(());

const LIFE: u16 = 1240;
const SIGNPOST: (u16, u16) = (3488, 3485);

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
fn npcs(engine: &Engine, name: &str) -> Vec<(Nid, u16, u16, u8)> {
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
            engine.tick();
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
        engine.tick();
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
        engine.tick();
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
        "obj" => &engine.cache.objs.debugnames,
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
fn a_correct_interview_starts_the_quest() {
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
        assert_eq!(var(engine, &client, "fenk_quest"), 1, "texts {:?}", t.texts);
        assert!(t.said("just the"), "{:?}", t.texts);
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

const BACKPACK: i32 = 149 << 16;

/// Puts `(obj, count)` pairs in the backpack from slot 0, and `worn` in the amulet slot.
fn kit(engine: &mut Engine, client: &HarnessClient, objs: &[(&str, i32)], worn: Option<&str>) {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let worn_inv = engine.cache.invs.get_by_debugname("worn").unwrap().id;
    let ids: Vec<(TypeId, i32)> = objs.iter().map(|(o, n)| (id(engine, "obj", o), *n)).collect();
    let worn_id = worn.map(|o| id(engine, "obj", o));
    let p = engine.harness_player_mut(client.pid).unwrap();
    let backpack = p.invs.get_mut(&inv).unwrap();
    for (slot, (o, n)) in ids.into_iter().enumerate() {
        backpack.set(slot as u16, o, n as u32);
    }
    if let Some(w) = worn_id {
        p.invs.get_mut(&worn_inv).unwrap().set(2, w, 1);
    }
}

fn held(engine: &Engine, client: &HarnessClient, obj: &str) -> i64 {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap()
        .total(id(engine, "obj", obj)) as i64
}

#[test]
fn the_ghostspeaking_gardener_agrees_to_show_the_place() {
    let _g = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = ready(engine, "fenk_garden", 1);
        kit(engine, &client, &[], Some("amulet_of_ghostspeak"));
        let (nid, x, z, level) = npcs(engine, "fenk_gardener_multi_2")[0];
        let tiles: Vec<(u16, u16)> = (1i16..=2)
            .flat_map(|r| [(r, 0), (-r, 0), (0, r), (0, -r), (r, r), (-r, -r), (r, -r), (-r, r)])
            .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
            .filter(|&(ax, az)| walkable(ax, level, az))
            .collect();
        let mut t = Conversation::default();
        let mut tiles_tried = 0;
        for at in tiles {
            tiles_tried += 1;
            engine.harness_telejump(client.pid, at.0, level, at.1);
            settle(engine, &mut client, 2);
            talk_to(&mut client, nid);
            t = converse(engine, &mut client, &["What happened to your head?"], 8);
            if !t.texts.is_empty() {
                // The talk may be over already: a client silent for 100 ticks is logged out.
                let more = converse(engine, &mut client, &[], 60);
                t.texts.extend(more.texts);
                break;
            }
        }
        assert!(engine.harness_player(client.pid).is_some(), "player gone after {} tiles: {:?} npc at {:?}", tiles_tried, t.messages, (x, z, level));
        assert!(t.unanswered.is_none(), "{:?}", t.unanswered);
        assert!(t.said("ten minutes to spare"), "{:?}", t.texts);
        assert_eq!((var(engine, &client, "fenk_flags") >> 31) & 1, 1);
        assert_eq!((var(engine, &client, "fenk_flags") >> 9) & 1, 1);
        no_errors(engine);
    });
}

#[test]
fn digging_the_right_grave_in_the_woods_gives_the_empty_head() {
    let _g = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = ready(engine, "fenk_dig", 1);
        kit(engine, &client, &[("spade", 1)], None);
        // The woods' trees and vampyres attack, and a hit closes the message box.
        world::calm(engine, 3597, 3493, 32);
        engine.harness_telejump(client.pid, 3608, 0, 3490);
        settle(engine, &mut client, 3);
        let read = op_loc(engine, &mut client, 1, "fenk_grave_poor", (3608, 3491), &[]);
        assert!(chatted(&read, "The grave says:"), "{:?} {:?}", read.texts, read.messages);
        assert!(chatted(&read, "'Here lies Ed Lestwit - REST IN PEACE'"), "{:?}", read.messages);
        assert_eq!(held(engine, &client, "fenk_head_empty"), 0);
        let dug = op_loc(engine, &mut client, 2, "fenk_grave_poor", (3608, 3491), &[]);
        assert!(chatted(&dug, "You start digging..."), "{:?}", dug.messages);
        assert!(dug.said("... and you unearth a decapitated head."), "{:?}", dug.texts);
        assert_eq!(held(engine, &client, "fenk_head_empty"), 1);
        engine.harness_telejump(client.pid, 3585, 0, 3496);
        settle(engine, &mut client, 3);
        let empty = op_loc(engine, &mut client, 2, "fenk_grave_poor", (3585, 3497), &[]);
        assert!(chatted(&empty, "... but the grave is empty."), "{:?}", empty.messages);
        no_errors(engine);
    });
}

#[test]
fn roavar_sells_a_pickled_brain_for_fifty_coins() {
    let _g = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = ready(engine, "fenk_brain", 1);
        kit(engine, &client, &[("coins", 50)], None);
        approach(engine, &mut client, "werewolfinnkeeper");
        let t = converse(engine, &mut client, &["I'll buy one, please."], 400);
        assert!(t.unanswered.is_none(), "{:?}", t.unanswered);
        assert!(t.said("wise choice"), "{:?}", t.texts);
        assert_eq!(held(engine, &client, "fenk_brain"), 1);
        assert_eq!(held(engine, &client, "coins"), 0);
        no_errors(engine);
    });
}

#[test]
fn the_brain_goes_in_the_empty_head() {
    let _g = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = ready(engine, "fenk_headfull", 1);
        kit(engine, &client, &[("fenk_brain", 1), ("fenk_head_empty", 1)], None);
        let (brain, head) = (id(engine, "obj", "fenk_brain"), id(engine, "obj", "fenk_head_empty"));
        client.if_button_t(BACKPACK, 0, brain, BACKPACK, 1, head);
        let t = watched(engine, &mut client, 6);
        assert!(t.said("You squeeze the pickled brain into the decapitated head."), "{:?}", t.texts);
        assert_eq!(held(engine, &client, "fenk_head_full"), 1);
        assert_eq!(held(engine, &client, "fenk_brain"), 0);
        assert_eq!(held(engine, &client, "fenk_head_empty"), 0);
        no_errors(engine);
    });
}

#[test]
fn the_bookcases_give_both_amulets_and_they_join_into_the_star() {
    let _g = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = ready(engine, "fenk_books", 1);
        engine.harness_telejump(client.pid, 3555, 1, 3557);
        settle(engine, &mut client, 3);
        let loc = id(engine, "loc", "fenk_bookcase");
        client.op_loc(1, 3555, 3558, loc);
        let t = converse(engine, &mut client, &["Handy Maggot Avoidance Techniques"], 300);
        assert!(t.unanswered.is_none(), "{:?}", t.unanswered);
        assert_eq!(held(engine, &client, "fenk_obsidian_amulet"), 1, "{:?}", t.texts);
        engine.harness_telejump(client.pid, 3542, 1, 3557);
        settle(engine, &mut client, 3);
        let loc = id(engine, "loc", "fenk_bookcase");
        client.op_loc(1, 3542, 3558, loc);
        let t = converse(engine, &mut client, &["The Joy of Gravedigging"], 300);
        assert!(t.unanswered.is_none(), "{:?}", t.unanswered);
        assert_eq!(held(engine, &client, "fenk_marble_amulet"), 1, "{:?}", t.texts);
        let (m, o) = (id(engine, "obj", "fenk_marble_amulet"), id(engine, "obj", "fenk_obsidian_amulet"));
        // The obsidian amulet came first: slot 0, then the marble in slot 1.
        let (ms, os) = (1u16, 0u16);
        client.if_button_t(BACKPACK, ms, m, BACKPACK, os, o);
        let t = watched(engine, &mut client, 6);
        assert!(t.said("snap together tightly to form a six-pointed amulet."), "{:?}", t.texts);
        assert_eq!(held(engine, &client, "fenk_star_amulet"), 1);
        assert_eq!(held(engine, &client, "fenk_marble_amulet"), 0);
        no_errors(engine);
    });
}

// Part 3: the cavern, the gate, the graves and the hand-in.

fn flag(engine: &Engine, client: &HarnessClient, bit: u32) -> bool {
    (var(engine, client, "fenk_flags") >> bit) & 1 == 1
}

#[test]
fn digging_each_mausoleum_grave_gives_its_part_once() {
    let _g = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = ready(engine, "fenk_mdig", 1);
        kit(engine, &client, &[("spade", 1)], None);
        for (at, part, line) in [
            ((3502u16, 3576u16), "fenk_torso", "... and you unearth a torso."),
            ((3504, 3577), "fenk_arms", "... and you unearth a pair of arms."),
            ((3506, 3576), "fenk_legs", "... and you unearth a pair of legs."),
        ] {
            engine.harness_telejump(client.pid, at.0, 0, at.1 - 1);
            settle(engine, &mut client, 3);
            let dug = op_loc(engine, &mut client, 2, "fenk_grave", at, &[]);
            assert!(chatted(&dug, "You start digging..."), "{:?}", dug.messages);
            assert!(dug.said(line), "{:?}", dug.texts);
            assert_eq!(held(engine, &client, part), 1, "{part}");
            op_loc(engine, &mut client, 2, "fenk_grave", at, &[]);
            settle(engine, &mut client, 12);
            assert_eq!(held(engine, &client, part), 1, "{part} once");
        }
        no_errors(engine);
    });
}

#[test]
fn handing_in_every_part_sets_stage_two_and_takes_the_parts() {
    let _g = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = ready(engine, "fenk_hand", 1);
        kit(
            engine,
            &client,
            &[("fenk_arms", 1), ("fenk_legs", 1), ("fenk_torso", 1), ("fenk_head_full", 1)],
            None,
        );
        let talk = talk_near(engine, &mut client, "fenk_fenkenstrain", &[]);
        assert!(talk.said("some arms"), "{:?}", talk.texts);
        assert!(talk.said("Superb!! Those are all the parts I need. Now to sew them together ..."), "{:?}", talk.texts);
        assert_eq!(var(engine, &client, "fenk_quest"), 2);
        for part in ["fenk_arms", "fenk_legs", "fenk_torso", "fenk_head_full"] {
            assert_eq!(held(engine, &client, part), 0, "{part}");
        }
        for bit in 0..4 {
            assert!(flag(engine, &client, bit), "bit {bit}");
        }
        no_errors(engine);
    });
}

#[test]
fn the_needle_and_five_thread_sew_the_body_and_set_stage_three() {
    let _g = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = ready(engine, "fenk_sew", 2);
        kit(engine, &client, &[("needle", 1), ("thread", 5)], None);
        let talk = talk_near(engine, &mut client, "fenk_fenkenstrain", &[]);
        assert!(talk.said("Ah, a needle"), "{:?}", talk.texts);
        assert!(talk.said("Repair the conductor"), "{:?}", talk.texts);
        assert!(talk.said("Soon, a hideous creature lies inanimate"), "a box: {:?}", talk.texts);
        assert_eq!(var(engine, &client, "fenk_quest"), 3);
        assert_eq!(held(engine, &client, "needle"), 0);
        assert_eq!(held(engine, &client, "thread"), 0);
        no_errors(engine);
    });
}

#[test]
fn the_key_opens_the_gate_once_and_the_chest_gives_a_spare() {
    let _g = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = ready(engine, "fenk_gate", 1);
        kit(engine, &client, &[("fenk_mausoleum_key", 1)], None);
        // The gate is a wall: from whichever side of it, bounded tries.
        for (x, z) in [(3510u16, 9956u16), (3510, 9958), (3509, 9957), (3511, 9957)] {
            if flag(engine, &client, 8) || !walkable(x, 0, z) {
                continue;
            }
            engine.harness_telejump(client.pid, x, 0, z);
            settle(engine, &mut client, 3);
            op_loc(engine, &mut client, 1, "fenk_mausoleum_door", (3510, 9957), &[]);
            settle(engine, &mut client, 8);
        }
        assert!(flag(engine, &client, 8), "the gate was passed");
        assert_eq!(held(engine, &client, "fenk_mausoleum_key"), 0);
        engine.harness_telejump(client.pid, 3500, 0, 9966);
        settle(engine, &mut client, 3);
        let chest = op_loc(engine, &mut client, 1, "fenk_chest_open", (3500, 9967), &[]);
        assert!(chest.said("You take a key out of the chest."), "{:?}", chest.texts);
        assert_eq!(held(engine, &client, "fenk_mausoleum_key"), 1);
        no_errors(engine);
    });
}

// Part 3b: the shed key, the brush, the mould, the conductor and the rod.

fn slot_of(engine: &Engine, client: &HarnessClient, obj: &str) -> u16 {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let want = id(engine, "obj", obj);
    let backpack = engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap();
    (0..28u16)
        .find(|&s| backpack.has_at(s, want))
        .unwrap_or_else(|| panic!("{obj} is held"))
}

fn use_on_item(engine: &mut Engine, client: &mut HarnessClient, used: &str, target: &str) -> Conversation {
    let (us, ts) = (slot_of(engine, client, used), slot_of(engine, client, target));
    let (uo, to) = (id(engine, "obj", used), id(engine, "obj", target));
    client.if_button_t(BACKPACK, us, uo, BACKPACK, ts, to);
    watched(engine, client, 4)
}

/// Uses the item in slot 0 on a loc from each walkable tile around it in turn, until `done`.
fn use_on_loc(
    engine: &mut Engine,
    client: &mut HarnessClient,
    obj: &str,
    loc: &str,
    (x, level, z): (u16, u8, u16),
    done: &dyn Fn(&Engine, &HarnessClient) -> bool,
) -> Conversation {
    let mut seen = Conversation::default();
    let (slot, o, l) = (slot_of(engine, client, obj), id(engine, "obj", obj), id(engine, "loc", loc));
    for (dx, dz) in [(0i16, -1i16), (0, 2), (-1, 0), (2, 0), (0, 1), (1, 0), (-1, -1), (2, 2)] {
        if done(engine, client) {
            break;
        }
        let (ax, az) = (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz));
        if !walkable(ax, level, az) {
            continue;
        }
        engine.harness_telejump(client.pid, ax, level, az);
        settle(engine, client, 3);
        client.op_loc_t(x, z, l, BACKPACK, slot, o);
        watch(engine, client, 8, &mut seen);
    }
    seen
}

/// Ticks, keeping the box lines and chat lines shown.
fn watch(engine: &mut Engine, client: &mut HarnessClient, ticks: usize, seen: &mut Conversation) {
    for _ in 0..ticks {
        engine.tick();
        let packets = client.packets();
        seen.texts.extend(settexts(&packets).into_iter().map(|(_, t)| t));
        seen.messages.extend(HarnessClient::game_messages(&packets).into_iter().map(|(_, m)| m));
    }
}

fn watched(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) -> Conversation {
    let mut seen = Conversation::default();
    watch(engine, client, ticks, &mut seen);
    seen
}

fn chatted(t: &Conversation, line: &str) -> bool {
    t.messages.iter().any(|m| m == line)
}

#[test]
fn the_gardener_hands_over_the_shed_key_after_the_sewing() {
    let _g = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = ready(engine, "fenk_shedkey", 3);
        kit(engine, &client, &[], Some("amulet_of_ghostspeak"));
        let (nid, x, z, level) = npcs(engine, "fenk_gardener_multi_2")[0];
        let tiles: Vec<(u16, u16)> = (1i16..=2)
            .flat_map(|r| [(r, 0), (-r, 0), (0, r), (0, -r), (r, r), (-r, -r), (r, -r), (-r, r)])
            .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
            .filter(|&(ax, az)| walkable(ax, level, az))
            .collect();
        let mut talk = Conversation::default();
        for at in tiles {
            engine.harness_telejump(client.pid, at.0, level, at.1);
            settle(engine, &mut client, 2);
            talk_to(&mut client, nid);
            talk = converse(engine, &mut client, &["Do you know where the key to the shed is?"], 12);
            if !talk.texts.is_empty() {
                assert!(engine.harness_player(client.pid).is_some(), "player gone: {:?} {:?}", talk.texts, talk.messages);
                let more = converse(engine, &mut client, &[], 60);
                talk.texts.extend(more.texts);
                break;
            }
        }
        assert!(engine.harness_player(client.pid).is_some(), "player gone: {:?} {:?} npc {:?} stage {}", talk.texts, talk.messages, (x, z, level), 0);
        assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
        assert!(talk.said("Got it right 'ere in my pocket"), "{:?}", talk.texts);
        assert_eq!(held(engine, &client, "fenk_shed_key"), 1, "{:?}", talk.texts);
        no_errors(engine);
    });
}

#[test]
fn the_canes_and_wire_build_the_brush_and_it_casts_the_mould_at_the_fireplace() {
    let _g = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = ready(engine, "fenk_brush", 3);
        kit(
            engine,
            &client,
            &[
                ("fenk_brush0", 1),
                ("fenk_cane", 1),
                ("fenk_cane", 1),
                ("fenk_cane", 1),
                ("bronzecraftwire", 1),
                ("bronzecraftwire", 1),
                ("bronzecraftwire", 1),
            ],
            None,
        );
        for (n, brush) in ["fenk_brush1", "fenk_brush2", "fenk_brush3"].into_iter().enumerate() {
            let t = use_on_item(engine, &mut client, "fenk_cane", &format!("fenk_brush{n}"));
            assert!(chatted(&t, "You attach the cane to the brush."), "{:?}", t.messages);
            assert_eq!(held(engine, &client, brush), 1, "{brush}");
        }
        assert_eq!(held(engine, &client, "fenk_cane"), 0);
        assert_eq!(held(engine, &client, "bronzecraftwire"), 0);
        // Slot 0 holds the brush; the fireplace on the first floor's west side.
        let swept = use_on_loc(engine, &mut client, "fenk_brush3", "fenk_fireplace", (3544, 1, 3555), &|e, c| {
            held(e, c, "fenk_lightning_mould") == 1
        });
        assert_eq!(held(engine, &client, "fenk_lightning_mould"), 1);
        assert!(chatted(&swept, "You give the chimney a jolly good clean out."), "{:?}", swept.messages);
        assert!(swept.said("A lightning conductor mould falls down out of the chimney."), "{:?}", swept.texts);
        let slot = slot_of(engine, &client, "fenk_brush3");
        let (brush, place) = (id(engine, "obj", "fenk_brush3"), id(engine, "loc", "fenk_fireplace"));
        client.op_loc_t(3544, 3555, place, BACKPACK, slot, brush);
        let again = watched(engine, &mut client, 8);
        assert!(chatted(&again, "Nothing interesting happens."), "{:?}", again.messages);
        assert_eq!(held(engine, &client, "fenk_lightning_mould"), 1);
        no_errors(engine);
    });
}

#[test]
fn a_silver_bar_on_the_furnace_casts_the_conductor_from_the_mould() {
    let _g = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = ready(engine, "fenk_cast", 3);
        kit(engine, &client, &[("silver_bar", 1), ("fenk_lightning_mould", 1)], None);
        engine.harness_telejump(client.pid, 3226, 0, 3255);
        settle(engine, &mut client, 3);
        let (bar, furnace) = (id(engine, "obj", "silver_bar"), TypeId::from_int(45310));
        client.op_loc_t(3226, 3256, furnace, BACKPACK, 0, bar);
        settle(engine, &mut client, 6);
        let button = (438 << 16) | 37;
        let xp = engine.harness_player_mut(client.pid).unwrap().stats.xp[12];
        client.if_button(1, button, 0xFFFF, TypeId::NULL);
        settle(engine, &mut client, 10);
        assert_eq!(held(engine, &client, "fenk_conductor"), 1);
        assert_eq!(held(engine, &client, "silver_bar"), 0);
        assert_eq!(engine.harness_player_mut(client.pid).unwrap().stats.xp[12] - xp, 500);
        no_errors(engine);
    });
}

#[test]
fn the_conductor_needs_crafting_20_and_make_x_asks_how_many() {
    let _g = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = ready(engine, "fenk_castx", 3);
        kit(engine, &client, &[("fenk_lightning_mould", 1), ("silver_bar", 1), ("silver_bar", 1), ("silver_bar", 1)], None);
        let (bar, furnace) = (id(engine, "obj", "silver_bar"), TypeId::from_int(45310));
        let button = (438 << 16) | 37;
        engine.harness_player_mut(client.pid).unwrap().stats.levels[12] = 19;
        engine.harness_telejump(client.pid, 3226, 0, 3255);
        settle(engine, &mut client, 3);
        client.op_loc_t(3226, 3256, furnace, BACKPACK, 1, bar);
        settle(engine, &mut client, 6);
        client.if_button(1, button, 0xFFFF, TypeId::NULL);
        let low = watched(engine, &mut client, 6);
        assert_eq!(held(engine, &client, "fenk_conductor"), 0, "{:?}", low.texts);
        engine.harness_player_mut(client.pid).unwrap().stats.levels[12] = 20;
        engine.harness_telejump(client.pid, 3226, 0, 3254);
        settle(engine, &mut client, 3);
        engine.harness_telejump(client.pid, 3226, 0, 3255);
        settle(engine, &mut client, 3);
        client.op_loc_t(3226, 3256, furnace, BACKPACK, 1, bar);
        settle(engine, &mut client, 6);
        client.if_button(4, button, 0xFFFF, TypeId::NULL);
        settle(engine, &mut client, 3);
        client.resume_p_countdialog(2);
        settle(engine, &mut client, 6);
        assert_eq!(held(engine, &client, "fenk_conductor"), 2);
        assert_eq!(held(engine, &client, "silver_bar"), 1);
        no_errors(engine);
    });
}

#[test]
fn the_conductor_on_the_broken_rod_repairs_it_and_sets_stage_four() {
    let _g = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = ready(engine, "fenk_rod", 3);
        kit(engine, &client, &[("fenk_conductor", 1)], None);
        let repair = use_on_loc(engine, &mut client, "fenk_conductor", "fenk_conductor_broken", (3548, 2, 3536), &|e, c| {
            var(e, c, "fenk_quest") == 4
        });
        assert_eq!(var(engine, &client, "fenk_quest"), 4);
        assert!(flag(engine, &client, 10), "fenk_conductor_repaired");
        assert!(repair.said("not one moment too soon"), "a box: {:?}", repair.texts);
        assert_eq!(held(engine, &client, "fenk_conductor"), 0);
        no_errors(engine);
    });
}

#[test]
fn the_shed_door_needs_the_key_and_the_cupboard_and_canes_give_their_parts() {
    let _g = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = ready(engine, "fenk_shed", 3);
        engine.harness_telejump(client.pid, 3551, 0, 3563);
        settle(engine, &mut client, 3);
        let cane = op_loc(engine, &mut client, 1, "fenk_canepile", (3551, 3564), &[]);
        assert!(chatted(&cane, "You take a garden cane from the pile."), "{:?}", cane.messages);
        assert_eq!(held(engine, &client, "fenk_cane"), 1);
        engine.harness_telejump(client.pid, 3547, 0, 3563);
        settle(engine, &mut client, 3);
        op_loc(engine, &mut client, 1, "fenk_broomcupboard", (3546, 3563), &[]);
        settle(engine, &mut client, 8);
        let found = op_loc(engine, &mut client, 2, "fenk_broomcupboard_open", (3546, 3563), &[]);
        assert!(found.said("You find a garden brush in the cupboard."), "{:?}", found.texts);
        assert_eq!(held(engine, &client, "fenk_brush0"), 1);
        no_errors(engine);
    });
}

/// Thieving experience, in tenths.
fn thieving_xp(engine: &mut Engine, client: &HarnessClient) -> i32 {
    engine.harness_player_mut(client.pid).unwrap().stats.xp[17]
}

/// `OPNPC3` (Pickpocket) on Dr. Fenkenstrain, and what it shows.
fn pickpocket(engine: &mut Engine, client: &mut HarnessClient) -> Conversation {
    pickpocket_at(engine, client, "fenk_fenkenstrain")
}

fn pickpocket_at(engine: &mut Engine, client: &mut HarnessClient, npc: &str) -> Conversation {
    let (nid, x, z, level) = npcs(engine, npc)[0];
    // A walkable tile beside him can be behind a wall (the tower is small): take the first
    // one the pick works from.
    let mut last = Conversation::default();
    for (dx, dz) in [(1i16, 0i16), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, -1), (1, -1), (-1, 1)] {
        let at = (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz));
        if !walkable(at.0, level, at.1) {
            continue;
        }
        engine.harness_telejump(client.pid, at.0, level, at.1);
        settle(engine, client, 2);
        client.op_npc(3, nid);
        // Not `shown`: the reward scroll is no chat box, and waiting for one idles the client out.
        last = watched(engine, client, 8);
        if !chatted(&last, "I can't reach that!") {
            break;
        }
    }
    last
}

#[test]
fn fenkenstrain_hands_over_the_tower_key_and_asks_for_the_creature_dead() {
    let _g = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = ready(engine, "fenk_towerkey", 4);
        let talk = talk_near(engine, &mut client, "fenk_fenkenstrain", &[]);
        assert!(talk.said("Destroy it!!!"), "{:?}", talk.texts);
        assert_eq!(var(engine, &client, "fenk_quest"), 5);
        assert_eq!(held(engine, &client, "fenk_tower_key"), 1);
        let again = talk_near(engine, &mut client, "fenk_fenkenstrain", &[]);
        assert!(again.said("Not yet."), "{:?}", again.texts);
        assert_eq!(var(engine, &client, "fenk_quest"), 5);
        assert_eq!(held(engine, &client, "fenk_tower_key"), 1);
        no_errors(engine);
    });
}

#[test]
fn the_tower_door_is_locked_without_the_key() {
    let _g = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = ready(engine, "fenk_towerdoor", 5);
        engine.harness_telejump(client.pid, 3548, 1, 3552);
        settle(engine, &mut client, 3);
        op_loc(engine, &mut client, 1, "fenk_tower_door", (3548, 3551), &[]);
        let pack = format!(
            "{}/../../../{}/pack/loc.pack",
            env!("CARGO_MANIFEST_DIR"),
            rs_pack::CONTENT_DIR
        );
        let door: u16 = std::fs::read_to_string(pack)
            .expect("loc.pack")
            .lines()
            .find_map(|l| l.strip_suffix("=fenk_tower_door"))
            .and_then(|id| id.parse().ok())
            .expect("fenk_tower_door id");
        let zone = engine.zones.zone(3548, 1, 3551).expect("zone");
        assert!(
            zone.get_loc(3548, 3551, TypeId::from(door)).is_some(),
            "the shut door was opened without the key"
        );
        no_errors(engine);
    });
}

#[test]
fn the_creature_tells_the_truth_and_names_the_ring() {
    let _g = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = ready(engine, "fenk_truth", 5);
        let talk = talk_near(engine, &mut client, "fenk_creature", &[]);
        assert!(talk.said("Rologarth"), "{:?}", talk.texts);
        assert_eq!(var(engine, &client, "fenk_quest"), 6);
        let again = talk_near(engine, &mut client, "fenk_creature", &[]);
        assert!(again.said("Ring of Charos from him"), "{:?}", again.texts);
        let doctor = talk_near(engine, &mut client, "fenk_fenkenstrain", &[]);
        assert!(doctor.said("through working for you"), "{:?}", doctor.texts);
        assert_eq!(var(engine, &client, "fenk_quest"), 6);
        no_errors(engine);
    });
}

#[test]
fn the_pickpocket_waits_for_the_truth_and_thieving_25() {
    let _g = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = ready(engine, "fenk_nopick", 5);
        let early = pickpocket(engine, &mut client);
        assert!(early.said("What do you think"), "{:?}", early.texts);
        assert_eq!(held(engine, &client, "ring_of_charos"), 0);
        set_var(engine, &client, "fenk_quest", 6);
        let player = engine.harness_player_mut(client.pid).unwrap();
        player.stats.levels[17] = 24;
        player.stats.base_levels[17] = 24;
        let low = pickpocket(engine, &mut client);
        assert!(low.said("What do you think"), "{:?}", low.texts);
        assert_eq!(held(engine, &client, "ring_of_charos"), 0);
        assert_eq!(var(engine, &client, "fenk_quest"), 6);
        no_errors(engine);
    });
}

#[test]
fn picking_the_ring_of_charos_completes_the_quest_with_its_rewards() {
    let _g = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = ready(engine, "fenk_done", 6);
        let xp = thieving_xp(engine, &client);
        let scroll = pickpocket(engine, &mut client);
        assert_eq!(var(engine, &client, "fenk_quest"), 8);
        assert_eq!(held(engine, &client, "ring_of_charos"), 1);
        assert_eq!(thieving_xp(engine, &client) - xp, 10_000);
        assert!(chatted(&scroll, "You steal the Ring of Charos from Fenkenstrain."), "{:?}", scroll.messages);
        assert!(chatted(&scroll, "Congratulations!! Quest complete!"), "{:?}", scroll.messages);
        for line in [
            "You have completed Creature of Fenkenstrain!",
            "2 Quest Points",
            "Ring of Charos",
            "1000 Thieving XP",
        ] {
            assert!(scroll.texts.iter().any(|t| t == line), "{line}: {:?}", scroll.texts);
        }
        no_errors(engine);
    });
}

#[test]
fn after_the_quest_rologarth_the_doctor_and_the_gardener_have_new_lines() {
    let _g = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = ready(engine, "fenk_after", 8);
        let lord = talk_near(engine, &mut client, "fenk_creature_released", &[]);
        assert!(lord.said("How goes it, friend?"), "{:?}", lord.texts);
        let doctor = talk_near(engine, &mut client, "fenk_fenkenstrain_in_tower", &[]);
        assert!(doctor.said("theyrecomingtogetme"), "{:?}", doctor.texts);
        kit(engine, &client, &[], Some("amulet_of_ghostspeak"));
        let ghost = talk_near(engine, &mut client, "fenk_gardener_multi_2", &[]);
        assert!(ghost.said("Same as ever"), "{:?}", ghost.texts);
        assert_eq!(var(engine, &client, "fenk_quest"), 8);
        no_errors(engine);
    });
}

#[test]
fn a_lost_ring_of_charos_is_picked_from_him_again_in_the_tower() {
    let _g = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = ready(engine, "fenk_lostring", 8);
        let xp = thieving_xp(engine, &client);
        let t = pickpocket_at(engine, &mut client, "fenk_fenkenstrain_in_tower");
        assert_eq!(held(engine, &client, "ring_of_charos"), 1, "{:?}", t.messages);
        pickpocket_at(engine, &mut client, "fenk_fenkenstrain_in_tower");
        assert_eq!(held(engine, &client, "ring_of_charos"), 1, "one at a time");
        assert_eq!(thieving_xp(engine, &client), xp);
        no_errors(engine);
    });
}

#[test]
fn the_easternmost_tombstone_takes_the_star_amulet_and_leads_down() {
    let _g = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = ready(engine, "fenk_tomb", 1);
        kit(engine, &client, &[("fenk_star_amulet", 1)], None);
        let used = use_on_loc(engine, &mut client, "fenk_star_amulet", "fenk_coffin", (3578, 0, 3527), &|_, _| false);
        assert!(used.said("The star amulet fits exactly into the depression on the coffin lid."), "{:?} {:?}", used.texts, used.messages);
        op_loc(engine, &mut client, 1, "fenk_coffin", (3578, 3527), &[]);
        settle(engine, &mut client, 6);
        let at = engine.harness_player(client.pid).unwrap().pathing.coord;
        assert_eq!((at.x(), at.z()), (3577, 9927));
        no_errors(engine);
    });
}

#[test]
fn the_big_experiment_is_left_alone_by_a_player_who_holds_its_key() {
    let _g = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = ready(engine, "fenk_spare", 1);
        kit(engine, &client, &[("fenk_mausoleum_key", 1)], None);
        let (nid, x, z, level) = npcs(engine, "fenk_experiment_1")[0];
        let at = [(2i16, 0i16), (-1, 0), (0, 2), (0, -1)]
            .into_iter()
            .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
            .find(|&(ax, az)| walkable(ax, level, az))
            .expect("a tile beside the experiment");
        engine.harness_telejump(client.pid, at.0, level, at.1);
        settle(engine, &mut client, 2);
        client.op_npc(2, nid);
        let t = watched(engine, &mut client, 6);
        assert!(chatted(&t, "You don't have the heart to kill the poor creature again."), "{:?}", t.messages);
        no_errors(engine);
    });
}

#[test]
fn winding_the_clock_drops_a_letter_to_read() {
    let _g = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = ready(engine, "fenk_clockw", 1);
        engine.harness_telejump(client.pid, 3540, 1, 3544);
        settle(engine, &mut client, 3);
        let t = op_loc(engine, &mut client, 1, "fenk_clock", (3540, 3545), &[]);
        assert!(t.said("As you wind the old clock a letter falls out."), "{:?} {:?}", t.texts, t.messages);
        assert_eq!(held(engine, &client, "fenk_letter"), 1);
        no_errors(engine);
    });
}
