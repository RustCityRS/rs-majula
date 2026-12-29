//! Essence pouches: fill, empty, check, the decay of the larger three, the
//! Dark mage's repair and a drop. Sources are with the content,
//! `skill_runecraft/scripts/essence_pouch.rs2`.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_test::runner;
use rs_test::world;
use rs_util::{Nid, Pid};
use rs_ver::TypeId;
use rsmod::rsmod::collision::collision_strategy::CollisionType;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const RUNECRAFT: usize = 20;
/// The backpack component, and its buttons for an obj's iops.
const BACKPACK: i32 = 149 << 16;
const FILL: u8 = 1;
const EMPTY: u8 = 2;
const CHECK: u8 = 3;
const DROP: u8 = 8;
const AIR_ALTAR: (u16, u16, u16) = (2478, 2843, 4833);

fn npc_type(engine: &Engine, name: &str) -> TypeId {
    engine.cache.npcs.get_by_debugname(name).expect(name).id
}

fn obj(engine: &Engine, name: &str) -> TypeId {
    engine.cache.objs.get_by_debugname(name).expect(name).id
}

fn give(engine: &mut Engine, pid: Pid, inv: &str, slot: u16, name: &str, num: u32) {
    let obj = obj(engine, name);
    let inv = engine.cache.invs.get_by_debugname(inv).unwrap().id;
    let player = engine.harness_player_mut(pid).unwrap();
    player.invs.get_mut(&inv).unwrap().set(slot, obj, num);
}

fn count(engine: &Engine, pid: Pid, inv: &str, name: &str) -> u32 {
    let obj = obj(engine, name);
    let inv = engine.cache.invs.get_by_debugname(inv).unwrap().id;
    engine
        .harness_player(pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap()
        .total(obj)
}

fn player(engine: &mut Engine, name: &str) -> HarnessClient {
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    for _ in 0..3 {
        engine.tick();
    }
    client.packets();
    client
}

fn ticks(engine: &mut Engine, client: &mut HarnessClient, n: u32) -> Vec<String> {
    let mut said = Vec::new();
    for _ in 0..n {
        engine.tick();
        said.extend(
            HarnessClient::game_messages(&client.packets())
                .into_iter()
                .map(|(_, t)| t),
        );
    }
    said
}

fn beside(engine: &mut Engine, client: &mut HarnessClient, name: &str) -> Nid {
    let id = npc_type(engine, name);
    let (nid, x, y, z) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        // Leeches also spawn in square 47_76, which is not the Abyss.
        .filter(|n| n.npc.uid.id() == id)
        .filter(|n| name != "abyssal_leech" || n.npc.pathing.coord.z() / 64 == 75)
        .map(|n| (n.npc.uid.nid(), n.npc.pathing.coord))
        .map(|(nid, c)| (nid, c.x(), c.y(), c.z()))
        .next()
        .unwrap_or_else(|| panic!("{name} is spawned"));
    world::calm(engine, x, z, 16);
    let (sx, sz) = [(1i8, 0i8), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .filter(|&(dx, dz)| rsmod::can_travel(y, x, z, dx, dz, 1, 0, CollisionType::Normal))
        .map(|(dx, dz)| {
            (
                x.wrapping_add_signed(dx as i16),
                z.wrapping_add_signed(dz as i16),
            )
        })
        .find(|&(x, z)| !rsmod::is_flagged(x, z, y, 0x100 | 0x200000))
        .expect("a walkable tile beside the npc");
    engine.harness_telejump(client.pid, sx, y, sz);
    for _ in 0..3 {
        engine.tick();
    }
    client.packets();
    nid
}

/// A logged-in player with `level` Runecraft, `pouch` in the first slot and
/// `essence` loose `blankrune` after it.
fn holder(engine: &mut Engine, name: &str, level: u16, pouch: &str, essence: u16) -> HarnessClient {
    let client = player(engine, name);
    let p = engine.harness_player_mut(client.pid).unwrap();
    p.stats.levels[RUNECRAFT] = level;
    p.stats.base_levels[RUNECRAFT] = level;
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let p = engine.harness_player_mut(client.pid).unwrap();
    p.invs.get_mut(&inv).unwrap().clear();
    give(engine, client.pid, "inv", 0, pouch, 1);
    for slot in 1..=essence {
        give(engine, client.pid, "inv", slot, "blankrune", 1);
    }
    client
}

/// Clicks an op on the backpack's first slot and returns what was said.
fn click(engine: &mut Engine, client: &mut HarnessClient, op: u8, name: &str) -> Vec<String> {
    let obj = obj(engine, name);
    client.if_button(op, BACKPACK, 0, obj);
    ticks(engine, client, 2)
}

fn essence(engine: &Engine, client: &HarnessClient) -> u32 {
    count(engine, client.pid, "inv", "blankrune")
}

#[test]
fn a_small_pouch_fills_checks_and_empties() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = holder(engine, "pouch_small", 1, "rcu_pouch_small", 5);
        click(engine, &mut client, FILL, "rcu_pouch_small");
        assert_eq!(essence(engine, &client), 2, "three go in");
        let said = click(engine, &mut client, FILL, "rcu_pouch_small");
        assert!(said.iter().any(|m| m == "Your pouch is full."), "{said:?}");
        assert_eq!(essence(engine, &client), 2);
        let said = click(engine, &mut client, CHECK, "rcu_pouch_small");
        assert!(
            said.is_empty(),
            "no line with contents is recorded: {said:?}"
        );
        click(engine, &mut client, EMPTY, "rcu_pouch_small");
        assert_eq!(essence(engine, &client), 5);
        for op in [EMPTY, CHECK] {
            let said = click(engine, &mut client, op, "rcu_pouch_small");
            assert!(
                said.iter()
                    .any(|m| m == "There are no essences in your pouch."),
                "{said:?}"
            );
        }
    });
}

