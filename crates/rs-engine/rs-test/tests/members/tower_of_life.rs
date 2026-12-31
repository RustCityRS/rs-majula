//! Tower of Life at 647 (`quests/quest_tol`): Effigy's offer, the builder's outfit, Bonafido's
//! test, the tower, its machines, the Homunculus and the reward. Words are the wiki transcript's (37098200); the
//! pickpocket overhead and "You're stunned." are the 2010 recording QNN6eEOf_Ec's.

#![cfg(all(since_647, before_742))]

use crate::client_packet;
use rs_util::Nid;

use client_packet::ClientPacket;
use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::names::com;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, settexts, talk_to};
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const LIFE: u16 = 1240;
const CONSTRUCTION: usize = 22;
/// `%tol_prog`'s values.
const STARTED: i32 = 2;
const OUTFIT: i32 = 3;
const PERMITTED: i32 = 4;
const ENTERED: i32 = 6;
const MACHINES_REPORTED: i32 = 7;
const CREATED: i32 = 8;
const ASKED: i32 = 12;
const MIND_FIXED: i32 = 14;
const SCARED: i32 = 16;
const COMPLETE: i32 = 18;

const CRAFTING: usize = 12;
const THIEVING: usize = 17;

/// The ladder to the top floor (n41_50, level 2) and a tile beside it.
const TOP_LADDER: (u16, u16) = (2647, 3221);
const BESIDE_TOP_LADDER: (u16, u16) = (2647, 3222);
/// `tol_trapdoor_multi` by the south wall.
const TRAPDOOR: (u16, u16) = (2647, 3213);
const TRAPDOOR_SIDE: (u16, u16) = (2647, 3214);

/// The wiki's puzzle table: seven answers of one side, in the order asked, end it.
const MAGIC: [&str; 7] = [
    "With the aid of 5 fire runes.",
    "With the help of the magical dragonstones!",
    "Runecraft, enchant jewellery",
    "Turn them into bananas",
    "Depends where you are headed",
    "Yes, you can make magic potions",
    "By harnessing the power of the gods!",
];
const LOGIC: [&str; 7] = [
    "Get some logs and a tinderbox.",
    "By ignition of gas",
    "Fletching, Crafting, Smithing.",
    "Bury them.",
    "Run, run as fast as you can.",
    "People mix together ingredients",
    "Take a rune stone to an altar",
];
const NEITHER: [&str; 14] = [
    "That's impossible!",
    "Not too sure, I've never seen it happen.",
    "Eat, sleep, nothing that exciting.",
    "I'd like to think you wouldn't",
    "I'm not really much of a traveller",
    "Yes, liquid-filled vials.",
    "Never seen one personally.",
    "Perhaps. I've never seen it myself",
    "It's beyond me!",
    "Yeah, they were cool!",
    "That's up to you",
    "Don't be silly!",
    "Probably a bit of both.",
    "I'm too laid back",
];

/// `tol_tower_wall_door` (n41_50): a wall on the south side of the tile.
const DOOR: (u16, u16) = (2649, 3225);
/// The `tol_plant4` bushes by the water (n41_50).
const PLANTS: [(u16, u16); 6] = [
    (2641, 3212),
    (2643, 3205),
    (2643, 3208),
    (2644, 3210),
    (2645, 3208),
    (2654, 3209),
];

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

fn says(t: &Conversation, lines: &[&str]) {
    for line in lines {
        assert!(
            t.said(line),
            "wants {line:?}; {:?} (chat {:?})",
            t.texts,
            t.messages
        );
    }
}

fn tells(t: &Conversation, line: &str) {
    assert!(
        t.messages.iter().any(|m| m == line),
        "wants {line:?}; chat {:?} (texts {:?})",
        t.messages,
        t.texts
    );
}

fn op_loc(
    engine: &mut Engine,
    client: &mut HarnessClient,
    op: u8,
    loc: &str,
    (x, z): (u16, u16),
    choices: &[&str],
) -> Conversation {
    send_loc(engine, client, op, loc, (x, z));
    shown(engine, client, choices)
}

