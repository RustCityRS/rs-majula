//! Mourning's End Part II at 647 (`quests/quest_mourning2`), part 1: Arianwyn's news, the Head
//! Mourner's offer and key, the excavation site, the dead dig team, Edern's journal and the
//! report back.

#![cfg(all(since_647, before_742))]

use crate::client_packet;
use rs_util::Nid;

use client_packet::ClientPacket;
use rs_engine::Engine;
use rs_engine::counters::{self, COUNTERS};
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::names::{BACKPACK, com};
use rs_test::runner;
use rs_test::talk::{Conversation, converse, settexts};
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const ARIANWYN: (u16, u16) = (2352, 3172);
const MOURNER: (u16, u16) = (2044, 4628);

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
        engine.tick();
    }
    client.packets();
}

fn coord(engine: &Engine, client: &HarnessClient) -> (u16, u16) {
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    (c.x(), c.z())
}

/// `OPLOC1` (`p2_alt1(z) p2_alt1(loc) p1(ctrl) p2_alt2(x)`) or `OPLOC2` (`p2_alt1(loc)
/// p1_alt2(ctrl) p2_alt2(z) p2_alt3(x)`) on a loc, taking `choices`.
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

fn slot_of(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let o = id(engine, "obj", name);
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    let player = engine.harness_player(client.pid).unwrap();
    let inv = player.invs.get(&inv).unwrap();
    (0..28)
        .find(|&s| inv.has_at(s, o))
        .unwrap_or_else(|| panic!("{name} is held")) as i32
}

/// Ops the spawned npc `name` from the tile west of `at`.
fn op_at(
    engine: &mut Engine,
    client: &mut HarnessClient,
    op: u8,
    name: &str,
    at: (u16, u16),
    choices: &[&str],
) -> Conversation {
    let nid = npcs(engine, name)
        .into_iter()
        .min_by_key(|&(_, x, z, _)| x.abs_diff(at.0) + z.abs_diff(at.1))
        .unwrap_or_else(|| panic!("{name} is spawned"))
        .0;
    tele(engine, client, (at.0 - 1, at.1), 0);
    client.op_npc(op, nid);
    shown(engine, client, choices)
}

fn says(t: &Conversation, line: &str) {
    assert!(t.said(line), "{line:?} in {:?} (chat {:?})", t.texts, t.messages);
}

/// `mourning_quest_main`, varbit on bits 0-7 of `mourning_quest_part2`.
fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    var(engine, client, "mourning_quest_part2") & 0xff
}

fn arianwyn(engine: &mut Engine, client: &mut HarnessClient) -> Conversation {
    op_at(engine, client, 1, "wtl_arianwyn_0", ARIANWYN, &[])
}

fn mourner(engine: &mut Engine, client: &mut HarnessClient) -> Conversation {
    op_at(engine, client, 1, "head_mourner_2372", MOURNER, &[])
}

fn desk(engine: &mut Engine, client: &mut HarnessClient, choices: &[&str]) -> Conversation {
    tele(engine, client, (2043, 4628), 0);
    op_loc(engine, client, 1, "mourning_office_table", (2043, 4629), choices)
}

fn door(engine: &mut Engine, client: &mut HarnessClient) {
    op_loc(engine, client, 1, "mourner_hideout_door4", (2034, 4636), &[]);
    settle(engine, client, 4);
}

fn search(
    engine: &mut Engine,
    client: &mut HarnessClient,
    loc: &str,
    at: (u16, u16),
    from: (u16, u16),
) -> Conversation {
    tele(engine, client, from, 0);
    op_loc(engine, client, 1, loc, at, &[])
}

/// Walks west along the tunnel and reads whatever boxes the walk opens.
fn walk_to_bodies(engine: &mut Engine, client: &mut HarnessClient) -> Vec<String> {
    tele(engine, client, (1946, 4639), 0);
    client.move_gameclick(1940, 4639);
    let mut texts: Vec<String> = Vec::new();
    for _ in 0..40 {
        engine.tick();
        texts.extend(settexts(&client.packets()).into_iter().map(|(_, t)| t));
        if !texts.is_empty() {
            break;
        }
    }
    if !texts.is_empty() {
        texts.extend(converse(engine, client, &[], 400).texts);
    }
    texts
}

