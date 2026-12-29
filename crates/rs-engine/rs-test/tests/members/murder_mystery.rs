//! Murder Mystery at 647 (`quests/quest_murder`): 289's quest in the 2011 cache's Sinclair
//! mansion. The guard's talk, the scene's weapon, pot and thread, the poison proofs and the
//! accusation with its 2,000 coins and 1,406 Crafting xp (the 2011 wiki, revid 544520).

#![cfg(all(since_647, before_742))]

use crate::client_packet;

use client_packet::ClientPacket;
use rs_engine::Engine;
use rs_engine::counters::{self, COUNTERS};
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, settexts, talk_to};
use rs_util::Nid;
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

/// The longest a talk is waited for: `converse` sends no keepalive, and a client silent for 100
/// ticks is dropped.
const TALK: usize = 90;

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
/// The backpack's component.
const BACKPACK: i32 = 149 << 16;
/// The grounds' front gate, its left leaf.
const GATE: (u16, u16) = (2741, 3555);
const STAIRS: (u16, u16) = (2736, 3581);
/// The house's doors on each floor (maps/l42_55): the double front door and the posh doors.
const DOORS: [&[(&str, u16, u16)]; 2] = [
    &[
        ("kr_mansion_double_door_l", 2740, 3572),
        ("kr_sin_poshdoor", 2735, 3575),
        ("kr_sin_poshdoor", 2735, 3578),
        ("kr_sin_poshdoor", 2735, 3580),
        ("kr_sin_poshdoor", 2738, 3578),
        ("kr_sin_poshdoor", 2741, 3576),
        ("kr_sin_poshdoor", 2745, 3575),
        ("kr_sin_poshdoor", 2746, 3576),
    ],
    &[
        ("kr_sin_poshdoor", 2735, 3578),
        ("kr_sin_poshdoor", 2735, 3580),
        ("kr_sin_poshdoor", 2736, 3577),
        ("kr_sin_poshdoor", 2740, 3578),
        ("kr_sin_poshdoor", 2744, 3577),
        ("kr_sin_poshdoor", 2745, 3578),
        ("kr_sin_poshdoor", 2745, 3581),
    ],
];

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
        last = converse(engine, client, choices, TALK);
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

/// One tick, with the keepalive a real client sends: a silent one is dropped after 100 ticks.
fn tick(engine: &mut Engine, client: &mut HarnessClient) {
    client.send(ClientProt::NoTimeout, &[]);
    engine.tick();
    assert!(
        engine.harness_player(client.pid).is_some(),
        "the player was logged out"
    );
}

fn settle(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) {
    for _ in 0..ticks {
        tick(engine, client);
    }
    client.packets();
}