/// The click alone, for one that opens no dialogue: arriving somewhere can
/// send interface text that `shown` would wait on.
fn send_loc(
    engine: &mut Engine,
    client: &mut HarnessClient,
    op: u8,
    loc: &str,
    (x, z): (u16, u16),
) {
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

fn watch(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) -> Conversation {
    let mut t = Conversation::default();
    for _ in 0..ticks {
        engine.tick();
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

fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    let v = id(engine, "varp", "tol_main");
    let vars = &engine.harness_player(client.pid).unwrap().vars;
    vars.get(v.g2()).as_int() & 31
}

fn login(engine: &mut Engine, name: &str, stage: i32, construction: u16) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    seasoned(engine, &client);
    let v = id(engine, "varp", "tol_main");
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.stats.levels[CONSTRUCTION] = construction;
    player.stats.base_levels[CONSTRUCTION] = construction;
    player.vars.set(v.g2(), VarValue::Int(stage));
    client
}

/// Every backpack slot.
fn fill(engine: &mut Engine, client: &HarnessClient) {
    for slot in 0..28 {
        give(engine, client, slot, "bronze_dagger");
    }
}

fn clear(engine: &mut Engine, client: &HarnessClient, inv: &str) {
    let inv = *engine.cache.invs.debugnames.get(inv).unwrap();
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .clear();
}

fn wear(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str) {
    let o = id(engine, "obj", name);
    let inv = *engine.cache.invs.debugnames.get("worn").unwrap();
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot, o, 1);
}

fn beckon(engine: &mut Engine, client: &mut HarnessClient) -> Conversation {
    client.if_button(1, com("emotes:emote_beckon"), 0xFFFF, TypeId::NULL);
    watch(engine, client, 6)
}

/// One try at No fingers' pocket.
fn pickpocket(engine: &mut Engine, client: &mut HarnessClient) -> Conversation {
    let (nid, x, z, level) = npcs(engine, "tol_npc_builder02")[0];
    engine.harness_telejump(client.pid, x.wrapping_sub(1), level, z);
    settle(engine, client, 12);
    let mut p = ClientPacket::new();
    p.p1_alt3(0).p2_alt2(nid.int());
    client.send(ClientProt::OpNpc3, &p.finish());
    watch(engine, client, 8)
}

#[test]
fn effigy_starts_only_a_willing_builder() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "tol_nine", 0, 9);
        let t = talk_near(
            engine,
            &mut client,
            "tol_npc_efergy01_multi",
            &["Sure, why not."],
        );
        says(&t, &["Maybe you could finish the work?"]);
        assert_eq!(stage(engine, &client), 0, "Construction 9 cannot start");

        let mut client = login(engine, "tol_ill", 0, 10);
        let t = talk_near(
            engine,
            &mut client,
            "tol_npc_efergy01_multi",
            &["Sorry, feeling a bit ill today."],
        );
        says(&t, &["That's a weak excuse for a very feeble personality."]);
        assert_eq!(stage(engine, &client), 0);
        no_errors(engine);
    });
}

