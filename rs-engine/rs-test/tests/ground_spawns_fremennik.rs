//! Ground-item spawns at 2011 (rev 647) in the Fremennik Province and Troll Country, members:
//! Rellekka, its beaches and islands, the doogle leaves east of town, and Trollweiss Mountain.
//!
//! 647's `maps/o*.jm2` start from 289's spawns. Each is checked against the 2011 wiki (item and
//! place pages near May 2011) and cache 786's map, with Void-634 as a hint; each file's header
//! names its sources. The cases check one spawn per map square (it lies on its tile, and a
//! player takes it) and how many spawns each square holds. Other areas have their own
//! `ground_spawns_<area>.rs`.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_entity::lifetime::EntityLifeTime;
use rs_test::runner;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

/// Where a player stands to take a spawn: on its tile when that is open floor, else on an open
/// tile beside it (a spawn on a table or counter).
fn stand_for(x: u16, level: u8, z: u16) -> (u16, u16) {
    if rsmod::is_flagged(x, z, level, 0x100 | 0x200000) {
        next_to(x, level, z)
    } else {
        (x, z)
    }
}

/// An open tile beside a spawn with no wall between it and the spawn: each neighbour with the
/// wall flag of its side facing the spawn (a wall on the west side of the tile to the east, etc.).
fn next_to(x: u16, level: u8, z: u16) -> (u16, u16) {
    [(1i16, 0i16, 0x80), (-1, 0, 0x8), (0, 1, 0x20), (0, -1, 0x2)]
        .into_iter()
        .map(|(dx, dz, wall)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz), wall))
        .find(|&(x, z, wall)| !rsmod::is_flagged(x, z, level, 0x100 | 0x200000 | wall))
        .map(|(x, z, _)| (x, z))
        .unwrap_or_else(|| panic!("a walkable tile beside {x},{z}"))
}

fn ticks(engine: &mut Engine, client: &mut HarnessClient, n: usize) {
    for _ in 0..n {
        engine.cycle();
        client.packets();
    }
}

/// Each spawn lies on its tile with its count, and a player beside it takes it.
fn take_each(engine: &mut Engine, spawns: &[(&str, u32, u16, u8, u16)]) {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    for &(name, count, x, level, z) in spawns {
        engine.harness_reset();
        let obj = engine.cache.objs.get_by_debugname(name).unwrap().id;
        let lying = engine
            .zones
            .zone(x, level, z)
            .and_then(|zone| {
                zone.visible_objs(0, engine.clock)
                    .find(|o| o.is_at(x, z) && o.id() == obj)
            })
            .map(|o| o.count());
        assert_eq!(
            lying,
            Some(count),
            "{name} x{count} lies at {x},{level},{z}"
        );
        let (bx, bz) = stand_for(x, level, z);
        let mut client = engine
            .harness_login_returning(&format!("spawn_{x}_{z}"))
            .expect("login");
        engine.cycle();
        engine.harness_telejump(client.pid, bx, level, bz);
        ticks(engine, &mut client, 3);
        client.op_obj(3, x, z, obj);
        ticks(engine, &mut client, 6);
        let held = engine
            .harness_player(client.pid)
            .unwrap()
            .invs
            .get(&inv)
            .unwrap()
            .total(obj);
        assert_eq!(held, count, "{name} taken from {x},{level},{z}");
        assert!(engine.script_errors.take().is_empty(), "{name} at {x},{z}");
    }
}

/// The map spawns (respawning objs) on all four levels of each map square.
fn count_each(engine: &mut Engine, squares: &[(u16, u16, usize)]) {
    engine.harness_reset();
    for &(mx, mz, want) in squares {
        let mut n = 0;
        for level in 0..4u8 {
            for zx in (0..64).step_by(8) {
                for zz in (0..64).step_by(8) {
                    if let Some(zone) = engine.zones.zone(mx * 64 + zx, level, mz * 64 + zz) {
                        n += zone
                            .visible_objs(0, engine.clock)
                            .filter(|o| o.lifetime() == EntityLifeTime::Respawn)
                            .count();
                    }
                }
            }
        }
        assert_eq!(n, want, "spawns in map square {mx}_{mz}");
    }
}

