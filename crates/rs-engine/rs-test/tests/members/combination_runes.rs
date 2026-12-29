//! Combination runes and the binding necklace: a talisman and pure essence on the other
//! element's altar, half of it failing without the necklace, which Lvl-2 Enchant makes and
//! fifteen bindings destroy.
//! Sources: runescape.wiki "Runecrafting" rev 4290034 ("Combination runes"), "Combination
//! runes" rev 3624002 and "Binding necklace" rev 4300271.

#![cfg(since_647)]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_test::names::{BACKPACK, com};
use rs_test::runner;
use rs_util::Pid;
use std::sync::Mutex;
use rs_ver::TypeId;

/// Every engine in this binary shares rs-pathfinder's process-static
/// collision map: the cases take turns.
static TURN: Mutex<()> = Mutex::new(());

const MAGIC: usize = 6;
const RUNECRAFT: usize = 20;
/// The neck slot of the worn inv.
const NECK: u16 = 2;

/// Each altar's south-west tile, and a tile beside it.
const FIRE_ALTAR: (u16, u16) = (2584, 4837);
const BY_FIRE_ALTAR: (u16, u16) = (2583, 4838);
const EARTH_ALTAR: (u16, u16) = (2657, 4840);
const BY_EARTH_ALTAR: (u16, u16) = (2656, 4841);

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

/// `count` of `name` in `slot`: one stack for a rune, one item otherwise.
fn put(engine: &mut Engine, pid: Pid, slot: u16, name: &str, count: u32) {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let id = obj(engine, name);
    let player = engine.harness_player_mut(pid).unwrap();
    player.invs.get_mut(&inv).unwrap().set(slot, id, count);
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

/// The talisman in slot 0, `runes` of `rune` in slot 1 and `essence` pure essence after them.
fn pack(engine: &mut Engine, pid: Pid, talisman: &str, rune: &str, runes: u32, essence: u16) {
    put(engine, pid, 0, talisman, 1);
    put(engine, pid, 1, rune, runes);
    for slot in 0..essence {
        put(engine, pid, 2 + slot, "blankrune_high", 1);
    }
}

fn wear_necklace(engine: &mut Engine, pid: Pid) {
    let worn = engine.cache.invs.get_by_debugname("worn").unwrap().id;
    let id = obj(engine, "magic_emerald_necklace");
    let player = engine.harness_player_mut(pid).unwrap();
    player.invs.get_mut(&worn).unwrap().set(NECK, id, 1);
}

fn wearing(engine: &Engine, pid: Pid) -> bool {
    let worn = engine.cache.invs.get_by_debugname("worn").unwrap().id;
    let id = obj(engine, "magic_emerald_necklace");
    let player = engine.harness_player(pid).unwrap();
    player.invs.get(&worn).unwrap().total(id) > 0
}

fn xp(engine: &Engine, pid: Pid) -> i32 {
    engine.harness_player(pid).unwrap().stats.xp[RUNECRAFT]
}

/// Uses the rune in slot 1 on the altar.
fn bind(
    engine: &mut Engine,
    client: &mut HarnessClient,
    altar: &str,
    (x, z): (u16, u16),
    rune: &str,
) -> Vec<String> {
    let altar = loc(engine, altar);
    let rune = obj(engine, rune);
    client.op_loc_t(x, z, altar, BACKPACK, 1, rune);
    run(engine, client, 10)
}

#[test]
fn the_necklace_binds_every_essence_and_crumbles_after_fifteen() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = player_at(engine, "lavabinder", BY_FIRE_ALTAR);
        set_level(engine, client.pid, RUNECRAFT, 23);
        // The xp of level 23, in tenths: fifteen bindings outlast a boost's drain.
        engine.harness_player_mut(client.pid).unwrap().stats.xp[RUNECRAFT] = 62_910;
        wear_necklace(engine, client.pid);
        for binding in 1..=15 {
            pack(engine, client.pid, "earth_talisman", "earthrune", 10 * binding, 10);
            let before = xp(engine, client.pid);
            let lava = total(engine, client.pid, "lavarune");
            let said = bind(engine, &mut client, "altar_2482", FIRE_ALTAR, "earthrune");
            assert_eq!(total(engine, client.pid, "lavarune") - lava, 10, "{binding}: {said:?}");
            assert_eq!(total(engine, client.pid, "earthrune"), 10 * binding as i32 - 10);
            assert_eq!(total(engine, client.pid, "blankrune_high"), 0);
            assert_eq!(total(engine, client.pid, "earth_talisman"), 0);
            assert_eq!(xp(engine, client.pid) - before, 1050, "10.5 xp a rune");
            assert_eq!(wearing(engine, client.pid), binding < 15, "binding {binding}");
            // Clear the runes left over so the next pack's slot 1 is free.
            let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
            let player = engine.harness_player_mut(client.pid).unwrap();
            player.invs.get_mut(&inv).unwrap().clear();
        }
    });
}