/// From Effigy's offer to the far side of the tower door.
fn dress_and_get_in(engine: &mut Engine, client: &mut HarnessClient) {
    tele(engine, client, DOOR, 0);
    let t = op_loc(engine, client, 1, "tol_tower_wall_door", DOOR, &[]);
    says(
        &t,
        &["You're going to need permission to enter this building."],
    );
    tele(engine, client, (PLANTS[1].0 - 1, PLANTS[1].1), 0);
    let t = op_loc(engine, client, 1, "tol_plant4", PLANTS[1], &[]);
    tells(&t, "You have no reason to search the plants at this time.");

    let t = talk_near(
        engine,
        client,
        "tol_npc_efergy01_multi",
        &["Sure, why not."],
    );
    says(&t, &["Go have a word with Bonafido the head builder."]);
    assert_eq!(stage(engine, client), STARTED);

    let t = talk_near(engine, client, "tol_npc_barry01", &[]);
    says(
        &t,
        &["Come to me kitted out like a builder", "Count me in!"],
    );
    assert_eq!(stage(engine, client), OUTFIT);

    // Black-eye's hat: a wrong answer, then the three right ones.
    let t = talk_near(engine, client, "tol_npc_builder01", &["One"]);
    says(&t, &["How do you suppose to use a single nail?"]);
    assert_eq!(held(engine, client, "tol_player_construction_hardhat"), 0);
    let t = talk_near(
        engine,
        client,
        "tol_npc_builder01",
        &["Three", "Torn curtains", "10 clay pieces"],
    );
    says(&t, &["Is there blood on this helmet?"]);
    tells(
        &t,
        "Try the beckon emote while wearing an item of builders' clothing!",
    );
    assert_eq!(held(engine, client, "tol_player_construction_hardhat"), 1);

    // Trousers in one of the bushes.
    let mut empty = false;
    for n in 0..60 {
        let plant = PLANTS[n % PLANTS.len()];
        tele(engine, client, (plant.0 - 1, plant.1), 0);
        let mut t = op_loc(engine, client, 1, "tol_plant4", plant, &[]);
        t.messages.extend(watch(engine, client, 4).messages);
        empty |= t.messages.iter().any(|m| m == "Nope, nothing here.");
        if held(engine, client, "tol_player_construction_trousers") == 1 {
            if empty {
                break;
            }
            // Found before any bush came up empty: throw them away and search on.
            clear(engine, client, "inv");
        }
    }
    assert!(empty, "some bush was empty");
    assert_eq!(held(engine, client, "tol_player_construction_trousers"), 1);

    // The Guns' shirt for a beer.
    let t = talk_near(engine, client, "tol_npc_builder04", &[]);
    says(&t, &["Simple, cheap beer. No problem."]);
    give(engine, client, 5, "beer");
    let t = talk_near(engine, client, "tol_npc_builder04", &[]);
    says(&t, &["Well, today's your lucky day!"]);
    assert_eq!(held(engine, client, "beer"), 0);
    assert_eq!(held(engine, client, "tol_player_construction_shirt"), 1);

    // No fingers' boots, out of his pocket.
    for _ in 0..40 {
        pickpocket(engine, client);
        if held(engine, client, "tol_player_construction_boots") == 1 {
            break;
        }
    }
    assert_eq!(held(engine, client, "tol_player_construction_boots"), 1);
    settle(engine, client, 12);

    // Not dressed yet.
    let t = talk_near(engine, client, "tol_npc_barry01", &[]);
    says(&t, &["What clothes do I need?"]);

    clear(engine, client, "inv");
    wear(engine, client, 0, "tol_player_construction_hardhat");
    let t = beckon(engine, client);
    tells(&t, "You whistle for attention.");
    wear(engine, client, 4, "tol_player_construction_shirt");
    wear(engine, client, 7, "tol_player_construction_trousers");
    wear(engine, client, 10, "tol_player_construction_boots");

    let t = talk_near(
        engine,
        client,
        "tol_npc_barry01",
        &[
            "Tea",
            "Whistle for attention",
            "Your legs are getting a bit cold",
            "Carry on, it'll fix itself",
        ],
    );
    says(
        &t,
        &["I canna see no reason why ya can't go in t'tower now."],
    );
    assert_eq!(stage(engine, client), PERMITTED);

    tele(engine, client, DOOR, 0);
    let t = op_loc(engine, client, 1, "tol_tower_wall_door", DOOR, &[]);
    says(&t, &["Wow, this place looks special."]);
    assert_eq!(stage(engine, client), ENTERED);
}

/// Effigy, Bonafido, the four pieces of clothing, the whistle and the door.
#[test]
fn the_builder_is_dressed_tested_and_let_in() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "tol_path", 0, 10);

        dress_and_get_in(engine, &mut client);
        no_errors(engine);
    });
}

/// A full backpack gets neither the hat's questions nor a pocket picked.
#[test]
fn a_full_backpack_gets_nothing() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "tol_full", OUTFIT, 10);
        fill(engine, &client);
        let t = talk_near(engine, &mut client, "tol_npc_builder01", &[]);
        says(&t, &["if you had space to carry one."]);
        let t = pickpocket(engine, &mut client);
        tells(
            &t,
            "Your inventory is full, you're not going to be able to carry what you find.",
        );
        no_errors(engine);
    });
}

// Part 2: the stairs, the crates and the three machines. Words are the transcript's, the chat
// lines the recording's.

/// `tol_pressure_machine01`, `tol_pipe_machine_multi` and `tol_cage_multi` (n41_50).
const PRESSURE: (u16, u16) = (2648, 3222);
const PIPE: (u16, u16) = (2649, 3214);
const CAGE: (u16, u16) = (2648, 3217);
/// `%tol_main`'s start bits for the three machines' 2-bit progress.
const PRES_BIT: i32 = 5;
const PIPE_BIT: i32 = 7;
const CAGE_BIT: i32 = 9;

fn progress(engine: &Engine, client: &HarnessClient, bit: i32) -> i32 {
    let v = id(engine, "varp", "tol_main");
    let vars = &engine.harness_player(client.pid).unwrap().vars;
    (vars.get(v.g2()).as_int() >> bit) & 3
}

