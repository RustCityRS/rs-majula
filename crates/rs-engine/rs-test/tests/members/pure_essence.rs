//! Pure essence: a member with Mining 30 mines it from the essence mine's rocks, the air to body
//! altars take it or rune essence, the members' altars take it alone, and Drezel takes either.
//! Sources: runescape.wiki "Pure essence" rev 4215502, "Runecrafting" rev 4290034 and "Priest in
//! Peril" rev 4298878.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_test::names::BACKPACK;
use rs_test::runner;
use rs_util::Pid;
use rs_pack::cache::VarValue;
use std::sync::Mutex;
use rs_ver::TypeId;

/// Every engine in this binary shares rs-pathfinder's process-static
/// collision map: the cases take turns.
static TURN: Mutex<()> = Mutex::new(());

const MINING: usize = 14;
const RUNECRAFT: usize = 20;

/// The essence mine's south-west rock, and the tile beside it.
const ROCK: (u16, u16) = (2891, 4847);
const BY_ROCK: (u16, u16) = (2890, 4847);
const AIR_ALTAR: (u16, u16) = (2843, 4833);
const BY_AIR_ALTAR: (u16, u16) = (2841, 4830);
const CHAOS_ALTAR: (u16, u16) = (2270, 4841);
const BY_CHAOS_ALTAR: (u16, u16) = (2269, 4842);
/// Drezel in the Paterdomus mausoleum.
const DREZEL: (u16, u16) = (3440, 9895);

fn obj(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .objs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no obj {name}"))
        .id
}

fn loc(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .locs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no loc {name}"))
        .id
}

fn player_at(engine: &mut Engine, name: &str, (x, z): (u16, u16)) -> HarnessClient {
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    engine.tick();
    engine.harness_telejump(client.pid, x, 0, z);
    engine.tick();
    client.packets();
    client
}

fn give(engine: &mut Engine, pid: Pid, slot: u16, name: &str, count: u32) {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let id = obj(engine, name);
    let player = engine.harness_player_mut(pid).unwrap();
    let backpack = player.invs.get_mut(&inv).unwrap();
    for i in 0..count {
        backpack.set(slot + i as u16, id, 1);
    }
}

fn total(engine: &Engine, pid: Pid, name: &str) -> i32 {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let id = obj(engine, name);
    let player = engine.harness_player(pid).unwrap();
    player.invs.get(&inv).unwrap().total(id) as i32
}

fn set_level(engine: &mut Engine, pid: Pid, stat: usize, level: u16) {
    let player = engine.harness_player_mut(pid).unwrap();
    player.stats.levels[stat] = level;
    player.stats.base_levels[stat] = level;
}

fn run(engine: &mut Engine, client: &mut HarnessClient, ticks: u32) -> Vec<String> {
    let mut said = Vec::new();
    for _ in 0..ticks {
        engine.tick();
        said.extend(
            HarnessClient::game_messages(&client.packets())
                .into_iter()
                .map(|(_, t)| t),
        );
    }
    said
}

/// The first essence a player of this Mining level gets from the rock.
fn mine_at(engine: &mut Engine, name: &str, level: u16) -> (i32, i32) {
    let rock = loc(engine, "blankrunestone");
    let mut client = player_at(engine, name, BY_ROCK);
    set_level(engine, client.pid, MINING, level);
    give(engine, client.pid, 0, "bronze_pickaxe", 1);
    client.op_loc(1, ROCK.0, ROCK.1, rock);
    let mut said = Vec::new();
    for _ in 0..40 {
        said.extend(run(engine, &mut client, 1));
        let got = (
            total(engine, client.pid, "blankrune"),
            total(engine, client.pid, "blankrune_high"),
        );
        if got != (0, 0) {
            return got;
        }
    }
    panic!("mined nothing; the game said {said:?}");
}

