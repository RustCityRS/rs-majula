//! The astral altar on Lunar Isle: after Lunar Diplomacy, Runecrafting 40 binds pure essence
//! into astral runes for 8.75 xp, two an essence from 82, with no talisman.
//! Sources: runescape.wiki "Runecrafting" rev 4290034 and "Astral altar" rev 4161204.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::names::BACKPACK;
use rs_test::runner;
use rs_ver::TypeId;
use rs_util::Pid;
use std::sync::Mutex;

/// Every engine in this binary shares rs-pathfinder's process-static
/// collision map: the cases take turns.
static TURN: Mutex<()> = Mutex::new(());

const RUNECRAFT: usize = 20;

/// altar_17010's south-west tile (m33_60, 45,23), and the tile south of it.
const ALTAR: (u16, u16) = (2157, 3863);
const BY_ALTAR: (u16, u16) = (2158, 3862);

/// ^lunar_diplomacy_complete.
const LUNAR_DONE: i32 = 190;

fn obj(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .objs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no obj {name}"))
        .id
}

fn altar(engine: &Engine) -> TypeId {
    engine
        .cache
        .locs
        .get_by_debugname("altar_17010")
        .expect("altar_17010")
        .id
}

fn set_quest(engine: &mut Engine, pid: Pid, value: i32) {
    let bit = engine
        .cache
        .varpbits
        .get_by_debugname("lunar_quest_main")
        .unwrap();
    let (varp, lsb, msb) = (bit.basevar, bit.start_bit as u32, bit.end_bit as u32);
    let mask = ((1i64 << (msb - lsb + 1)) - 1) as i32;
    let vars = &mut engine.harness_player_mut(pid).unwrap().vars;
    let cur = vars.get(varp).as_int();
    vars.set(varp, VarValue::Int((cur & !(mask << lsb)) | ((value & mask) << lsb)));
}

fn player(engine: &mut Engine, name: &str, level: u16, quest: i32) -> HarnessClient {
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    engine.tick();
    engine.harness_telejump(client.pid, BY_ALTAR.0, 0, BY_ALTAR.1);
    engine.tick();
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.stats.levels[RUNECRAFT] = level;
    player.stats.base_levels[RUNECRAFT] = level;
    set_quest(engine, client.pid, quest);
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

fn run(engine: &mut Engine, client: &mut HarnessClient) -> Vec<String> {
    let mut said = Vec::new();
    for _ in 0..10 {
        engine.tick();
        said.extend(
            HarnessClient::game_messages(&client.packets())
                .into_iter()
                .map(|(_, t)| t),
        );
    }
    said
}

fn craft(engine: &mut Engine, client: &mut HarnessClient) -> Vec<String> {
    let altar = altar(engine);
    client.op_loc(1, ALTAR.0, ALTAR.1, altar);
    run(engine, client)
}

fn xp(engine: &Engine, pid: Pid) -> i32 {
    engine.harness_player(pid).unwrap().stats.xp[RUNECRAFT]
}

#[test]
fn the_astral_altar_needs_lunar_diplomacy_and_level_40() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        for (name, level, quest) in [("noquest", 40, LUNAR_DONE - 1), ("lowlevel", 39, LUNAR_DONE)] {
            let mut client = player(engine, name, level, quest);
            give(engine, client.pid, 0, "blankrune_high", 3);
            let before = xp(engine, client.pid);
            let said = craft(engine, &mut client);
            assert_eq!(total(engine, client.pid, "astralrune"), 0, "{name}: {said:?}");
            assert_eq!(total(engine, client.pid, "blankrune_high"), 3, "{name}");
            assert_eq!(xp(engine, client.pid), before, "{name}");
        }
    });
}

#[test]
fn the_astral_altar_binds_pure_essence() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = player(engine, "moonbinder", 40, LUNAR_DONE);
        give(engine, client.pid, 0, "blankrune_high", 5);
        give(engine, client.pid, 5, "blankrune", 2);
        let before = xp(engine, client.pid);
        let said = craft(engine, &mut client);
        assert_eq!(total(engine, client.pid, "astralrune"), 5, "{said:?}");
        assert_eq!(total(engine, client.pid, "blankrune_high"), 0);
        assert_eq!(total(engine, client.pid, "blankrune"), 2);
        // 5 x 8.75 = 43.75, kept in tenths.
        assert_eq!(xp(engine, client.pid) - before, 437);
    });
}

#[test]
fn level_82_binds_two_astrals_from_essence_used_on_the_altar() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = player(engine, "moonmaster", 82, LUNAR_DONE);
        give(engine, client.pid, 0, "blankrune_high", 4);
        let before = xp(engine, client.pid);
        let altar = altar(engine);
        let essence = obj(engine, "blankrune_high");
        client.op_loc_t(ALTAR.0, ALTAR.1, altar, BACKPACK, 0, essence);
        let said = run(engine, &mut client);
        assert_eq!(total(engine, client.pid, "astralrune"), 8, "{said:?}");
        assert_eq!(xp(engine, client.pid) - before, 350);
    });
}

#[test]
fn a_tiara_is_not_bound_on_the_astral_altar() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = player(engine, "moontiara", 40, LUNAR_DONE);
        give(engine, client.pid, 0, "tiara", 1);
        let altar = altar(engine);
        let tiara = obj(engine, "tiara");
        client.op_loc_t(ALTAR.0, ALTAR.1, altar, BACKPACK, 0, tiara);
        let said = run(engine, &mut client);
        assert_eq!(total(engine, client.pid, "tiara"), 1, "{said:?}");
        assert!(said.iter().any(|m| m == "Nothing interesting happens."), "{said:?}");
    });
}
