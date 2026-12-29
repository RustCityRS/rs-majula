//! Enakhra's Lament at 647 (`quests/quest_enakhras_lament`). Stages are the cache's own
//! `enakh_quest` (bits 0-6 of `enakh_quest_expositbits`): 0 not started, 10 started, 70 complete
//! (`all.quest` masterquestvarpbit 10..70); the npc multinpcs switch at 40/50/60/65.
//! Lines are the runescape.wiki "Transcript:Enakhra's Lament" at oldid=9179113 (2013).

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



const BACKPACK: i32 = 149 << 16;
const QUEST_MASK: i32 = 0x7f;
const STARTED: i32 = 10;
const LAZIM: &str = "enakh_lazim_statue_east_multinpc";

fn quest(engine: &Engine, client: &HarnessClient) -> i32 {
    var(engine, client, "enakh_quest_expositbits") & QUEST_MASK
}

/// Bits `lo..=hi` of `enakh_varbits` / `enakh_quest_expositbits`.
fn bits(engine: &Engine, client: &HarnessClient, varp: &str, lo: u32, hi: u32) -> i32 {
    (var(engine, client, varp) >> lo) & ((1 << (hi - lo + 1)) - 1)
}

fn set_quest(engine: &mut Engine, client: &HarnessClient, stage: i32) {
    let v = (var(engine, client, "enakh_quest_expositbits") & !QUEST_MASK) | stage;
    set_var(engine, client, "enakh_quest_expositbits", v);
}

fn login(engine: &mut Engine, name: &str, stage: i32) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    set_quest(engine, &client, stage);
    client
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

/// Uses the backpack obj `used` on the backpack obj `target` (`IF_BUTTONT`).
fn use_on_obj(engine: &mut Engine, client: &mut HarnessClient, used: &str, target: &str) {
    let (us, ts) = (
        slot_of(engine, client, used),
        slot_of(engine, client, target),
    );
    let (uo, to) = (id(engine, "obj", used), id(engine, "obj", target));
    let mut p = ClientPacket::new();
    p.p4(BACKPACK)
        .p2_alt1(ts)
        .p2_alt1(us)
        .p2_alt2(uo.int())
        .p4_alt1(BACKPACK)
        .p2(to.int());
    client.send(ClientProt::IfButtonT, &p.finish());
    settle(engine, client, 3);
}

fn seen(t: &Conversation, line: &str) {
    assert!(t.said(line), "wiki has {line:?}; {:?}", t.texts);
}

/// The sculptor's request: Lazim asks, the player agrees, and the quest starts.
#[test]
fn lazim_asks_for_a_statue() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "enak_start", 0);
        let t = talk_near(
            engine,
            &mut client,
            LAZIM,
            &[
                "Why, what's the matter?",
                "So, what would you need my help with?",
                "Of course! You'll have to explain it to me as you go along, but count me in.",
                "What should I be doing to make your statue?",
                "Okay, I'll get on with it.",
            ],
        );
        seen(&t, "Ah, an adventurer. Could you spare some of your time to help me?");
        seen(&t, "Excellent.");
        assert_eq!(quest(engine, &client), STARTED);
        no_errors(engine);
    });
}

/// Handing over 10 + 10 + 10 + 2 kg of sandstone makes the 32 kg block for the base, which a
/// chisel crafts into the base.
#[test]
fn sandstone_to_thirty_two_kilos_makes_the_base() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "enak_base", STARTED);
        for (slot, name) in [
            "enakh_sandstone_large",
            "enakh_sandstone_large",
            "enakh_sandstone_large",
            "enakh_sandstone_small",
            "chisel",
        ]
        .iter()
        .enumerate()
        {
            give(engine, &client, slot as u16, name);
        }
        let t = talk_near(
            engine,
            &mut client,
            LAZIM,
            &[
                "I have some sandstone for you!",
                "Yes, I have more stone.",
                "Here's a large 10 kg block.",
                "Here's a small 2 kg block.",
            ],
        );
        seen(&t, "That's enough for the base of the statue, certainly. Here you are, adventurer. Now, use a chisel to craft it into a base for the statue.");
        assert_eq!(bits(engine, &client, "enakh_varbits", 22, 28), 32);
        assert_eq!(held(engine, &client, "enakh_sandstone_large"), 0);
        assert_eq!(held(engine, &client, "sandstone__32kg"), 1);
        use_on_obj(engine, &mut client, "chisel", "sandstone__32kg");
        assert_eq!(held(engine, &client, "sandstone_base"), 1);
        assert_eq!(held(engine, &client, "sandstone__32kg"), 0);
        no_errors(engine);
    });
}