/// Operate a loc from whichever side answers.
fn work(
    engine: &mut Engine,
    client: &mut HarnessClient,
    loc: &str,
    (x, z): (u16, u16),
    level: u8,
    choices: &[&str],
) -> Conversation {
    let sides = [
        (0i16, -1i16),
        (-1, 0),
        (1, 0),
        (0, 1),
        (0, -2),
        (-2, 0),
        (2, 0),
        (0, 2),
    ];
    let mut last = Conversation::default();
    for (dx, dz) in sides {
        let at = (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz));
        if !walkable(at.0, level, at.1) {
            continue;
        }
        tele(engine, client, at, level);
        let mut t = op_loc(engine, client, 1, loc, (x, z), choices);
        let more = watch(engine, client, 3);
        t.texts.extend(more.texts);
        t.messages.extend(more.messages);
        if !t.texts.is_empty() || !t.messages.is_empty() {
            return t;
        }
        last = t;
    }
    last
}

fn press(engine: &mut Engine, client: &mut HarnessClient, button: &str) -> Conversation {
    client.if_button(1, com(button), u16::MAX, TypeId::NULL);
    watch(engine, client, 2)
}

/// Fill the first slots with `count` of each part, one a slot.
fn carry(engine: &mut Engine, client: &HarnessClient, parts: &[(&str, u16)]) {
    clear(engine, client, "inv");
    let mut slot = 0;
    for &(name, count) in parts {
        for _ in 0..count {
            give(engine, client, slot, name);
            slot += 1;
        }
    }
}

/// Rivets stack.
fn rivets(engine: &mut Engine, client: &HarnessClient, count: u32) {
    let o = id(engine, "obj", "tol_rivets");
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(27, o, count);
}

#[test]
fn the_stairs_reach_every_floor() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "tol_stairs", ENTERED, 10);
        for (loc, at, level, to) in [
            ("tol_stairs01", (2644, 3219), 0, 1),
            ("tol_stairs01", (2652, 3219), 1, 2),
            ("area_sanguine_ghetto_ladder_up", (2647, 3221), 2, 3),
            ("area_sanguine_ghetto_ladder_down", (2647, 3221), 3, 2),
            ("tol_gapfill01", (2652, 3219), 2, 1),
            ("tol_gapfill01", (2644, 3219), 1, 0),
        ] {
            // Stairs say nothing, so try each side until the floor changes.
            let (x, z): (u16, u16) = at;
            let mut now = level;
            for (dx, dz) in [
                (0i16, -1i16),
                (-1, 0),
                (1, 0),
                (0, 1),
                (0, -2),
                (-2, 0),
                (2, 0),
                (0, 2),
            ] {
                let side = (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz));
                if !walkable(side.0, level, side.1) {
                    continue;
                }
                tele(engine, &mut client, side, level);
                op_loc(engine, &mut client, 1, loc, at, &[]);
                settle(engine, &mut client, 3);
                now = engine.harness_player(client.pid).unwrap().pathing.coord.y();
                if now != level {
                    break;
                }
            }
            assert_eq!(now, to, "{loc} from level {level}");
        }
        no_errors(engine);
    });
}

#[test]
fn every_part_comes_out_of_its_crate() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "tol_crates", ENTERED, 10);
        clear(engine, &client, "inv");
        let mut missed = false;
        for (n, x, z, part) in [
            (1, 23, 23, "tol_bar"),
            (2, 24, 22, "tol_pipe"),
            (3, 28, 22, "tol_ring"),
            (4, 30, 20, "tol_rivets"),
            (5, 31, 17, "tol_wheel"),
            (6, 19, 19, "tol_metal_sheet"),
            (7, 20, 16, "tol_pressure_ball"),
            (8, 27, 13, "tol_glue"),
            (9, 30, 16, "triangle_sandwich"),
        ] {
            let crate_ = format!("tol_crate0{n}");
            for _ in 0..30 {
                let t = work(engine, &mut client, &crate_, (2624 + x, 3200 + z), 0, &[]);
                missed |= t
                    .messages
                    .iter()
                    .any(|m| m == "You didn't find anything that time.");
                if held(engine, &client, part) > 0 {
                    tells(&t, "You found something!");
                    break;
                }
            }
            assert_eq!(held(engine, &client, part), 1, "{crate_} holds {part}");
        }
        for _ in 0..80 {
            if missed {
                break;
            }
            let t = work(engine, &mut client, "tol_crate01", (2647, 3223), 0, &[]);
            missed |= t
                .messages
                .iter()
                .any(|m| m == "You didn't find anything that time.");
            clear(engine, &client, "inv");
        }
        assert!(missed, "a search sometimes finds nothing");
        no_errors(engine);
    });
}