fn shown(engine: &mut Engine, client: &mut HarnessClient, choices: &[&str]) -> Conversation {
    let mut first: Vec<String> = Vec::new();
    let mut chat: Vec<String> = Vec::new();
    for _ in 0..40 {
        tick(engine, client);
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
        let more = converse(engine, client, choices, TALK);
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
    click_loc(engine, client, op, loc, (x, z));
    shown(engine, client, choices)
}

/// The click alone.
fn click_loc(
    engine: &Engine,
    client: &mut HarnessClient,
    op: u8,
    loc: &str,
    (x, z): (u16, u16),
) {
    println!("op{op} {loc} ({x}, {z}) from {:?}", at(engine, client));
    let loc = id(engine, "loc", loc);
    let mut p = ClientPacket::new();
    if op == 1 {
        p.p2_alt1(z as i32)
            .p2_alt1(loc.int())
            .p1(0)
            .p2_alt2(x as i32);
        client.send(ClientProt::OpLoc1, &p.finish());
    } else {
        assert_eq!(op, 2);
        p.p2_alt1(loc.int())
            .p1_alt2(0)
            .p2_alt2(z as i32)
            .p2_alt3(x as i32);
        client.send(ClientProt::OpLoc2, &p.finish());
    }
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

fn at(engine: &Engine, client: &HarnessClient) -> (u16, u16, u8) {
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    (c.x(), c.z(), c.y())
}

/// A click on the floor; whether the player got there.
fn walk(engine: &mut Engine, client: &mut HarnessClient, (x, z): (u16, u16)) -> bool {
    client.move_gameclick(x, z);
    for _ in 0..60 {
        tick(engine, client);
        let (px, pz, _) = at(engine, client);
        if (px, pz) == (x, z) {
            break;
        }
    }
    client.packets();
    let (px, pz, _) = at(engine, client);
    (px, pz) == (x, z)
}

/// Opens every door of the player's floor that can be walked to.
fn open_doors(engine: &mut Engine, client: &mut HarnessClient) {
    let level = at(engine, client).2 as usize;
    for _ in 0..2 {
        for &(door, x, z) in DOORS[level] {
            click_loc(engine, client, 1, door, (x, z));
            settle(engine, client, 20);
        }
    }
}

fn unreached(t: &Conversation) -> bool {
    t.messages.iter().any(|m| m == "I can't reach that!")
}

/// Talks to the nearest spawn of an npc on the player's floor, walking there: never moved by
/// the test. Opens the house's doors if it cannot be reached.
fn speak(
    engine: &mut Engine,
    client: &mut HarnessClient,
    npc: &str,
    choices: &[&str],
) -> Conversation {
    let mut last = Conversation::default();
    for attempt in 0..3 {
        println!("speak {npc} from {:?}", at(engine, client));
        let (px, pz, level) = at(engine, client);
        let (nid, ..) = npcs(engine, npc)
            .into_iter()
            .filter(|n| n.3 == level)
            .min_by_key(|n| n.1.abs_diff(px) + n.2.abs_diff(pz))
            .unwrap_or_else(|| panic!("{npc} is spawned on level {level}"));
        talk_to(client, nid);
        last = converse(engine, client, choices, TALK);
        println!(
            "  said {:?} {:?}; still in {}",
            last.texts,
            last.messages,
            engine.harness_player(client.pid).is_some()
        );
        assert!(last.unanswered.is_none(), "{:?}", last.unanswered);
        if !last.texts.is_empty() && !unreached(&last) {
            return last;
        }
        assert!(attempt < 2, "{npc} was never reached: {:?}", last.messages);
        open_doors(engine, client);
    }
    last
}

/// An op on a loc of the player's floor, walking there; opens the house's doors if it cannot be
/// reached.
fn reach(
    engine: &mut Engine,
    client: &mut HarnessClient,
    op: u8,
    loc: &str,
    to: (u16, u16),
    choices: &[&str],
) -> Conversation {
    let t = op_loc(engine, client, op, loc, to, choices);
    if !unreached(&t) {
        return t;
    }
    let (x, z, level) = at(engine, client);
    println!("  unreached {loc} {to:?}, at ({x}, {z}, {level})");
    for dz in (-1..=1i32).rev() {
        let row: Vec<String> = (-2..=3i32)
            .map(|dx| {
                let (fx, fz) = ((to.0 as i32 + dx) as u16, (to.1 as i32 + dz) as u16);
                let bits: Vec<u32> = (0..32)
                    .filter(|bit| rsmod::is_flagged(fx, fz, level, 1 << bit))
                    .collect();
                format!("({fx},{fz}) {bits:?}")
            })
            .collect();
        println!("  {}", row.join("  "));
    }
    open_doors(engine, client);
    let t = op_loc(engine, client, op, loc, to, choices);
    println!(
        "  after the doors: texts {:?}, chat {:?}, at {:?}",
        t.texts,
        t.messages,
        at(engine, client)
    );
    t
}

/// Up or down the mansion's staircase.
fn climb(engine: &mut Engine, client: &mut HarnessClient, level: u8) {
    let loc = if level == 1 {
        "murder_qip_spiralstairs"
    } else {
        "murder_qip_spiralstairstop"
    };
    for attempt in 0..3 {
        op_loc(engine, client, 1, loc, STAIRS, &[]);
        settle(engine, client, 10);
        if at(engine, client).2 == level {
            return;
        }
        assert!(attempt < 2, "the stairs to level {level}");
        open_doors(engine, client);
    }
}

/// Uses one backpack obj on another.
fn use_on(
    engine: &mut Engine,
    client: &mut HarnessClient,
    used: &str,
    on: &str,
) -> Conversation {
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    let find = |engine: &Engine, name: &str| {
        let o = id(engine, "obj", name);
        let held = engine
            .harness_player(client.pid)
            .unwrap()
            .invs
            .get(&inv)
            .unwrap();
        let slot = (0..28)
            .find(|&s| held.has_at(s, o))
            .unwrap_or_else(|| panic!("{name} is held"));
        (slot, o)
    };
    let (from, to) = (find(engine, used), find(engine, on));
    client.if_button_t(BACKPACK, from.0, from.1, BACKPACK, to.0, to.1);
    shown(engine, client, &[])
}

/// Each of the six, as the map spawns them, answers.
#[test]
fn the_six_sinclairs_of_the_house_talk() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "mm_family", STARTED);
        set_var(engine, &client, "murdersus", 1);
        for name in ["anna", "bob", "carol", "david", "elizabeth", "frank"] {
            let npc = format!("kr_{name}_sinclair_multi");
            let t = talk_near(engine, &mut client, &npc, &["Who do you think is responsible?"]);
            said(&t, "Who do you think is responsible?");
        }
        no_errors(engine);
    });
}

