//! Murder Mystery at 647 (`quests/quest_murder`): 289's quest in the 2011 cache's Sinclair
//! mansion. The guard's talk, the scene's weapon, pot and thread, the poison proofs and the
//! accusation with its 2,000 coins and 1,406 Crafting xp (the 2011 wiki, revid 544520).

#![cfg(all(since_647, before_742))]

use rs_util::Nid;
use crate::client_packet;

use client_packet::ClientPacket;
use rs_engine::Engine;
use rs_engine::counters::{self, COUNTERS};
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, settexts, talk_to};
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const CRAFTING: usize = 12;
/// The life points' varp (bit 0 is another's).
const LIFE: u16 = 1240;
/// `^murder_started`, `^murder_complete`.
const STARTED: i32 = 1;
const COMPLETE: i32 = 2;
/// Mapsquare (42,55): the weapon and the pot on the ground, the window, the compost, the hive.
const WEAPON: (u16, u16) = (2746, 3578);
const POT: (u16, u16) = (2747, 3579);
const WINDOW: (u16, u16) = (2748, 3577);
const COMPOST: (u16, u16) = (2730, 3572);
const HIVE: (u16, u16) = (2730, 3559);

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
    set_var(engine, &client, "murderquest", stage);
    client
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
        // (the box's texts are read from the first tick: a menu that opens at once keeps them)
        last = converse(engine, client, choices, 300);
        assert!(last.unanswered.is_none(), "{:?}", last.unanswered);
        if !last.texts.is_empty() {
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
        engine.tick();
    }
    client.packets();
}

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

fn xp(engine: &Engine, client: &HarnessClient, skill: usize) -> i32 {
    engine.harness_player(client.pid).unwrap().stats.xp[skill]
}


fn quest(engine: &Engine, client: &HarnessClient) -> i32 {
    var(engine, client, "murderquest")
}

/// `OPOBJ3` (`p2_alt1(obj) p2_alt2(z) p1(ctrl) p2(x)`) on a ground obj, and what it shows.
fn take(
    engine: &mut Engine,
    client: &mut HarnessClient,
    obj: &str,
    (x, z): (u16, u16),
) -> Conversation {
    let mut p = ClientPacket::new();
    p.p2_alt1(id(engine, "obj", obj).int())
        .p2_alt2(z as i32)
        .p1(0)
        .p2(x as i32);
    client.send(ClientProt::OpObj3, &p.finish());
    shown(engine, client, &[])
}

/// An op 2 on a loc, from the tiles about it in turn until one reaches it.
fn op2(
    engine: &mut Engine,
    client: &mut HarnessClient,
    loc: &str,
    at: (u16, u16),
) -> Conversation {
    let mut last = Conversation::default();
    for near in about(at) {
        tele(engine, client, near, 0);
        last = op_loc(engine, client, 2, loc, at, &[]);
        if !last.texts.is_empty() || !last.messages.is_empty() {
            return last;
        }
    }
    last
}

/// The walkable tiles within two of a tile, nearest first.
fn about((x, z): (u16, u16)) -> Vec<(u16, u16)> {
    let mut tiles: Vec<(i16, i16)> = (-2i16..=2)
        .flat_map(|dx| (-2i16..=2).map(move |dz| (dx, dz)))
        .filter(|&(dx, dz)| (dx, dz) != (0, 0))
        .collect();
    tiles.sort_by_key(|&(dx, dz)| dx.abs() + dz.abs());
    tiles
        .into_iter()
        .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
        .filter(|&(ax, az)| walkable(ax, 0, az))
        .collect()
}

/// An op on a loc (`OPLOC1`/`OPLOC2`), then its boxes taking `choices`.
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
    assert_eq!(op, 2);
    p.p2_alt1(loc.int())
        .p1_alt2(0)
        .p2_alt2(z as i32)
        .p2_alt3(x as i32);
    client.send(ClientProt::OpLoc2, &p.finish());
    shown(engine, client, choices)
}

fn said(t: &Conversation, line: &str) {
    assert!(
        t.said(line) || t.messages.iter().any(|m| m == line),
        "{line:?}; texts {:?}, chat {:?}",
        t.texts,
        t.messages
    );
}