#[test]
fn a_machine_wants_its_materials() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "tol_short", ENTERED, 10);
        clear(engine, &client, "inv");
        for (loc, at, level, needs, short, bit) in [
            (
                "tol_pressure_machine01",
                PRESSURE,
                1,
                "4 coloured balls, 3 pieces of metal sheeting and 4 valve wheels.",
                "You need 4 coloured balls to fix the machine.",
                PRES_BIT,
            ),
            (
                "tol_pipe_machine_multi",
                PIPE,
                2,
                "6 rivets, 4 metal pipes, and 5 metal rings.",
                "You need 6 rivets to fix the machine.",
                PIPE_BIT,
            ),
            (
                "tol_cage_multi",
                CAGE,
                3,
                "5 metal bars and 4 bottles of binding fluid.",
                "You need 5 metal bars to fix the machine.",
                CAGE_BIT,
            ),
        ] {
            let t = work(engine, &mut client, loc, at, level, &["Yes"]);
            says(&t, &[needs, short]);
            assert_eq!(progress(engine, &client, bit), 0);
        }
        no_errors(engine);
    });
}

/// The pressure machine, built and calibrated.
fn calibrate_pressure(engine: &mut Engine, client: &mut HarnessClient) {
    carry(
        engine,
        client,
        &[
            ("tol_pressure_ball", 4),
            ("tol_metal_sheet", 3),
            ("tol_wheel", 4),
        ],
    );
    let t = work(
        engine,
        client,
        "tol_pressure_machine01",
        PRESSURE,
        1,
        &["Yes"],
    );
    says(
        &t,
        &["You built the machine! It still needs calibrating, though."],
    );
    assert_eq!(progress(engine, client, PRES_BIT), 1);
    assert_eq!(held(engine, client, "tol_wheel"), 0);

    macro_rules! turn {
        ($way:literal, $n:literal) => {
            press(
                engine,
                client,
                concat!("tol_pressure_machine:tol_valve_turn_", $way, "0", $n),
            )
        };
    }
    tells(
        &turn!("left", "2"),
        "Pipe 2: The wheel won't budge. A lever will release it...",
    );
    tells(
        &turn!("right", "1"),
        "Pipe 1: There isn't enough pressure because of the hole!",
    );
    turn!("left", "1");
    tells(&turn!("left", "1"), "Pipe 1: The leak is blocked!");
    tells(
        &turn!("left", "1"),
        "Pipe 1: You can't lower the pressure any further.",
    );
    for _ in 0..4 {
        turn!("right", "1");
    }
    tells(&turn!("right", "1"), "Pipe 1: That pipe is now fixed.");
    tells(&turn!("left", "3"), "Pipe 3: The leak is blocked!");
    for _ in 0..5 {
        turn!("right", "3");
    }
    press(engine, client, "tol_pressure_machine:tol_lever01");
    press(engine, client, "tol_pressure_machine:tol_lever02");
    turn!("left", "2");
    turn!("left", "2");
    for _ in 0..5 {
        turn!("right", "2");
    }
    tells(&turn!("left", "4"), "Pipe 4: The leak is blocked!");
    for _ in 0..4 {
        turn!("right", "4");
    }
    let t = turn!("right", "4");
    tells(&t, "The machine is working!");
    assert_eq!(progress(engine, client, PRES_BIT), 2);
}

#[test]
fn the_pressure_machine_is_calibrated() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "tol_pres", ENTERED, 10);
        calibrate_pressure(engine, &mut client);
        let t = work(
            engine,
            &mut client,
            "tol_pressure_machine01",
            PRESSURE,
            1,
            &[],
        );
        says(&t, &["This machine is working fine now."]);
        no_errors(engine);
    });
}