#[test]
fn a_medium_pouch_needs_twenty_five_runecraft() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = holder(engine, "pouch_level", 24, "rcu_pouch_medium", 10);
        click(engine, &mut client, FILL, "rcu_pouch_medium");
        assert_eq!(essence(engine, &client), 10, "refused");
        engine.harness_player_mut(client.pid).unwrap().stats.levels[RUNECRAFT] = 25;
        click(engine, &mut client, FILL, "rcu_pouch_medium");
        assert_eq!(essence(engine, &client), 4, "six go in");
    });
}

#[test]
fn pouch_essence_is_crafted_after_emptying() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = holder(engine, "pouch_crafter", 1, "rcu_pouch_small", 3);
        let pid = client.pid;
        click(engine, &mut client, FILL, "rcu_pouch_small");
        give(engine, pid, "inv", 1, "blankrune", 1);
        engine.harness_telejump(pid, 2842, 0, 4830);
        ticks(engine, &mut client, 3);
        let (altar, x, z) = AIR_ALTAR;
        client.op_loc(1, x, z, TypeId::from_int(altar as i32));
        ticks(engine, &mut client, 25);
        assert_eq!(
            count(engine, pid, "inv", "airrune"),
            1,
            "the pouch is kept back"
        );
        click(engine, &mut client, EMPTY, "rcu_pouch_small");
        assert_eq!(essence(engine, &client), 3);
        client.op_loc(1, x, z, TypeId::from_int(altar as i32));
        ticks(engine, &mut client, 25);
        assert_eq!(count(engine, pid, "inv", "airrune"), 4);
    });
}

#[test]
fn a_giant_pouch_decays_and_the_dark_mage_repairs_it() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = holder(engine, "pouch_giant", 75, "rcu_pouch_giant", 14);
        let pid = client.pid;
        // Ten fills of twelve are the first stage's 120 essence.
        for _ in 0..9 {
            click(engine, &mut client, FILL, "rcu_pouch_giant");
            click(engine, &mut client, EMPTY, "rcu_pouch_giant");
        }
        assert_eq!(count(engine, pid, "inv", "rcu_pouch_giant"), 1);
        let said = click(engine, &mut client, FILL, "rcu_pouch_giant");
        assert!(
            said.iter()
                .any(|m| m == "Your pouch has decayed through use."),
            "{said:?}"
        );
        assert_eq!(count(engine, pid, "inv", "rcu_pouch_giant_degrade"), 1);
        click(engine, &mut client, EMPTY, "rcu_pouch_giant_degrade");
        assert_eq!(essence(engine, &client), 14, "what was inside stays");
        click(engine, &mut client, FILL, "rcu_pouch_giant_degrade");
        assert_eq!(essence(engine, &client), 5, "nine go in");
        click(engine, &mut client, EMPTY, "rcu_pouch_giant_degrade");

        let nid = beside(engine, &mut client, "rcu_zammy_mage2");
        client.op_npc(3, nid);
        ticks(engine, &mut client, 8);
        assert_eq!(count(engine, pid, "inv", "rcu_pouch_giant"), 1, "repaired");
        click(engine, &mut client, FILL, "rcu_pouch_giant");
        assert_eq!(essence(engine, &client), 2, "twelve go in");
    });
}

#[test]
fn a_dropped_pouch_loses_its_essence() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = holder(engine, "pouch_dropper", 1, "rcu_pouch_small", 3);
        let pid = client.pid;
        click(engine, &mut client, FILL, "rcu_pouch_small");
        click(engine, &mut client, DROP, "rcu_pouch_small");
        assert_eq!(count(engine, pid, "inv", "rcu_pouch_small"), 0);
        give(engine, pid, "inv", 0, "rcu_pouch_small", 1);
        let said = click(engine, &mut client, EMPTY, "rcu_pouch_small");
        assert!(
            said.iter()
                .any(|m| m == "There are no essences in your pouch."),
            "{said:?}"
        );
        assert_eq!(essence(engine, &client), 0);
    });
}
