//! Cabin Fever at 647: the hull repair that moves the quest on, and the sinking that ends it. The
//! stage numbers are this port's (the cache gives only varplayer_655 and its complete value 140;
//! see content/647/scripts/quests/quest_cabinfever/configs). The minigame's tiles are the map
//! l28_75's (origin 1792, 4800).

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::runner;
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

fn varp(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .varps
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no varp {name}"))
        .id
}

/// A varbit's base varp and bits, from the cache's varpbit config (fever_* on fever_cannon_var and
/// fever_extra_var); a plain varp name has none.
fn bits(name: &str) -> Option<(&'static str, u32, u32)> {
    Some(match name {
        "fever_cannon" => ("fever_cannon_var", 1, 4),
        "fever_cannon_ammo" => ("fever_cannon_var", 7, 8),
        "fever_holes_in_the_hull" => ("fever_cannon_var", 28, 31),
        "fever_hole_1" => ("fever_extra_var", 2, 3),
        "fever_hole_2" => ("fever_extra_var", 6, 7),
        "fever_hole_3" => ("fever_extra_var", 8, 9),
        _ => return None,
    })
}

fn raw(engine: &Engine, client: &HarnessClient, base: &str) -> i32 {
    let id = varp(engine, base);
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(id.g2())
        .as_int()
}

fn set(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let (base, value) = match bits(name) {
        Some((base, start, end)) => {
            let mask = (((1u64 << (end - start + 1)) - 1) as i32) << start;
            let old = raw(engine, client, base);
            (base, (old & !mask) | ((value << start) & mask))
        }
        None => (name, value),
    };
    let id = varp(engine, base);
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(id.g2(), VarValue::Int(value));
}

fn get(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    match bits(name) {
        Some((base, start, end)) => {
            let mask = ((1u64 << (end - start + 1)) - 1) as i32;
            (raw(engine, client, base) >> start) & mask
        }
        None => raw(engine, client, name),
    }
}

fn total(engine: &Engine, client: &HarnessClient, obj: &str) -> u32 {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let obj = engine.cache.objs.get_by_debugname(obj).unwrap().id;
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .map_or(0, |i| i.total(obj))
}

fn loc(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .locs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no loc {name}"))
        .id
}

#[test]
fn sealing_the_last_hole_plugs_the_hull() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let _ = engine.script_errors.take();
        engine.harness_reset();
        let mut client = engine.harness_login_returning("cf_holes").expect("login");
        for _ in 0..10 {
            engine.tick();
        }
        // Our ship's third hole: level 0, 24,30 of l28_75.
        let (x, z) = (1792 + 24, 4800 + 30);
        engine.harness_telejump(client.pid, x, 0, z - 1);
        set(engine, &client, "varplayer_655", 30);
        set(engine, &client, "fever_hole_1", 2);
        set(engine, &client, "fever_hole_2", 2);
        set(engine, &client, "fever_hole_3", 1);
        let paste = engine.cache.objs.get_by_debugname("swamppaste").unwrap().id;
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .invs
            .get_mut(&inv)
            .unwrap()
            .set(0, paste, 1);
        for _ in 0..3 {
            engine.tick();
        }
        client.packets();
        let hull = loc(engine, "fever_multi_hole_3");
        client.op_loc(1, x, z, hull);
        for _ in 0..12 {
            engine.tick();
        }
        assert_eq!(get(engine, &client, "fever_hole_3"), 2, "sealed");
        assert_eq!(get(engine, &client, "varplayer_655"), 40, "holes plugged");
        assert_eq!(total(engine, &client, "swamppaste"), 0, "the paste is used");
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "{errors:?}");
    });
}

#[test]
fn the_third_cannonball_sinks_the_enemy_and_ends_the_quest() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let _ = engine.script_errors.take();
        engine.harness_reset();
        let mut client = engine.harness_login_returning("cf_sink").expect("login");
        for _ in 0..10 {
            engine.tick();
        }
        // Our cannon: level 1, 24,33 of l28_75.
        let (x, z) = (1792 + 24, 4800 + 33);
        engine.harness_telejump(client.pid, x - 1, 1, z);
        set(engine, &client, "varplayer_655", 70);
        set(engine, &client, "fever_holes_in_the_hull", 2);
        set(engine, &client, "fever_cannon_ammo", 2);
        set(engine, &client, "fever_cannon", 3);
        for _ in 0..3 {
            engine.tick();
        }
        client.packets();
        let qp = get(engine, &client, "qp");
        let cannon = loc(engine, "fever_multi_cannon");
        client.op_loc(1, x, z, cannon);
        for _ in 0..30 {
            engine.tick();
        }
        assert_eq!(get(engine, &client, "varplayer_655"), 140, "complete");
        assert_eq!(get(engine, &client, "qp"), qp + 2, "two quest points");
        assert_eq!(total(engine, &client, "fever_piracy_book"), 1, "the book");
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "{errors:?}");
    });
}