/// The pipe machine, built and connected.
fn connect_pipes(engine: &mut Engine, client: &mut HarnessClient) {
    carry(engine, client, &[("tol_pipe", 4), ("tol_ring", 5)]);
    rivets(engine, client, 6);
    let t = work(engine, client, "tol_pipe_machine_multi", PIPE, 2, &["Yes"]);
    says(
        &t,
        &["You built the machine! It still needs calibrating, though."],
    );
    assert_eq!(progress(engine, client, PIPE_BIT), 1);
    assert_eq!(held(engine, client, "tol_rivets"), 0);

    macro_rules! click {
        ($c:literal) => {
            press(engine, client, concat!("tol_pipe_machine:", $c))
        };
    }
    tells(
        &click!("tol_move_left01"),
        "Please select a piece of pipe first.",
    );
    tells(
        &click!("tol_pipe_rotate_button01"),
        "You need to select a pipe piece before you can rotate it!",
    );
    // Each piece's moves to its place, in clicks.
    let mut last = Conversation::default();
    for (piece, x, y) in [
        (1, -14i32, 3i32),
        (2, -6, -4),
        (4, -9, -9),
        (5, -11, 3),
        (3, -13, -3),
    ] {
        press(
            engine,
            client,
            &format!("tol_pipe_machine:tol_pipe_piece0{piece}"),
        );
        if piece == 3 {
            click!("tol_pipe_rotate_button01");
        }
        for _ in 0..x.abs() {
            last = click!("tol_move_left01");
        }
        for _ in 0..y.abs() {
            if y < 0 {
                last = click!("tol_move_up01");
            } else {
                last = click!("tol_move_down01");
            }
        }
        if piece == 1 {
            tells(
                &click!("tol_pipe_piece01"),
                "You've already solved that piece!",
            );
        }
    }
    assert_eq!(progress(engine, client, PIPE_BIT), 2);
    says(&last, &["The machine is working!"]);
}

#[test]
fn the_pipes_are_connected() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "tol_pipes", ENTERED, 10);
        connect_pipes(engine, &mut client);
        no_errors(engine);
    });
}

/// The cage, built and completed.
fn build_cage(engine: &mut Engine, client: &mut HarnessClient) {
    carry(engine, client, &[("tol_bar", 5), ("tol_glue", 4)]);
    let t = work(engine, client, "tol_cage_multi", CAGE, 3, &["Yes"]);
    says(&t, &["You built the cage!"]);
    assert_eq!(progress(engine, client, CAGE_BIT), 1);
    assert_eq!(held(engine, client, "tol_bar"), 0);

    macro_rules! click {
        ($c:literal) => {
            press(engine, client, concat!("tol_cage_puzzle:", $c))
        };
    }
    tells(
        &click!("tol_cage_confirm"),
        "You need to select either horizontal or vertical first.",
    );
    click!("tol_cage_vert");
    tells(&click!("tol_cage_confirm"), "That's not going to work.");

    // The four views in turn from the one that opens, each with its (vertical, size) bars.
    let views: [&[(bool, u8)]; 4] = [
        &[(true, 2), (false, 2), (false, 1)],
        &[(true, 2), (true, 2), (false, 2)],
        &[(false, 2), (true, 2), (true, 2)],
        &[(false, 2), (false, 1), (true, 2)],
    ];
    let mut last = Conversation::default();
    for (v, bars) in views.iter().enumerate() {
        for &(vertical, size) in *bars {
            if vertical {
                click!("tol_cage_vert");
            } else {
                click!("tol_cage_horiz");
            }
            if size == 2 {
                click!("tol_cage_plus");
            }
            last = click!("tol_cage_confirm");
            tells(&last, "You fix the part of the cage!");
        }
        if v < 3 {
            click!("tol_cage_right");
        }
    }
    tells(&last, "It's complete!");
    tells(&last, "The cage is complete!");
    assert_eq!(progress(engine, client, CAGE_BIT), 2);
}

#[test]
fn the_cage_is_completed() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "tol_cage", ENTERED, 10);
        build_cage(engine, &mut client);
        let t = work(engine, &mut client, "tol_cage_multi", CAGE, 3, &[]);
        says(&t, &["This cage can be left alone now."]);
        no_errors(engine);
    });
}

/// What a scene says after its first box, through its fades.
fn scene(
    engine: &mut Engine,
    client: &mut HarnessClient,
    first: Conversation,
    choices: &[&str],
) -> Conversation {
    let mut all = first;
    for _ in 0..20 {
        let more = shown(engine, client, choices);
        let done = more.texts.is_empty();
        all.texts.extend(more.texts);
        all.messages.extend(more.messages);
        if done {
            break;
        }
    }
    all
}

/// The top floor's ladder, climbed from the floor below.
fn climb_to_the_top(engine: &mut Engine, client: &mut HarnessClient) -> Conversation {
    tele(engine, client, BESIDE_TOP_LADDER, 2);
    let t = op_loc(
        engine,
        client,
        1,
        "area_sanguine_ghetto_ladder_up",
        TOP_LADDER,
        &[],
    );
    let t = scene(engine, client, t, &[]);
    settle(engine, client, 4);
    t
}

fn talk_scene(
    engine: &mut Engine,
    client: &mut HarnessClient,
    npc: &str,
    choices: &[&str],
) -> Conversation {
    let t = talk_near(engine, client, npc, choices);
    let t = scene(engine, client, t, choices);
    settle(engine, client, 4);
    t
}