/// Whether a player can take a spawn on foot: it lies on open floor, or beside an open tile
/// with no wall between (a table or counter). The engine takes a ground item only from its own
/// tile or a tile straight beside it, never diagonally.
fn reachable(x: u16, level: u8, z: u16) -> bool {
    !rsmod::is_flagged(x, z, level, 0x100 | 0x200000)
        || [(1i16, 0i16, 0x80), (-1, 0, 0x8), (0, 1, 0x20), (0, -1, 0x2)]
            .into_iter()
            .any(|(dx, dz, wall)| {
                !rsmod::is_flagged(
                    x.wrapping_add_signed(dx),
                    z.wrapping_add_signed(dz),
                    level,
                    0x100 | 0x200000 | wall,
                )
            })
}

/// Every map spawn in these squares can be taken on foot, except the ones in `telegrab`, which
/// only Telegrab reaches (and which must stay that way, so the list stays true).
fn reach_each(engine: &mut Engine, squares: &[(u16, u16, usize)], telegrab: &[(u16, u8, u16)]) {
    engine.harness_reset();
    let mut out_of_reach = Vec::new();
    for &(mx, mz, _) in squares {
        for level in 0..4u8 {
            for zx in (0..64).step_by(8) {
                for zz in (0..64).step_by(8) {
                    let (bx, bz) = (mx * 64 + zx, mz * 64 + zz);
                    if let Some(zone) = engine.zones.zone(bx, level, bz) {
                        for o in zone
                            .visible_objs(0, engine.clock)
                            .filter(|o| o.lifetime() == EntityLifeTime::Respawn)
                        {
                            let x = bx + u16::from(o.local_x());
                            let z = bz + u16::from(o.local_z());
                            if !reachable(x, level, z) {
                                out_of_reach.push((x, level, z));
                            }
                        }
                    }
                }
            }
        }
    }
    out_of_reach.sort_unstable();
    let mut want = telegrab.to_vec();
    want.sort_unstable();
    assert_eq!(out_of_reach, want, "spawns no player can stand by");
}

/// One spawn per map square: (obj, count, x, level, z).
const FREMENNIK: [(&str, u32, u16, u8, u16); 7] = [
    ("bucket_milk", 1, 2685, 0, 3683),
    ("iron_pickaxe", 1, 2672, 0, 3728),
    ("doogleleaves", 1, 2734, 0, 3638),
    ("seaweed", 1, 2693, 0, 3727),
    ("chaosrune", 1, 2806, 0, 3770),
    ("bones", 1, 2776, 0, 3781),
    ("chaosrune", 1, 2761, 0, 3845),
];

/// Spawns per map square: (mx, mz, spawns).
const FREMENNIK_SQUARES: [(u16, u16, usize); 7] = [
    (41, 57, 3),
    (41, 58, 8),
    (42, 56, 13),
    (42, 58, 9),
    (43, 58, 1),
    (43, 59, 3),
    (43, 60, 3),
];

#[test]
fn fremennik_spawns_lie_where_2011_had_them() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| take_each(engine, &FREMENNIK));
}

#[test]
fn fremennik_squares_hold_2011s_spawns() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| count_each(engine, &FREMENNIK_SQUARES));
}

/// Spawns only Telegrab reaches: (x, level, z). The 2 nature runes and the sapphire on the islands
/// off Rellekka's beach: "They can only be obtained through the use of the Telegrab spell" (2011
/// wiki, Rellekka, rev 549802).
const FREMENNIK_TELEGRAB: [(u16, u8, u16); 3] = [(2671, 0, 3737), (2672, 0, 3738), (2679, 0, 3740)];

#[test]
fn fremennik_spawns_can_be_taken() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| reach_each(engine, &FREMENNIK_SQUARES, &FREMENNIK_TELEGRAB));
}

/// A taken spawn comes back after its obj's respawn time, which stays 289's: the sapphire on the
/// island off Rellekka's beach (1000 ticks) and Trollweiss Mountain's uncut sapphire (500). No
/// 2011 source gives either, so these are 289's values.
#[test]
fn fremennik_spawns_keep_289s_respawn_times() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        for (name, rate) in [("sapphire", 1000), ("uncut_sapphire", 500)] {
            let obj = engine.cache.objs.get_by_debugname(name).unwrap();
            assert_eq!(obj.respawnrate, rate, "{name}");
        }
    });
}
