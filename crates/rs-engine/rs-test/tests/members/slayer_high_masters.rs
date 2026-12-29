//! Sumona's, Duradel's and Kuradal's requirements and task lists (`skill_slayer`): the Jagex
//! Knowledge Base's amounts (May 2011).

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::life;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, settexts};
use rs_util::Nid;
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const SLAYER: usize = 18;
const SUMONA: &str = "smki_sumona";
const DURADEL: &str = "slayer_master_5_multi";
const KURADAL: &str = "slayer_master_6_kuradal";
const SUMONA_TASKS: [i32; 26] = [
    16, 18, 25, 26, 29, 30, 31, 35, 36, 37, 38, 41, 42, 43, 45, 46, 48, 49, 52, 53, 56, 59, 80, 89,
    91, 95,
];
const DURADEL_TASKS: [i32; 23] = [
    16, 27, 29, 30, 31, 35, 41, 42, 46, 48, 49, 52, 53, 59, 60, 72, 82, 83, 88, 91, 93, 94, 95,
];
const KURADAL_TASKS: [i32; 23] = [
    16, 25, 27, 29, 30, 31, 35, 41, 42, 46, 48, 49, 52, 53, 59, 60, 72, 83, 88, 91, 94, 101, 106,
];

fn varp(engine: &Engine, name: &str) -> u16 {
    engine.cache.varps.debugnames.get(name).unwrap().g2()
}

fn var(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let v = varp(engine, name);
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v)
        .as_int()
}

fn set_var(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let v = varp(engine, name);
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v, VarValue::Int(value));
}

fn gem(engine: &Engine) -> TypeId {
    *engine.cache.objs.debugnames.get("slayer_gem").unwrap()
}

/// (backpack slot, how many) of the enchanted gem.
fn gems(engine: &Engine, client: &HarnessClient) -> (Option<u16>, u32) {
    let o = gem(engine);
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    let player = engine.harness_player(client.pid).unwrap();
    let inv = player.invs.get(&inv).unwrap();
    ((0..28).find(|&s| inv.has_at(s, o)), inv.total(o))
}

fn ticks(engine: &mut Engine, client: &mut HarnessClient, n: usize) {
    for _ in 0..n {
        engine.tick();
    }
    client.packets();
}

fn login(engine: &mut Engine, name: &str, x: u16, z: u16) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine
        .harness_login_returning_at(name, x, z)
        .expect("login");
    ticks(engine, &mut client, 10);
    client
}

fn beside(x: u16, z: u16) -> impl Iterator<Item = (u16, u16)> {
    [(0, 1), (1, 0), (0, -1), (-1, 0), (1, 1), (-1, -1)]
        .into_iter()
        .map(move |(dx, dz): (i16, i16)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
        .filter(|&(x, z)| !rsmod::is_flagged(x, z, 0, 0x100 | 0x200000))
}

/// A spawned npc of that name: its nid and tile (level in `y`).
fn npc(engine: &Engine, name: &str) -> (Nid, u16, u8, u16) {
    let want = *engine.cache.npcs.debugnames.get(name).unwrap();
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == want)
        .map(|n| {
            let c = n.npc.pathing.coord;
            (n.npc.uid.nid(), c.x(), c.y(), c.z())
        })
        .unwrap_or_else(|| panic!("{name} is spawned"))
}

/// What an op shows: its boxes (taking `choices`) and chat lines.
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
    let mut t = Conversation::default();
    if !first.is_empty() {
        let more = converse(engine, client, choices, 300);
        assert!(more.unanswered.is_none(), "{:?}", more.unanswered);
        first.extend(more.texts);
        chat.extend(more.messages);
    }
    t.texts = first;
    t.messages = chat;
    t
}

/// A master's op (3 Get-task). An empty result: he said nothing from any side.
fn master(
    engine: &mut Engine,
    client: &mut HarnessClient,
    name: &str,
    choices: &[&str],
) -> Conversation {
    let (nid, x, y, z) = npc(engine, name);
    for (dx, dz) in [(0i16, 1i16), (1, 0), (0, -1), (-1, 0)] {
        let at = (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz));
        if rsmod::is_flagged(at.0, at.1, y, 0x100 | 0x200000) {
            continue;
        }
        engine.harness_telejump(client.pid, at.0, y, at.1);
        ticks(engine, client, 2);
        client.op_npc(3, nid);
        let t = shown(engine, client, choices);
        if !t.texts.is_empty() {
            return t;
        }
    }
    Conversation::default()
}