/// Where the player is and what the logout phase holds against them, for a failure.
fn state(engine: &Engine, client: &HarnessClient) -> String {
    let clock = engine.clock;
    match engine.harness_player(client.pid) {
        None => format!("the player is gone at {clock:?}"),
        Some(p) => format!(
            "at {:?}, {clock:?}; last packet {:?}, last input {:?}; logout asked {} idle {} \
             disconnected {:?}",
            p.pathing.coord,
            p.last_response,
            p.last_active,
            p.logout_requested,
            p.logout_idle_requested,
            p.disconnected_at
        ),
    }
}

/// The free tile by the cage farthest from the player.
fn away_from_the_cage(engine: &Engine, client: &HarnessClient) -> (u16, u16) {
    let at = engine.harness_player(client.pid).unwrap().pathing.coord;
    (2646u16..=2652)
        .flat_map(|x| (3215u16..=3222).map(move |z| (x, z)))
        .filter(|&(x, z)| walkable(x, 3, z))
        .max_by_key(|&(x, z)| x.abs_diff(at.x()).max(z.abs_diff(at.z())))
        .expect("a free tile on the top floor")
}

fn level(engine: &Engine, client: &HarnessClient) -> u8 {
    let player = engine.harness_player(client.pid).unwrap();
    player.pathing.coord.y()
}

fn z_of(engine: &Engine, client: &HarnessClient) -> u16 {
    let player = engine.harness_player(client.pid).unwrap();
    player.pathing.coord.z()
}

fn var(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let v = id(engine, "varp", name);
    let vars = &engine.harness_player(client.pid).unwrap().vars;
    vars.get(v.g2()).as_int()
}

fn puzzle_open(engine: &Engine, client: &HarnessClient) -> bool {
    let iface = (com("tol_homonculus_overlay:neutral_arrow_7") >> 16) as u16;
    engine
        .harness_player(client.pid)
        .unwrap()
        .is_interface_open(iface)
}

/// The whole quest, from Effigy's offer to the reward, with every machine worked.
#[test]
fn the_quest_is_played_from_effigy_to_the_end() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "tol_full", 0, 10);
        dress_and_get_in(engine, &mut client);
        calibrate_pressure(engine, &mut client);
        connect_pipes(engine, &mut client);
        build_cage(engine, &mut client);
        clear(engine, &client, "worn");
        clear(engine, &client, "inv");

        let t = talk_scene(engine, &mut client, "tol_npc_efergy01_multi", &[]);
        says(
            &t,
            &[
                "I've fixed all the machinery.",
                "To the top of the tower, fellow alchemists!",
                "Best I follow them, I suppose.",
            ],
        );
        assert_eq!(stage(engine, &client), MACHINES_REPORTED);

        let t = climb_to_the_top(engine, &mut client);
        says(
            &t,
            &[
                "It begins! The first day of creation!",
                "Flee for your lives!",
                "They've run away.",
            ],
        );
        assert_eq!(stage(engine, &client), CREATED);
        assert_eq!(level(engine, &client), 2, "back on the floor below");
        assert!(
            npcs(engine, "tol_homonculus").is_empty(),
            "the scene cleans up"
        );

        let t = climb_to_the_top(engine, &mut client);
        says(&t, &["I should go and talk to Effigy outside first."]);
        assert_eq!(level(engine, &client), 2);

        tele(engine, &mut client, TRAPDOOR_SIDE, 0);
        let t = op_loc(engine, &mut client, 1, "tol_trapdoor_multi", TRAPDOOR, &[]);
        says(&t, &["It seems to be locked."]);

        let t = talk_scene(engine, &mut client, "tol_npc_efergy01_multi", &[]);
        says(
            &t,
            &[
                "Maybe you could go have a talk with it?",
                "experience teaches fools.",
            ],
        );
        assert_eq!(stage(engine, &client), ASKED);

        climb_to_the_top(engine, &mut client);
        assert_eq!(level(engine, &client), 3, "the ladder is free again");
        let t = talk_scene(engine, &mut client, "tol_homonculus_multi", &MAGIC);
        says(
            &t,
            &[
                "Don't fear. I shall fix your mind!",
                "That it! Make sense now, thank you!",
                "I decided to root for magic.",
            ],
        );
        assert_eq!(stage(engine, &client), MIND_FIXED);
        assert!(!puzzle_open(engine, &client), "the bar closes");

        let t = talk_scene(engine, &mut client, "tol_npc_efergy01_multi", &[]);
        says(
            &t,
            &["You've killed it?", "Boo.", "Right away, right away!"],
        );
        assert_eq!(stage(engine, &client), SCARED);

        tele(engine, &mut client, TRAPDOOR_SIDE, 0);
        let before = state(engine, &client);
        send_loc(engine, &mut client, 1, "tol_trapdoor_multi", TRAPDOOR);
        settle(engine, &mut client, 3);
        let opened = state(engine, &client);
        send_loc(engine, &mut client, 1, "tol_trapdoor_multi", TRAPDOOR);
        settle(engine, &mut client, 6);
        assert!(
            engine.harness_player(client.pid).is_some() && z_of(engine, &client) > 4000,
            "down in the basement: before {before}; opened {opened}; now {}",
            state(engine, &client)
        );

        let xp = engine.harness_player(client.pid).unwrap().stats.xp;
        let qp = var(engine, &client, "qp");
        let t = talk_scene(engine, &mut client, "tol_homonculus_nocage", &[]);
        says(&t, &["This place is bizarre!", "I makes monsters."]);
        assert_eq!(stage(engine, &client), COMPLETE);
        let now = engine.harness_player(client.pid).unwrap().stats.xp;
        assert_eq!(now[CONSTRUCTION] - xp[CONSTRUCTION], 10_000);
        assert_eq!(now[CRAFTING] - xp[CRAFTING], 5_000);
        assert_eq!(now[THIEVING] - xp[THIEVING], 5_000);
        assert_eq!(var(engine, &client, "qp") - qp, 2, "2 quest points");

        let t = talk_scene(engine, &mut client, "tol_homonculus_nocage", &[]);
        says(&t, &["Good! I gain know from alchemists and builders."]);
        no_errors(engine);
    });
}

