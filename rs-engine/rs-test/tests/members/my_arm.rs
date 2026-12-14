//! My Arm's Big Adventure at 647 (`quests/quest_my_arm`), part 1: the start with Burntmeat,
//! My Arm's kitchen talk, the Death Plateau cauldron's lump, and the lump handed over. The
//! stage numbers between the cache's 10 and 320 are the build's own (quest_my_arm.constant).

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

const AGREED: i32 = 20;
const FETCH_LUMP: i32 = 30;
const HAS_LUMP: i32 = 40;
const ON_ROOF: i32 = 60;
const EADGAR_COMPLETE: i32 = 110;
const JUNGLEPOTION_COMPLETE: i32 = 12;
/// Cache 786's map: the Death Plateau cauldron (l44_56 0 41 6).
const CAULDRON: (u16, u16) = (2857, 3590);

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

fn watch(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) -> Conversation {
    let mut t = Conversation::default();
    for _ in 0..ticks {
        engine.cycle();
        let packets = client.packets();
        t.texts
            .extend(settexts(&packets).into_iter().map(|(_, text)| text));
        t.messages.extend(
            HarnessClient::game_messages(&packets)
                .into_iter()
                .map(|(_, m)| m),
        );
    }
    t
}

/// `OPLOC1` on a loc, and what the chat is told over `ticks`.
fn search(
    engine: &mut Engine,
    client: &mut HarnessClient,
    loc: &str,
    (x, z): (u16, u16),
    ticks: usize,
) -> Conversation {
    let loc = id(engine, "loc", loc);
    let mut p = ClientPacket::new();
    p.p2_alt1(z as i32)
        .p2_alt1(loc.int())
        .p1(0)
        .p2_alt2(x as i32);
    client.send(ClientProt::OpLoc1, &p.finish());
    watch(engine, client, ticks)
}

/// Uses the backpack's `obj` on a loc (`OPLOCT`: `p2_alt2(obj) p2_alt2(slot) p2(z)
/// p4_alt2(component) p2_alt2(x) p1_alt1(ctrl) p2_alt1(loc)`), and what the chat is told over
fn about((x, z): (u16, u16), level: u8) -> Vec<(u16, u16)> {
    let mut tiles: Vec<(i16, i16)> = (-2i16..=2)
        .flat_map(|dx| (-2i16..=2).map(move |dz| (dx, dz)))
        .filter(|&(dx, dz)| (dx, dz) != (0, 0))
        .collect();
    tiles.sort_by_key(|&(dx, dz)| dx.abs() + dz.abs());
    tiles
        .into_iter()
        .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
        .filter(|&(ax, az)| walkable(ax, level, az))
        .collect()
}

/// An op on a loc from each tile about it in turn, until it is reached; then its boxes.

fn set_varpbit(engine: &mut Engine, client: &HarnessClient, name: &str, value: u32) {
    let id = engine.cache.varpbits.get_by_debugname(name).unwrap().id;
    let bit = engine.cache.varpbits.get_by_id(id).unwrap();
    let (basevar, start) = (bit.basevar, u32::from(bit.start_bit));
    let width = u32::from(bit.end_bit - bit.start_bit) + 1;
    let mask = (((1u64 << width) - 1) as u32) << start;
    let player = engine.harness_player_mut(client.pid).unwrap();
    let old = player.vars.get(basevar).as_int() as u32;
    player.vars.set(
        basevar,
        VarValue::Int(((old & !mask) | (value << start)) as i32),
    );
}

fn varpbit(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let bit = engine.cache.varpbits.get_by_debugname(name).unwrap();
    let raw = engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(bit.basevar)
        .as_int() as u32;
    let width = u32::from(bit.end_bit - bit.start_bit) + 1;
    ((raw >> bit.start_bit) & (((1u64 << width) - 1) as u32)) as i32
}

fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    varpbit(engine, client, "myarm")
}

fn login(engine: &mut Engine, name: &str, stage: i32, eligible: bool) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    set_var(engine, &client, "eadgar_quest", EADGAR_COMPLETE);
    set_var(engine, &client, "junglepotion", JUNGLEPOTION_COMPLETE);
    if eligible {
        // The Feud's 28 and Tai Bwo Wannai's 60% favour (the cache's varpbits).
        set_varpbit(engine, &client, "feud_var", 28);
        set_varpbit(engine, &client, "favour_percentage", 60);
    }
    set_varpbit(engine, &client, "myarm", stage as u32);
    client
}

/// 10 Woodcutting (skill 8) and 29 Farming (skill 19): given 99 each.
fn levelled(engine: &mut Engine, client: &HarnessClient) {
    let player = engine.harness_player_mut(client.pid).unwrap();
    for skill in [8usize, 19] {
        player.stats.levels[skill] = 99;
        player.stats.base_levels[skill] = 99;
        player.stats.xp[skill] = 130_344_310;
    }
}

/// Burntmeat is on level 1 of the stronghold's kitchen; My Arm stands beside him.
#[test]
fn burntmeat_starts_the_quest_and_my_arm_sends_to_the_plateau() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ma_start", 0, true);
        levelled(engine, &client);
        let t = talk_near(
            engine,
            &mut client,
            "eadgar_troll_chief_cook",
            &["What do you want now?", "Alright, I'll lend him a hand."],
        );
        assert!(t.said("You gonna help My Arm grow goutweed."), "{:?}", t.texts);
        assert_eq!(stage(engine, &client), AGREED);

        // My Arm, in the kitchen, sends the player for the lump.
        let t = talk_near(engine, &mut client, "myarm_multi_kitchen", &[]);
        assert!(
            t.said("You go to Death Plateau and search da big cooking pot for da goutweedy lump!"),
            "{:?}",
            t.texts
        );
        assert_eq!(stage(engine, &client), FETCH_LUMP);

        // Death Plateau's cauldron gives the lump.
        let mut got = false;
        for at in about(CAULDRON, 0) {
            tele(engine, &mut client, at, 0);
            search(engine, &mut client, "death_troll_cauldron", CAULDRON, 6);
            if held(engine, &client, "myarm_lump") == 1 {
                got = true;
                break;
            }
        }
        assert!(got, "the cauldron gives the lump");
        assert_eq!(stage(engine, &client), HAS_LUMP);

        // Handing it to My Arm takes it and leads to the roof.
        let t = talk_near(engine, &mut client, "myarm_multi_kitchen", &[]);
        assert!(t.said("Yep, it tasting like goutweed too."), "{:?}", t.texts);
        assert_eq!(held(engine, &client, "myarm_lump"), 0);
        assert_eq!(stage(engine, &client), ON_ROOF);
        no_errors(engine);
    });
}
