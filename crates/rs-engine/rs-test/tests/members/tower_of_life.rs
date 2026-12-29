//! Tower of Life at 647 (`quests/quest_tol`), part 1: Effigy's offer, the builder's outfit,
//! Bonafido's test and the tower door. Words are the wiki transcript's (37098200); the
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

/// Effigy, Bonafido, the four pieces of clothing, the whistle and the door.
#[test]
fn the_builder_is_dressed_tested_and_let_in() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "tol_path", 0, 10);

        tele(engine, &mut client, DOOR, 0);
        let t = op_loc(engine, &mut client, 1, "tol_tower_wall_door", DOOR, &[]);
        says(
            &t,
            &["You're going to need permission to enter this building."],
        );
        tele(engine, &mut client, (PLANTS[1].0 - 1, PLANTS[1].1), 0);
        let t = op_loc(engine, &mut client, 1, "tol_plant4", PLANTS[1], &[]);
        tells(&t, "You have no reason to search the plants at this time.");

        let t = talk_near(
            engine,
            &mut client,
            "tol_npc_efergy01_multi",
            &["Sure, why not."],
        );
        says(&t, &["Go have a word with Bonafido the head builder."]);
        assert_eq!(stage(engine, &client), STARTED);

        let t = talk_near(engine, &mut client, "tol_npc_barry01", &[]);
        says(
            &t,
            &["Come to me kitted out like a builder", "Count me in!"],
        );
        assert_eq!(stage(engine, &client), OUTFIT);

        // Black-eye's hat: a wrong answer, then the three right ones.
        let t = talk_near(engine, &mut client, "tol_npc_builder01", &["One"]);
        says(&t, &["How do you suppose to use a single nail?"]);
        assert_eq!(held(engine, &client, "tol_player_construction_hardhat"), 0);
        let t = talk_near(
            engine,
            &mut client,
            "tol_npc_builder01",
            &["Three", "Torn curtains", "10 clay pieces"],
        );
        says(&t, &["Is there blood on this helmet?"]);
        tells(
            &t,
            "Try the beckon emote while wearing an item of builders' clothing!",
        );
        assert_eq!(held(engine, &client, "tol_player_construction_hardhat"), 1);

        // Trousers in one of the bushes.
        let mut empty = false;
        for n in 0..60 {
            let plant = PLANTS[n % PLANTS.len()];
            tele(engine, &mut client, (plant.0 - 1, plant.1), 0);
            let mut t = op_loc(engine, &mut client, 1, "tol_plant4", plant, &[]);
            t.messages.extend(watch(engine, &mut client, 4).messages);
            empty |= t.messages.iter().any(|m| m == "Nope, nothing here.");
            if held(engine, &client, "tol_player_construction_trousers") == 1 {
                break;
            }
        }
        assert!(empty, "some bush was empty");
        assert_eq!(held(engine, &client, "tol_player_construction_trousers"), 1);

        // The Guns' shirt for a beer.
        let t = talk_near(engine, &mut client, "tol_npc_builder04", &[]);
        says(&t, &["Simple, cheap beer. No problem."]);
        give(engine, &client, 5, "beer");
        let t = talk_near(engine, &mut client, "tol_npc_builder04", &[]);
        says(&t, &["Well, today's your lucky day!"]);
        assert_eq!(held(engine, &client, "beer"), 0);
        assert_eq!(held(engine, &client, "tol_player_construction_shirt"), 1);

        // No fingers' boots, out of his pocket.
        for _ in 0..40 {
            pickpocket(engine, &mut client);
            if held(engine, &client, "tol_player_construction_boots") == 1 {
                break;
            }
        }
        assert_eq!(held(engine, &client, "tol_player_construction_boots"), 1);
        settle(engine, &mut client, 12);

        // Not dressed yet.
        let t = talk_near(engine, &mut client, "tol_npc_barry01", &[]);
        says(&t, &["What clothes do I need?"]);

        clear(engine, &client, "inv");
        wear(engine, &client, 0, "tol_player_construction_hardhat");
        let t = beckon(engine, &mut client);
        tells(&t, "You whistle for attention.");
        wear(engine, &client, 4, "tol_player_construction_shirt");
        wear(engine, &client, 7, "tol_player_construction_trousers");
        wear(engine, &client, 10, "tol_player_construction_boots");

        let t = talk_near(
            engine,
            &mut client,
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
        assert_eq!(stage(engine, &client), PERMITTED);

        tele(engine, &mut client, DOOR, 0);
        let t = op_loc(engine, &mut client, 1, "tol_tower_wall_door", DOOR, &[]);
        says(&t, &["Wow, this place looks special."]);
        assert_eq!(stage(engine, &client), ENTERED);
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

#[test]
fn the_pressure_machine_is_calibrated() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "tol_pres", ENTERED, 10);
        carry(
            engine,
            &client,
            &[
                ("tol_pressure_ball", 4),
                ("tol_metal_sheet", 3),
                ("tol_wheel", 4),
            ],
        );
        let t = work(
            engine,
            &mut client,
            "tol_pressure_machine01",
            PRESSURE,
            1,
            &["Yes"],
        );
        says(
            &t,
            &["You built the machine! It still needs calibrating, though."],
        );
        assert_eq!(progress(engine, &client, PRES_BIT), 1);
        assert_eq!(held(engine, &client, "tol_wheel"), 0);

        macro_rules! turn {
            ($way:literal, $n:literal) => {
                press(
                    engine,
                    &mut client,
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
        press(engine, &mut client, "tol_pressure_machine:tol_lever01");
        press(engine, &mut client, "tol_pressure_machine:tol_lever02");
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
        assert_eq!(progress(engine, &client, PRES_BIT), 2);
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

#[test]
fn the_pipes_are_connected() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "tol_pipes", ENTERED, 10);
        carry(engine, &client, &[("tol_pipe", 4), ("tol_ring", 5)]);
        rivets(engine, &client, 6);
        let t = work(
            engine,
            &mut client,
            "tol_pipe_machine_multi",
            PIPE,
            2,
            &["Yes"],
        );
        says(
            &t,
            &["You built the machine! It still needs calibrating, though."],
        );
        assert_eq!(progress(engine, &client, PIPE_BIT), 1);
        assert_eq!(held(engine, &client, "tol_rivets"), 0);

        macro_rules! click {
            ($c:literal) => {
                press(engine, &mut client, concat!("tol_pipe_machine:", $c))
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
                &mut client,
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
        assert_eq!(progress(engine, &client, PIPE_BIT), 2);
        says(&last, &["The machine is working!"]);
        no_errors(engine);
    });
}

#[test]
fn the_cage_is_completed() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "tol_cage", ENTERED, 10);
        carry(engine, &client, &[("tol_bar", 5), ("tol_glue", 4)]);
        let t = work(engine, &mut client, "tol_cage_multi", CAGE, 3, &["Yes"]);
        says(&t, &["You built the cage!"]);
        assert_eq!(progress(engine, &client, CAGE_BIT), 1);
        assert_eq!(held(engine, &client, "tol_bar"), 0);

        macro_rules! click {
            ($c:literal) => {
                press(engine, &mut client, concat!("tol_cage_puzzle:", $c))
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
        assert_eq!(progress(engine, &client, CAGE_BIT), 2);
        let t = work(engine, &mut client, "tol_cage_multi", CAGE, 3, &[]);
        says(&t, &["This cage can be left alone now."]);
        no_errors(engine);
    });
}
