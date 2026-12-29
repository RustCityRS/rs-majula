//! Mourning's End Part I at 647 (`quests/quest_mourning1`), part 1: Eluned's offer, the way
//! into Lletya, the teleport crystal and Arianwyn's briefing. Lines are the 2014 transcript's
//! (rev 12159033), with the later transcript's (rev 37119334) where 2014 has none.

#![cfg(all(since_647, before_742))]

use crate::client_packet;
use rs_util::Nid;

use client_packet::ClientPacket;
use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::names::BACKPACK;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, settexts};
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const ELUNED_HOME: (u16, u16) = (2289, 3145);
const LLETYA: (u16, u16) = (2353, 3171);
const TREES: (u16, u16) = (2305, 3191);
const ACCEPT: &str = "Yes, I should go see him now.";
const DECLINE: &str = "I have a few things to do right now.";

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

fn give(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str, count: u32) {
    let o = id(engine, "obj", name);
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot, o, count);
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

fn eluned(engine: &mut Engine, client: &mut HarnessClient, choices: &[&str]) -> Conversation {
    op_at(engine, client, 1, "roving_female_woodelf", ELUNED_HOME, choices)
}

fn says(t: &Conversation, line: &str) {
    assert!(t.said(line), "{line:?} in {:?} (chat {:?})", t.texts, t.messages);
}

#[test]
fn eluned_takes_the_player_to_arianwyn() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let _ = engine.script_errors.take();
        engine.harness_reset();
        let mut client = engine.harness_login_returning("mourning1").expect("login");
        let client = &mut client;
        settle(engine, client, 10);
        let qp = var(engine, client, "qp");

        // Without the three quests she has nothing to offer.
        let t = eluned(engine, client, &[ACCEPT]);
        assert!(t.texts.is_empty(), "{:?}", t.texts);
        assert_eq!(var(engine, client, "varplayer_517"), 0);
        tele(engine, client, (TREES.0 - 1, TREES.1 + 1), 0);
        let t = op_loc(engine, client, 1, "elf_village_treegate", TREES, &[]);
        assert!(t.messages.iter().any(|m| m == "You can see no way past the trees."), "{:?}", t.messages);

        set_var(engine, client, "chompybird", 65);
        set_var(engine, client, "sheepherderquest", 3);
        set_var(engine, client, "varplayer_402", 6);

        let t = eluned(engine, client, &[DECLINE]);
        says(&t, "I hear you finished consecrating");
        assert_eq!(var(engine, client, "varplayer_517"), 0);

        let t = eluned(engine, client, &[ACCEPT]);
        says(&t, "I have been asked to inform you");
        says(&t, "Thanks a lot Eluned!");
        assert_eq!(var(engine, client, "varplayer_517"), 1);
        assert_eq!(coord(engine, client), LLETYA);
        assert_eq!(held(engine, client, "mourning_teleport_crystal_4"), 1);
        assert_eq!(var(engine, client, "mourning_quest_bits") & 1, 0, "Eluned has gone");

        let t = op_at(engine, client, 1, "wtl_arianwyn_0", (2352, 3172), &[]);
        says(&t, "This is what King Lathas would have you believe.");
        says(&t, "see what I can do.");
        assert_eq!(var(engine, client, "varplayer_517"), 2);
        let t = op_at(engine, client, 1, "wtl_arianwyn_0", (2352, 3172), &[]);
        says(&t, "You want me to infiltrate the Mourners");
        assert_eq!(var(engine, client, "qp"), qp);

        // The crystal: a charge a teleport, down to the tiny crystal.
        for next in [
            "mourning_teleport_crystal_3",
            "mourning_teleport_crystal_2",
            "mourning_teleport_crystal_1",
            "elf_crystal_tiny",
        ] {
            tele(engine, client, ELUNED_HOME, 0);
            let held_now = ["4", "3", "2", "1"]
                .map(|n| format!("mourning_teleport_crystal_{n}"))
                .into_iter()
                .find(|n| held(engine, client, n) == 1)
                .expect("a charged crystal");
            let slot = slot_of(engine, client, &held_now) as u16;
            let obj = id(engine, "obj", &held_now);
            client.if_button(1, BACKPACK, slot, obj);
            settle(engine, client, 8);
            assert_eq!(coord(engine, client), LLETYA);
            assert_eq!(held(engine, client, next), 1, "{next}");
        }

        // Eluned sings three charges back for 750 coins.
        let slot = slot_of(engine, client, "elf_crystal_tiny") as u16;
        give(engine, client, slot, "elf_crystal_tiny", 1);
        give(engine, client, 27, "coins", 750);
        op_at(engine, client, 3, "roving_female_woodelf", ELUNED_HOME, &[]);
        assert_eq!(held(engine, client, "mourning_teleport_crystal_3"), 1);
        assert_eq!(held(engine, client, "coins"), 0);

        // The trees let the player by.
        tele(engine, client, (TREES.0 - 1, TREES.1 + 1), 0);
        op_loc(engine, client, 1, "elf_village_treegate", TREES, &[]);
        settle(engine, client, 4);
        assert_eq!(coord(engine, client), (TREES.0 + 1, TREES.1 + 1));
        no_errors(engine);
    });
}