#[test]
fn a_relog_in_the_creation_scene_plays_it_again() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "tol_relog", MACHINES_REPORTED, 10);
        tele(engine, &mut client, BESIDE_TOP_LADDER, 2);
        let ladder = id(engine, "loc", "area_sanguine_ghetto_ladder_up");
        let mut p = ClientPacket::new();
        p.p2_alt1(TOP_LADDER.1 as i32)
            .p2_alt1(ladder.int())
            .p1(0)
            .p2_alt2(TOP_LADDER.0 as i32);
        client.send(ClientProt::OpLoc1, &p.finish());
        let t = watch(engine, &mut client, 30);
        assert!(
            !t.texts.is_empty(),
            "the scene has begun: {}; chat {:?}",
            state(engine, &client),
            t.messages
        );
        assert_eq!(stage(engine, &client), MACHINES_REPORTED);

        let mut client = engine
            .harness_relog(client.pid, "tol_relog")
            .expect("relog");
        settle(engine, &mut client, 10);
        assert_eq!(stage(engine, &client), MACHINES_REPORTED);
        let t = climb_to_the_top(engine, &mut client);
        says(&t, &["They've run away."]);
        assert_eq!(stage(engine, &client), CREATED);
        no_errors(engine);
    });
}

/// "Neither" leaves the arrow where it is, the questions come round again, and logic ends
/// it as well as magic does. Walking off puts the bar away.
#[test]
fn the_mind_can_be_turned_to_logic() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "tol_logic", ASKED, 10);
        climb_to_the_top(engine, &mut client);
        assert_eq!(level(engine, &client), 3, "up by the cage");
        let (nid, ..) = npcs(engine, "tol_homonculus_multi")[0];
        talk_to(&mut client, nid);
        let t = converse(engine, &mut client, &[], 300);
        assert!(
            t.unanswered.is_some(),
            "the first question waits: {:?}",
            t.texts
        );
        assert!(puzzle_open(engine, &client), "the bar is up");
        let (x, z) = away_from_the_cage(engine, &client);
        client.move_gameclick(x, z);
        settle(engine, &mut client, 4);
        assert!(!puzzle_open(engine, &client), "walking off closes it");
        assert_eq!(stage(engine, &client), ASKED);

        let choices: Vec<&str> = NEITHER.iter().chain(LOGIC.iter()).copied().collect();
        let t = talk_scene(engine, &mut client, "tol_homonculus_multi", &choices);
        says(
            &t,
            &["It's me again, Homunculus.", "I decided to root for logic."],
        );
        assert_eq!(stage(engine, &client), MIND_FIXED);
        let t = talk_scene(engine, &mut client, "tol_homonculus_multi", &[]);
        says(&t, &["You been mine angel."]);
        no_errors(engine);
    });
}