/// Attack, Defence, Strength, Hitpoints and Prayer: 99 is combat 126, 50 is combat 63.
fn set_combat(engine: &mut Engine, client: &HarnessClient, level: u16) {
    let player = engine.harness_player_mut(client.pid).unwrap();
    for skill in [0, 1, 2, 3, 5] {
        player.stats.levels[skill] = level;
        player.stats.base_levels[skill] = level;
    }
}

fn set_slayer(engine: &mut Engine, client: &HarnessClient, level: u16) {
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.stats.levels[SLAYER] = level;
    player.stats.base_levels[SLAYER] = level;
}

/// The quests (and, for Sumona, the multinpc state) each master needs.
fn unlock(engine: &mut Engine, client: &HarnessClient) {
    set_var(engine, client, "smki_1", 250);
    set_var(engine, client, "main_ics_var", 26);
    set_var(engine, client, "zombiequeen", 15);
}

/// Kills one `name` while on `task`: (kills left of 2, slayer xp gained). The monsters here are of
/// several widths, so it starts from each side of one in turn until the kill counts.
fn kill(engine: &mut Engine, client: &mut HarnessClient, name: &str, task: i32) -> (i32, i32) {
    set_var(engine, client, "slayer_target", task);
    set_var(engine, client, "slayer_count", 2);
    let before = engine.harness_player(client.pid).unwrap().stats.xp[SLAYER];
    let (nid, x, y, z) = npc(engine, name);
    let mut heard: Vec<String> = Vec::new();
    for (dx, dz) in [
        (-1i16, 0i16),
        (1, 0),
        (2, 0),
        (3, 0),
        (4, 0),
        (0, -1),
        (0, 1),
        (0, 2),
        (0, 3),
        (0, 4),
    ] {
        let at = (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz));
        if rsmod::is_flagged(at.0, at.1, y, 0x100 | 0x200000) {
            continue;
        }
        engine.harness_telejump(client.pid, at.0, y, at.1);
        life::set(
            engine.harness_player_mut(client.pid).unwrap(),
            99 * life::SCALE,
        );
        ticks(engine, client, 3);
        client.op_npc(2, nid);
        for tick in 0..60 {
            // One life point, so a hit kills.
            if let Some(n) = engine.get_npc_mut(nid) {
                n.npc.stats.levels[rs_pack::types::NpcStat::Hitpoints as usize] = 1;
            }
            if let Some(player) = engine.harness_player_mut(client.pid) {
                life::set(player, 99 * life::SCALE);
            }
            engine.tick();
            if tick % 20 == 0 {
                client.send(ClientProt::NoTimeout, &[]);
            }
            let packets = client.packets();
            heard.extend(
                HarnessClient::game_messages(&packets)
                    .into_iter()
                    .map(|(_, m)| m),
            );
            if var(engine, client, "slayer_count") < 2 {
                // The xp is queued on the killer, so it lands after the count.
                ticks(engine, client, 3);
                let after = engine.harness_player(client.pid).unwrap().stats.xp[SLAYER];
                return (var(engine, client, "slayer_count"), after - before);
            }
        }
    }
    let errors = engine.script_errors.take();
    panic!("{name} at {x},{z} was not killed: {heard:?} {errors:?}");
}

#[test]
fn sumona_asks_slayer_35() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "slayer_sumonarq", 3222, 3218);
        unlock(engine, &client);
        set_combat(engine, &client, 99);
        set_slayer(engine, &client, 34);
        master(engine, &mut client, SUMONA, &[]);
        assert_eq!(var(engine, &client, "slayer_target"), 0, "slayer too low");
        set_slayer(engine, &client, 35);
        set_combat(engine, &client, 50);
        master(engine, &mut client, SUMONA, &[]);
        assert_eq!(var(engine, &client, "slayer_target"), 0, "combat too low");
        assert_eq!(gems(engine, &client).1, 0);
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "no script errors: {errors:?}");
    });
}

#[test]
fn sumona_gives_a_task_and_a_gem() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "slayer_sumona", 3222, 3218);
        unlock(engine, &client);
        set_combat(engine, &client, 99);
        set_slayer(engine, &client, 99);
        let t = master(engine, &mut client, SUMONA, &["Okay, great!"]);
        let task = var(engine, &client, "slayer_target");
        let count = var(engine, &client, "slayer_count");
        assert!(SUMONA_TASKS.contains(&task), "task {task}; {:?}", t.texts);
        let amounts = match task {
            56 => 60..=89,
            26 | 59 => 30..=59,
            _ => 120..=184,
        };
        assert!(amounts.contains(&count), "task {task} count {count}");
        assert!(t.said("Your new task is to kill"), "{:?}", t.texts);
        assert_eq!(gems(engine, &client).1, 1, "the gem is given");
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "no script errors: {errors:?}");
    });
}