#[test]
fn head_mourner_sends_the_player_to_the_dead_dig_team() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let _ = engine.script_errors.take();
        engine.harness_reset();
        let errors_before = counters::get(&COUNTERS.script_errors);
        let mut client = engine.harness_login_returning("mourning2").expect("login");
        let client = &mut client;
        settle(engine, client, 10);
        let qp = var(engine, client, "qp");

        // Without Part I the Head Mourner has nothing to offer.
        let t = mourner(engine, client);
        assert!(!t.said("Accept Quest") && !t.said("missing"), "{:?}", t.texts);
        assert_eq!(stage(engine, client), 0);
        assert_eq!(held(engine, client, "mourning_excavation_key"), 0);

        set_var(engine, client, "varplayer_517", 8);

        // Before Arianwyn's news there is no task either.
        mourner(engine, client);
        assert_eq!(stage(engine, client), 0);

        let t = arianwyn(engine, client);
        says(&t, "Dear Seren no.");
        assert_ne!(var(engine, client, "mourning_quest_part2") & (1 << 13), 0);

        let t = mourner(engine, client);
        says(&t, "Do you have the key to the excavation site yet?");
        says(&t, "Good Luck!");
        assert_eq!(stage(engine, client), 10);
        assert_eq!(held(engine, client, "mourning_excavation_key"), 1);

        let t = mourner(engine, client);
        says(&t, "Any news yet on our missing dig team?");
        assert_eq!(held(engine, client, "mourning_excavation_key"), 1);

        // The door needs the key from the basement side.
        let t = desk(engine, client, &["Take a tarnished key."]);
        says(&t, "You take one of the tarnished keys.");
        assert_eq!(held(engine, client, "mourning_gnome_key"), 1);

        tele(engine, client, (2034, 4636), 0);
        door(engine, client);
        assert_eq!(coord(engine, client), (2033, 4636));
        tele(engine, client, (2033, 4636), 0);
        door(engine, client);
        assert_eq!(coord(engine, client), (2034, 4636));

        // The cut scene, once.
        let texts = walk_to_bodies(engine, client);
        assert!(
            texts.iter().any(|t| t.contains("this looks like the digteam")),
            "{texts:?}"
        );
        assert_eq!(stage(engine, client), 20);
        assert!(walk_to_bodies(engine, client).is_empty());

        let t = search(engine, client, "mourning_dead_guard2", (1924, 4639), (1925, 4639));
        assert!(
            t.messages.iter().any(|m| m == "The man died with nothing."),
            "{:?}",
            t.messages
        );

        let t = search(engine, client, "mourning_dead_guard1", (1925, 4642), (1925, 4641));
        assert!(
            t.messages.iter().any(|m| m == "You find a colour wheel and a journal.")
                || t.said("You find a colour wheel and a journal."),
            "{:?} {:?}",
            t.texts,
            t.messages
        );
        assert_eq!(held(engine, client, "mourning_colour_wheel"), 1);
        assert_eq!(held(engine, client, "mourning_ederns_journal"), 1);

        let slot = slot_of(engine, client, "mourning_ederns_journal") as u16;
        let journal = id(engine, "obj", "mourning_ederns_journal");
        client.if_button(1, BACKPACK, slot, journal);
        let mut texts = Vec::new();
        for _ in 0..3 {
            engine.tick();
            texts.extend(settexts(&client.packets()).into_iter().map(|(_, t)| t));
        }
        assert!(texts.iter().any(|t| t.contains("I start this")), "{texts:?}");

        let t = arianwyn(engine, client);
        says(&t, "see what I can do.");
        assert_eq!(stage(engine, client), 30);
        assert_eq!(var(engine, client, "qp"), qp);

        // The quest list row opens the journal.
        client.if_button(1, com("questlist_v4:quests"), 77, TypeId::NULL);
        let mut titles = Vec::new();
        for _ in 0..3 {
            engine.tick();
            titles.extend(settexts(&client.packets()).into_iter().map(|(_, t)| t));
        }
        assert!(
            titles.iter().any(|t| t.contains("Mourning's Ends Part II")),
            "{titles:?}"
        );
        assert_eq!(counters::get(&COUNTERS.script_errors), errors_before);
        no_errors(engine);
    });
}
