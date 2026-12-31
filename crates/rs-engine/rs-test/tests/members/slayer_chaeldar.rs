//! Chaeldar's requirements and task list (`skill_slayer`), Chaeldar.wiki (May 2011) and the Jagex
//! Knowledge Base's amounts (May 2011).

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::life;
use rs_test::runner;
use rs_test::world;
use rs_test::talk::{Conversation, converse, settexts};
use rs_util::Nid;
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const SLAYER: usize = 18;
const FIRE_GIANTS: i32 = 16;
const SPIDERS_FEVER: i32 = 69;
const CHAELDAR: &str = "slayer_master_4";
const CHAELDAR_TASKS: [i32; 24] = [
    16, 18, 25, 28, 32, 35, 36, 37, 38, 39, 40, 41, 43, 45, 46, 48, 49, 50, 53, 56, 58, 69, 70, 80,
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

/// A spawned npc of that name on the ground level: its nid and tile.
fn npc(engine: &Engine, name: &str) -> (Nid, u16, u16) {
    npc_other(engine, name, None)
}

/// As `npc`, passing over one already used (a killed npc stays listed until it respawns).
fn npc_other(engine: &Engine, name: &str, skip: Option<Nid>) -> (Nid, u16, u16) {
    let want = *engine.cache.npcs.debugnames.get(name).unwrap();
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| {
            n.npc.uid.id() == want && n.npc.pathing.coord.y() == 0 && Some(n.npc.uid.nid()) != skip
        })
        .map(|n| {
            let c = n.npc.pathing.coord;
            (n.npc.uid.nid(), c.x(), c.z())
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

/// A master's op (1 Talk-to, 3 Get-task).
fn master(
    engine: &mut Engine,
    client: &mut HarnessClient,
    name: &str,
    op: u8,
    choices: &[&str],
) -> Conversation {
    let (nid, x, z) = npc(engine, name);
    for at in beside(x, z) {
        engine.harness_telejump(client.pid, at.0, 0, at.1);
        ticks(engine, client, 2);
        client.op_npc(op, nid);
        let t = shown(engine, client, choices);
        if !t.texts.is_empty() {
            return t;
        }
    }
    panic!("{name} was never reached");
}

/// Sets the combat stats so the combat level is well above (`99`) or below (`1`) a master's.
fn set_combat(engine: &mut Engine, client: &HarnessClient, level: u16) {
    let player = engine.harness_player_mut(client.pid).unwrap();
    for skill in [0, 1, 2] {
        player.stats.levels[skill] = level;
        player.stats.base_levels[skill] = level;
    }
}

/// Kills one `name` while on `task`: (kills left of 2, slayer xp gained). Both monsters here are
/// two tiles wide, so it starts from each side of one in turn until the kill counts.
fn kill(engine: &mut Engine, client: &mut HarnessClient, name: &str, task: i32) -> (i32, i32) {
    set_var(engine, client, "slayer_target", task);
    set_var(engine, client, "slayer_count", 2);
    let before = engine.harness_player(client.pid).unwrap().stats.xp[SLAYER];
    world::ready_to_fight(client);
    let (nid, x, z) = npc(engine, name);
    let mut heard: Vec<String> = Vec::new();
    for (dx, dz) in [(-1i16, 0i16), (2, 0), (0, -1), (0, 2), (-1, 1), (2, 1)] {
        let at = (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz));
        if rsmod::is_flagged(at.0, at.1, 0, 0x100 | 0x200000) {
            continue;
        }
        engine.harness_telejump(client.pid, at.0, 0, at.1);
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
fn chaeldar_asks_combat_70_and_lost_city() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "slayer_chareq", 3222, 3218);
        set_var(engine, &client, "zanaris", 6);
        set_combat(engine, &client, 40);
        let t = master(engine, &mut client, CHAELDAR, 3, &[]);
        assert!(t.said("not strong enough"), "{:?}", t.texts);
        assert_eq!(var(engine, &client, "slayer_target"), 0, "combat too low");

        set_combat(engine, &client, 99);
        set_var(engine, &client, "zanaris", 0);
        let (nid, x, z) = npc(engine, CHAELDAR);
        let at = beside(x, z).next().expect("a tile beside Chaeldar");
        engine.harness_telejump(client.pid, at.0, 0, at.1);
        ticks(engine, &mut client, 2);
        client.op_npc(3, nid);
        shown(engine, &mut client, &[]);
        assert_eq!(var(engine, &client, "slayer_target"), 0, "no quest");
        assert_eq!(gems(engine, &client).1, 0);
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "no script errors: {errors:?}");
    });
}

#[test]
fn chaeldar_gives_a_task_and_a_gem() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "slayer_cha", 3222, 3218);
        set_combat(engine, &client, 99);
        set_var(engine, &client, "zanaris", 6);
        let t = master(engine, &mut client, CHAELDAR, 3, &["Okay, great!"]);
        let task = var(engine, &client, "slayer_target");
        let count = var(engine, &client, "slayer_count");
        assert!(CHAELDAR_TASKS.contains(&task), "task {task}; {:?}", t.texts);
        let amounts = match task {
            58 => 30..=59,
            56 => 60..=89,
            _ => 110..=169,
        };
        assert!(amounts.contains(&count), "task {task} count {count}");
        assert!(t.said("Your new task is to kill"), "{:?}", t.texts);
        assert_eq!(gems(engine, &client).1, 1, "the gem is given");
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "no script errors: {errors:?}");
    });
}

#[test]
fn chaeldars_monsters_count_and_pay_slayer_xp() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "slayer_firegiant", 3222, 3218);
        set_combat(engine, &client, 99);
        let giant = kill(engine, &mut client, "firegiant", FIRE_GIANTS);
        assert_eq!(giant, (1, 1110));
        // A fever spider is a spider to Turael and a fever spider to Chaeldar. It takes Slayer 42
        // to fight (skill_slayer/scripts/slayer_protection.rs2).
        let player = engine.harness_player_mut(client.pid).unwrap();
        player.stats.levels[SLAYER] = 42;
        player.stats.base_levels[SLAYER] = 42;
        let spider = kill(engine, &mut client, "deal_fever_spiders1", SPIDERS_FEVER);
        assert_eq!(spider, (1, 400));
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "no script errors: {errors:?}");
    });
}