#[test]
fn duradel_asks_slayer_50() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "slayer_duradelrq", 3222, 3218);
        unlock(engine, &client);
        set_combat(engine, &client, 99);
        set_slayer(engine, &client, 49);
        master(engine, &mut client, DURADEL, &[]);
        assert_eq!(var(engine, &client, "slayer_target"), 0, "slayer too low");
        set_slayer(engine, &client, 50);
        set_combat(engine, &client, 50);
        master(engine, &mut client, DURADEL, &[]);
        assert_eq!(var(engine, &client, "slayer_target"), 0, "combat too low");
        assert_eq!(gems(engine, &client).1, 0);
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "no script errors: {errors:?}");
    });
}

#[test]
fn duradel_gives_a_task_and_a_gem() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "slayer_duradel", 3222, 3218);
        unlock(engine, &client);
        set_combat(engine, &client, 99);
        set_slayer(engine, &client, 99);
        let t = master(engine, &mut client, DURADEL, &["Okay, great!"]);
        let task = var(engine, &client, "slayer_target");
        let count = var(engine, &client, "slayer_count");
        assert!(DURADEL_TASKS.contains(&task), "task {task}; {:?}", t.texts);
        let amounts = match task {
            27 | 59 | 60 | 72 | 82 | 83 => 40..=79,
            94 => 4..=7,
            _ => 130..=199,
        };
        assert!(amounts.contains(&count), "task {task} count {count}");
        assert!(t.said("Your new task is to kill"), "{:?}", t.texts);
        assert_eq!(gems(engine, &client).1, 1, "the gem is given");
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "no script errors: {errors:?}");
    });
}

#[test]
fn kuradal_asks_slayer_75() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "slayer_kuradalrq", 3222, 3218);
        unlock(engine, &client);
        set_combat(engine, &client, 99);
        set_slayer(engine, &client, 74);
        master(engine, &mut client, KURADAL, &[]);
        assert_eq!(var(engine, &client, "slayer_target"), 0, "slayer too low");
        set_slayer(engine, &client, 75);
        set_combat(engine, &client, 50);
        master(engine, &mut client, KURADAL, &[]);
        assert_eq!(var(engine, &client, "slayer_target"), 0, "combat too low");
        assert_eq!(gems(engine, &client).1, 0);
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "no script errors: {errors:?}");
    });
}

#[test]
fn kuradal_gives_a_task_and_a_gem() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "slayer_kuradal", 3222, 3218);
        unlock(engine, &client);
        set_combat(engine, &client, 99);
        set_slayer(engine, &client, 99);
        let t = master(engine, &mut client, KURADAL, &["Okay, great!"]);
        let task = var(engine, &client, "slayer_target");
        let count = var(engine, &client, "slayer_count");
        assert!(KURADAL_TASKS.contains(&task), "task {task}; {:?}", t.texts);
        let amounts = match task {
            41 | 42 | 46 | 49 => 150..=249,
            30 => 190..=249,
            27 => 40..=89,
            48 => 180..=249,
            25 => 120..=199,
            35 => 170..=239,
            16 | 53 => 170..=249,
            29 => 150..=249,
            31 => 130..=219,
            59 => 60..=109,
            106 => 120..=169,
            94 => 4..=14,
            52 => 140..=219,
            72 => 40..=89,
            91 => 150..=239,
            60 => 40..=99,
            83 => 50..=99,
            101 => 80..=109,
            _ => 170..=249,
        };
        assert!(amounts.contains(&count), "task {task} count {count}");
        assert!(t.said("Your new task is to kill"), "{:?}", t.texts);
        assert_eq!(gems(engine, &client).1, 1, "the gem is given");
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "no script errors: {errors:?}");
    });
}

#[test]
fn high_masters_monsters_count_and_pay_slayer_xp() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "slayer_demon", 3222, 3218);
        set_combat(engine, &client, 99);
        set_slayer(engine, &client, 99);
        assert_eq!(kill(engine, &mut client, "black_demon", 30), (1, 1570));
        assert_eq!(kill(engine, &mut client, "iron_dragon", 59), (1, 1650));
        assert_eq!(kill(engine, &mut client, "slayer_abyssal", 42), (1, 1500));
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "no script errors: {errors:?}");
    });
}
