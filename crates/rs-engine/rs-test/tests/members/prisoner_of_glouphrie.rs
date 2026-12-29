//! The Prisoner of Glouphrie at 647 (`quests/quest_glouphrie`): the start's requirements, the
//! Golrana scene, and the reunion that completes the quest with its rewards (2011 wiki, oldid
//! 557397: 1 quest point, 60,000 Thieving, 60,000 Agility, 50,000 Construction, 45,000
//! Runecrafting experience). The stage is varpbit `glo3_main`, bits 0 to 6 of varp `glo3_var1`.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::counters::{self, COUNTERS};
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, settexts, talk_to};
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const THIEVING: usize = 17;
const AGILITY: usize = 16;
const RUNECRAFT: usize = 20;
const CONSTRUCTION: usize = 22;

const REUNION: i32 = 115;
const COMPLETE: i32 = 120;

#[allow(dead_code)]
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
    
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    set_var(engine, &client, "glo3_var1", stage);
    client
}

fn no_errors(_engine: &mut Engine) {
    assert_eq!(counters::get(&COUNTERS.script_errors), 0, "no script errors");
}

fn walkable(x: u16, level: u8, z: u16) -> bool {
    !rsmod::is_flagged(x, z, level, 0x100 | 0x200000)
}

/// Every spawned npc of that name: its nid, tile and level.
fn npcs(engine: &Engine, name: &str) -> Vec<(rs_util::Nid, u16, u16, u8)> {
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

fn settle(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) {
    for _ in 0..ticks {
        engine.tick();
    }
    client.packets();
}

fn xp(engine: &Engine, client: &HarnessClient, skill: usize) -> i32 {
    engine.harness_player(client.pid).unwrap().stats.xp[skill]
}

fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    var(engine, client, "glo3_var1") & 0x7f
}

fn set_xp(engine: &mut Engine, client: &HarnessClient, skill: usize, xp: i32) {
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.stats.levels[skill] = 70;
    player.stats.base_levels[skill] = 70;
    player.stats.xp[skill] = xp;
}

/// Puts one of the quest's npcs next to the player with the test cheat.
fn spawn(engine: &mut Engine, client: &mut HarnessClient, which: u8) {
    engine.harness_player_mut(client.pid).unwrap().staff_mod_level =
        rs_entity::player::StaffModLevel::Maintainer;
    client.client_cheat(&format!("glo3_spawn {which}"));
    settle(engine, client, 3);
}

fn talk(engine: &mut Engine, client: &mut HarnessClient, name: &str, choices: &[&str]) -> Conversation {
    let (nid, ..) = npcs(engine, name).into_iter().next().unwrap_or_else(|| panic!("{name} is spawned"));
    talk_to(client, nid);
    let c = converse(engine, client, choices, 400);
    assert!(c.unanswered.is_none(), "{:?}", c.unanswered);
    settle(engine, client, 4);
    c
}

fn stats(engine: &mut Engine, client: &HarnessClient, level: u16) {
    for skill in [THIEVING, AGILITY, RUNECRAFT, CONSTRUCTION] {
        let player = engine.harness_player_mut(client.pid).unwrap();
        player.stats.levels[skill] = level;
        player.stats.base_levels[skill] = level;
    }
}

/// Without the requirements Golrie does not start the quest.
#[test]
fn golrie_wants_the_requirements() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "glo_req", 0);
        let t = talk_near(engine, &mut client, "golrie_waterfall_quest", &[]);
        assert_eq!(stage(engine, &client), 0, "{:?}", t.texts);
        assert!(!t.said("letter"), "{:?}", t.texts);
        no_errors(engine);
    });
}

/// From Golrana to the quiz: the Golrana scene, the mountains, Ilfeen, the quiz, the reunion.
#[test]
fn the_quest_runs_from_the_letter_to_the_reunion() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "glo_run", 0);
        stats(engine, &client, 70);
        set_var(engine, &client, "glo3_var1", 10);
        spawn(engine, &mut client, 0);
        let t = talk(engine, &mut client, "glo3_golrana_tgv", &[]);
        assert_eq!(stage(engine, &client), 15, "{:?}", t.texts);
        assert!(t.said("quest apprentice"), "{:?}", t.texts);

        set_var(engine, &client, "glo3_var1", 31);
        spawn(engine, &mut client, 2);
        talk(engine, &mut client, "glo3_ilfeen", &[]);
        assert_eq!(stage(engine, &client), 32);

        set_var(engine, &client, "glo3_var1", 85);
        spawn(engine, &mut client, 3);
        talk(
            engine,
            &mut client,
            "glo3_bolrie_arpos_sitting",
            &["I fell down the shaft", "Ilfeen", "Gena", "42", "The Grand Tree"],
        );
        assert_eq!(stage(engine, &client), 95);
        no_errors(engine);
    });
}

/// The reunion completes the quest: the stage, the four experience rewards and no script errors.
#[test]
fn the_reunion_completes_the_quest() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "glo_done", REUNION);
        for skill in [THIEVING, AGILITY, RUNECRAFT, CONSTRUCTION] {
            set_xp(engine, &client, skill, 0);
        }
        spawn(engine, &mut client, 4);
        let t = talk(engine, &mut client, "glo3_bolrie_tgv", &[]);
        settle(engine, &mut client, 8);
        assert_eq!(stage(engine, &client), COMPLETE, "{:?}", t.texts);
        assert_eq!(xp(engine, &client, THIEVING), 600_000, "60,000 Thieving xp");
        assert_eq!(xp(engine, &client, AGILITY), 600_000, "60,000 Agility xp");
        assert_eq!(xp(engine, &client, CONSTRUCTION), 500_000, "50,000 Construction xp");
        assert_eq!(xp(engine, &client, RUNECRAFT), 450_000, "45,000 Runecrafting xp");
        // Golrie's surface talk runs the Golrana scene; after completion it must not move the stage.
        spawn(engine, &mut client, 1);
        // No dialogue opens here, so no `talk`: waiting on one would idle the client out.
        let (golrie, ..) = npcs(engine, "glo3_golrie_tgv")[0];
        talk_to(&mut client, golrie);
        settle(engine, &mut client, 8);
        assert_eq!(stage(engine, &client), COMPLETE);
        no_errors(engine);
    });
}