/// From the guard's first words to the reward: the gate, the house's doors and stairs walked,
/// the six's own spawns spoken to, nothing set by hand. Only the two long journeys (to Seers'
/// poison salesman and to an empty pot) are moved.
#[test]
fn murder_mystery_plays_from_the_gate_to_the_reward() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let errors = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "mm_whole", 0);
        let crafting = xp(engine, &client, CRAFTING);

        // An empty pot first, from its ground spawn.
        tele(engine, &mut client, about((3148, 3211))[0], 0);
        take(engine, &mut client, "pot_empty", (3148, 3211));
        assert_eq!(held(engine, &client, "pot_empty"), 1);

        // To the road before the gate, through it, and to the guard.
        tele(engine, &mut client, (GATE.0, GATE.1 - 2), 0);
        op_loc(engine, &mut client, 1, "murder_qip_metalgateclosedl", GATE, &[]);
        assert!(walk(engine, &mut client, (GATE.0, GATE.1 + 3)), "through the gate");
        let t = speak(engine, &mut client, "murderguard", &["Sure, I'll help."]);
        said(&t, "Thanks a lot!");
        assert_eq!(quest(engine, &client), STARTED);
        let sus = var(engine, &client, "murdersus") as usize;
        assert!((1..=6).contains(&sus), "a murderer is picked: {sus}");
        let i = sus - 1;
        let name = ["anna", "bob", "carol", "david", "elizabeth", "frank"][i];
        let silver = [
            "murdernecklace",
            "murdercup",
            "murderbottle",
            "murderbook",
            "murderneedle",
            "murderpot",
        ][i];
        let print = format!("murderfingerprint{}", ["a", "b", "c", "d", "e", "f"][i]);

        // The study: knife, pot, thread.
        open_doors(engine, &mut client);
        take(engine, &mut client, "murderweapon", WEAPON);
        take(engine, &mut client, "murderpot2", POT);
        assert_eq!(held(engine, &client, "murderweapon"), 1);
        assert_eq!(held(engine, &client, "murderpot2"), 1);
        reach(engine, &mut client, 2, "murderwindow", WINDOW, &[]);
        assert_eq!(var(engine, &client, "murder_evidence") & 2, 2, "the thread");

        // The poison salesman in Seers' Village, then home through the gate.
        let home = at(engine, &client);
        let (nid, x, z, _) = npcs(engine, "poison_salesman")[0];
        tele(engine, &mut client, about((x, z))[0], 0);
        talk_to(&mut client, nid);
        converse(
            engine,
            &mut client,
            &["Who did you sell Poison to at the house?"],
            TALK,
        );
        assert_eq!(var(engine, &client, "murder_poisonproof_progress"), 1);
        tele(engine, &mut client, (home.0, home.1), home.2);

        // The murderer's own story, then the place it names.
        let upstairs = sus == 3 || sus == 5;
        open_doors(engine, &mut client);
        if upstairs {
            climb(engine, &mut client, 1);
        }
        speak(
            engine,
            &mut client,
            &format!("kr_{name}_sinclair_multi"),
            &["Why'd you buy poison the other day?"],
        );
        assert_eq!(var(engine, &client, "murder_poisonproof_progress"), 2, "{name}");
        if upstairs {
            climb(engine, &mut client, 0);
        }
        let (spot, to, level) = [
            ("murdercompost", COMPOST, 0),
            ("murderhive", HIVE, 0),
            ("murderdrain", (2736, 3573), 0),
            ("murderweb", (2740, 3574), 1),
            ("murderfountain", (2747, 3563), 0),
            ("murdersign", (2746, 3573), 0),
        ][i];
        if level == 1 {
            climb(engine, &mut client, 1);
        }
        reach(engine, &mut client, 2, spot, to, &[]);
        assert_eq!(var(engine, &client, "murder_poisonproof_progress"), 3, "{spot}");
        if level == 1 {
            climb(engine, &mut client, 0);
        }

        // The murderer's silver from their barrel.
        let (barrel, to, level) = [
            ("murderbarrela", (2733, 3575), 0),
            ("murderbarrelb", (2735, 3579), 0),
            ("murderbarrelc", (2733, 3580), 1),
            ("murderbarreld", (2733, 3577), 1),
            ("murderbarrele", (2747, 3581), 1),
            ("murderbarrelf", (2747, 3577), 1),
        ][i];
        if level == 1 {
            climb(engine, &mut client, 1);
        }
        reach(engine, &mut client, 2, barrel, to, &[]);
        assert_eq!(held(engine, &client, silver), 1, "{barrel}");
        if level == 1 {
            climb(engine, &mut client, 0);
        }

        // Flour and flypaper: the knife's prints, then the silver's, compared.
        for (obj, made) in [("murderweapon", "murderfingerprint1"), (silver, print.as_str())] {
            reach(engine, &mut client, 2, "flourbarrel", (2733, 3582), &[]);
            assert_eq!(held(engine, &client, "pot_flour"), 1);
            reach(
                engine,
                &mut client,
                2,
                "murdersacks",
                (2731, 3582),
                &["Yes, it might be useful."],
            );
            // There are two sacks side by side; a player who cannot get to one clicks the other.
            if held(engine, &client, "murderpaper") == 0 {
                reach(
                    engine,
                    &mut client,
                    2,
                    "murdersacks",
                    (2732, 3582),
                    &["Yes, it might be useful."],
                );
            }
            assert_eq!(held(engine, &client, "murderpaper"), 1);
            use_on(engine, &mut client, "pot_flour", obj);
            use_on(engine, &mut client, "murderpaper", &format!("{obj}dust"));
            assert_eq!(held(engine, &client, made), 1, "{made}");
        }
        use_on(engine, &mut client, &print, "murderfingerprint1");
        assert_eq!(var(engine, &client, "murder_evidence") & 4, 4, "the prints match");

        let coins = held(engine, &client, "coins");
        let t = speak(engine, &mut client, "murderguard", &["I know who did it!"]);
        said(&t, "Please accept this reward from the family!");
        settle(engine, &mut client, 3);
        assert_eq!(quest(engine, &client), COMPLETE);
        assert_eq!(held(engine, &client, "coins") - coins, 2000);
        assert_eq!(xp(engine, &client, CRAFTING) - crafting, 14060);
        no_errors(engine);
        assert_eq!(counters::get(&COUNTERS.script_errors), errors);
    });
}