#[test]
fn mining_30_yields_pure_essence() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (rune, pure) = mine_at(engine, "miner29", 29);
        assert!(rune > 0 && pure == 0, "Mining 29: {rune} rune, {pure} pure");
        let (rune, pure) = mine_at(engine, "miner30", 30);
        assert!(pure > 0 && rune == 0, "Mining 30: {rune} rune, {pure} pure");
    });
}

#[test]
fn the_chaos_altar_takes_pure_essence_alone() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let altar = loc(engine, "altar_2487");
        let essence = obj(engine, "blankrune");
        let mut client = player_at(engine, "chaosbinder", BY_CHAOS_ALTAR);
        set_level(engine, client.pid, RUNECRAFT, 35);
        give(engine, client.pid, 0, "blankrune", 5);
        let xp = engine.harness_player(client.pid).unwrap().stats.xp[RUNECRAFT];

        client.op_loc(1, CHAOS_ALTAR.0, CHAOS_ALTAR.1, altar);
        let said = run(engine, &mut client, 10);
        assert_eq!(total(engine, client.pid, "chaosrune"), 0, "{said:?}");
        client.op_loc_t(CHAOS_ALTAR.0, CHAOS_ALTAR.1, altar, BACKPACK, 0, essence);
        let said = run(engine, &mut client, 10);
        assert_eq!(total(engine, client.pid, "chaosrune"), 0, "{said:?}");
        assert_eq!(total(engine, client.pid, "blankrune"), 5);

        give(engine, client.pid, 5, "blankrune_high", 3);
        client.op_loc(1, CHAOS_ALTAR.0, CHAOS_ALTAR.1, altar);
        let said = run(engine, &mut client, 10);
        assert_eq!(total(engine, client.pid, "chaosrune"), 3, "{said:?}");
        assert_eq!(total(engine, client.pid, "blankrune"), 5);
        assert_eq!(total(engine, client.pid, "blankrune_high"), 0);
        let player = engine.harness_player(client.pid).unwrap();
        assert_eq!(player.stats.xp[RUNECRAFT] - xp, 255, "8.5 xp an essence");
    });
}

#[test]
fn the_air_altar_takes_both_essences() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let altar = loc(engine, "air_altar");
        let pure = obj(engine, "blankrune_high");
        let mut client = player_at(engine, "airbinder", BY_AIR_ALTAR);
        give(engine, client.pid, 0, "blankrune_high", 2);
        give(engine, client.pid, 2, "blankrune", 3);
        client.op_loc_t(AIR_ALTAR.0, AIR_ALTAR.1, altar, BACKPACK, 0, pure);
        let said = run(engine, &mut client, 10);
        assert_eq!(total(engine, client.pid, "airrune"), 5, "{said:?}");
        assert_eq!(total(engine, client.pid, "blankrune"), 0);
        assert_eq!(total(engine, client.pid, "blankrune_high"), 0);
    });
}

#[test]
fn drezel_takes_pure_essence() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let pure = obj(engine, "blankrune_high");
        let drezel = engine
            .cache
            .npcs
            .get_by_debugname("drezel")
            .expect("drezel")
            .id;
        let varp = engine
            .cache
            .varps
            .get_by_debugname("priestperil")
            .unwrap()
            .id;
        let mut client = player_at(engine, "essencebearer", (DREZEL.0, DREZEL.1 - 1));
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .vars
            .set(varp.g2(), VarValue::Int(10));
        give(engine, client.pid, 0, "blankrune_high", 4);
        let nid = engine
            .npc_list
            .npcs
            .iter()
            .flatten()
            .find(|n| n.npc.uid.id() == drezel)
            .map(|n| n.npc.uid.nid())
            .expect("drezel spawned");
        client.op_npc_t(nid, BACKPACK, 0, pure);
        let said = run(engine, &mut client, 10);
        assert_eq!(total(engine, client.pid, "blankrune_high"), 0, "{said:?}");
        let player = engine.harness_player(client.pid).unwrap();
        assert_eq!(player.vars.get(varp.g2()).as_int(), 14);
    });
}