#[test]
fn without_the_necklace_about_half_the_essence_fails() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = player_at(engine, "halfbinder", BY_EARTH_ALTAR);
        set_level(engine, client.pid, RUNECRAFT, 23);
        // All 26 or none of them binding has odds of about one in 30 million.
        pack(engine, client.pid, "fire_talisman", "firerune", 40, 26);
        let before = xp(engine, client.pid);
        let said = bind(engine, &mut client, "earth_altar", EARTH_ALTAR, "firerune");
        let lava = total(engine, client.pid, "lavarune");
        assert!(lava > 0 && lava < 26, "{lava} of 26: {said:?}");
        assert_eq!(total(engine, client.pid, "firerune"), 14);
        assert_eq!(total(engine, client.pid, "blankrune_high"), 0);
        assert_eq!(total(engine, client.pid, "fire_talisman"), 0);
        assert_eq!(xp(engine, client.pid) - before, lava * 100, "10 xp a rune");
    });
}

#[test]
fn binding_needs_the_level_and_the_talisman() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = player_at(engine, "nobinder", BY_EARTH_ALTAR);
        set_level(engine, client.pid, RUNECRAFT, 22);
        pack(engine, client.pid, "fire_talisman", "firerune", 5, 5);
        bind(engine, &mut client, "earth_altar", EARTH_ALTAR, "firerune");
        assert_eq!(total(engine, client.pid, "blankrune_high"), 5, "level 22");
        assert_eq!(total(engine, client.pid, "fire_talisman"), 1);

        set_level(engine, client.pid, RUNECRAFT, 23);
        put(engine, client.pid, 0, "water_talisman", 1);
        bind(engine, &mut client, "earth_altar", EARTH_ALTAR, "firerune");
        assert_eq!(total(engine, client.pid, "blankrune_high"), 5, "wrong talisman");
        assert_eq!(total(engine, client.pid, "lavarune"), 0);

        put(engine, client.pid, 0, "fire_talisman", 1);
        let said = bind(engine, &mut client, "earth_altar", EARTH_ALTAR, "firerune");
        assert_eq!(total(engine, client.pid, "blankrune_high"), 0, "{said:?}");
    });
}

#[test]
fn lvl_2_enchant_makes_the_binding_necklace() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = player_at(engine, "enchanter", (3222, 3218));
        set_level(engine, client.pid, MAGIC, 27);
        put(engine, client.pid, 0, "emerald_necklace", 1);
        put(engine, client.pid, 1, "airrune", 3);
        put(engine, client.pid, 2, "cosmicrune", 1);
        engine.tick();
        client.packets();
        let necklace = obj(engine, "emerald_necklace");
        client.if_button_t(com("magic:sb13"), u16::MAX, TypeId::NULL, BACKPACK, 0, necklace);
        let said = run(engine, &mut client, 6);
        assert_eq!(total(engine, client.pid, "magic_emerald_necklace"), 1, "{said:?}");
        assert_eq!(total(engine, client.pid, "airrune"), 0);
        assert_eq!(total(engine, client.pid, "cosmicrune"), 0);
    });
}