/// The guard takes the player on, and a plain "who did it" with no evidence is turned down.
#[test]
fn the_guard_starts_the_quest_and_turns_down_a_guess() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let errors = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "mm_start", 0);
        let t = talk_near(engine, &mut client, "murderguard", &["Sure, I'll help."]);
        said(&t, "Thanks a lot!");
        assert_eq!(quest(engine, &client), STARTED);
        let sus = var(engine, &client, "murdersus");
        assert!((1..=6).contains(&sus), "a murderer is picked: {sus}");

        let t = talk_near(
            engine,
            &mut client,
            "murderguard",
            &["I know who did it!", "It was an intruder!"],
        );
        said(&t, "That's what we were thinking too.");
        assert_eq!(quest(engine, &client), STARTED);
        no_errors(engine);
        assert_eq!(counters::get(&COUNTERS.script_errors), errors);
    });
}

/// The scene: the knife, the pot and the thread (the window's, in the murderer's colour).
#[test]
fn the_scene_gives_the_knife_the_pot_and_the_thread() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let errors = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "mm_scene", STARTED);
        set_var(engine, &client, "murdersus", 1);
        tele(engine, &mut client, about(WEAPON)[0], 0);
        let t = take(engine, &mut client, "murderweapon", WEAPON);
        said(&t, "This knife doesn't seem sturdy enough to have killed Lord Sinclair.");
        assert_eq!(held(engine, &client, "murderweapon"), 1);
        tele(engine, &mut client, about(POT)[0], 0);
        let t = take(engine, &mut client, "murderpot2", POT);
        said(&t, "It seems like Lord Sinclair was drinking from this before he died.");
        assert_eq!(held(engine, &client, "murderpot2"), 1);

        let t = op2(engine, &mut client, "murderwindow", WINDOW);
        said(&t, "Some thread seems to have been caught on a loose nail on the window.");
        assert_eq!(held(engine, &client, "murderthreadg"), 1, "Anna's thread is green");
        assert_eq!(var(engine, &client, "murder_evidence") & 2, 2);
        no_errors(engine);
        assert_eq!(counters::get(&COUNTERS.script_errors), errors);
    });
}

/// The poison proofs: the murderer's own spot shows no poison, another's smells of it.
#[test]
fn the_poison_proof_is_found_at_the_murderers_spot_only() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let errors = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "mm_poison", STARTED);
        set_var(engine, &client, "murdersus", 2);
        set_var(engine, &client, "murder_poisonproof_progress", 2);
        let t = op2(engine, &mut client, "murdercompost", COMPOST);
        said(&t, "There is a faint smell of poison behind the smell of the compost.");
        assert_eq!(var(engine, &client, "murder_poisonproof_progress"), 2);

        let t = op2(engine, &mut client, "murderhive", HIVE);
        said(&t, "These bees definitely don't seem poisoned at all.");
        assert_eq!(var(engine, &client, "murder_poisonproof_progress"), 3);

        set_var(engine, &client, "murdersus", 1);
        set_var(engine, &client, "murder_poisonproof_progress", 2);
        let t = op2(engine, &mut client, "murdercompost", COMPOST);
        said(&t, "It's certainly clear nobody's used poison here.");
        assert_eq!(var(engine, &client, "murder_poisonproof_progress"), 3);
        no_errors(engine);
        assert_eq!(counters::get(&COUNTERS.script_errors), errors);
    });
}

/// With all three proofs the accusation closes the case: 2,000 coins, 1,406 Crafting xp.
#[test]
fn naming_the_murderer_with_the_proofs_completes_the_quest() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let errors = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "mm_done", STARTED);
        seasoned(engine, &client);
        set_var(engine, &client, "murdersus", 1);
        set_var(engine, &client, "murder_poisonproof_progress", 3);
        set_var(engine, &client, "murder_evidence", 6);
        give(engine, &client, 0, "murderthreadg");
        give(engine, &client, 1, "murderweapon");
        let before = xp(engine, &client, CRAFTING);
        let coins = held(engine, &client, "coins");
        let t = talk_near(engine, &mut client, "murderguard", &["I know who did it!"]);
        said(&t, "Please accept this reward from the family!");
        assert_eq!(quest(engine, &client), COMPLETE);
        assert_eq!(held(engine, &client, "coins") - coins, 2000);
        assert_eq!(xp(engine, &client, CRAFTING) - before, 14060);
        assert_eq!(held(engine, &client, "murderthreadg"), 0);
        assert_eq!(var(engine, &client, "murder_evidence"), 0);
        no_errors(engine);
        assert_eq!(counters::get(&COUNTERS.script_errors), errors);
    });
}

fn no_errors(engine: &mut Engine) {
    let errors = engine.script_errors.take();
    assert!(errors.is_empty(), "no script errors: {errors:?}");
}
