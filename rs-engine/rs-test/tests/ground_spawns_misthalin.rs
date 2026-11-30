//! Misthalin's ground-item spawns at 2011 (rev 647): Lumbridge, Draynor, Varrock, Edgeville,
//! Barbarian Village, Al Kharid and the dungeons under them.
//!
//! 647's `maps/o*.jm2` start from 289's spawns. Each is checked against the 2011 wiki (item and
//! place pages near May 2011) and cache 786's map, with Void-634 as a hint; each file's header
//! names its sources. The cases check one spawn per map square (it lies on its tile, and a
//! player beside it takes it) and how many spawns each square holds. Other areas have their own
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

fn next_to(x: u16, level: u8, z: u16) -> (u16, u16) {
    [(1i16, 0i16), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
        .find(|&(x, z)| !rsmod::is_flagged(x, z, level, 0x100 | 0x200000))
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

/// One Misthalin spawn per map square: (obj, count, x, level, z). Among them the Varrock Palace
/// kitchen's pie dish, which The Knight's Sword needs (2011 wiki, Pie dish, rev 547154).
const MISTHALIN: [(&str, u32, u16, u8, u16); 21] = [
    ("logs", 1, 3105, 0, 3159),
    ("cheese", 1, 3084, 0, 3261),
    ("logs", 1, 3089, 0, 3265),
    ("pot_empty", 1, 3074, 0, 3431),
    ("leather_gloves", 1, 3097, 0, 3486),
    ("bones", 1, 3101, 0, 9825),
    ("coins", 4, 3088, 0, 9898),
    ("pot_empty", 1, 3148, 0, 3211),
    ("chocolate_bar", 1, 3143, 0, 3452),
    ("bodyrune", 2, 3194, 0, 3495),
    ("coins", 26, 3188, 0, 9819),
    ("bones", 1, 3138, 0, 9880),
    ("leather_gloves", 1, 3242, 1, 3385),
    ("piedish", 1, 3222, 0, 3494),
    ("grapes", 1, 3237, 0, 9761),
    ("mindrune", 1, 3224, 0, 9910),
    ("leather_boots", 1, 3302, 0, 3190),
    ("waterrune", 4, 3298, 0, 3316),
    ("jug_empty", 1, 3272, 0, 3409),
    ("thread", 1, 3286, 0, 3491),
    ("coins", 1, 3274, 0, 9870),
];

/// Spawns per Misthalin map square: (mx, mz, spawns). 49_50 keeps main's air rune beside 289's
/// pot. The zeros are 289's squares left out: 51_52's berries (2011 picks them from bushes)
/// and 48_149's Restless Ghost skull (2011's quest takes it from rocks).
const MISTHALIN_SQUARES: [(u16, u16, usize); 23] = [
    (48, 49, 5),
    (48, 50, 2),
    (48, 51, 2),
    (48, 53, 7),
    (48, 54, 2),
    (48, 149, 0),
    (48, 153, 4),
    (48, 154, 16),
    (49, 50, 2),
    (49, 53, 15),
    (49, 54, 2),
    (49, 153, 12),
    (49, 154, 12),
    (50, 52, 5),
    (50, 54, 6),
    (50, 152, 1),
    (50, 154, 2),
    (51, 49, 6),
    (51, 51, 2),
    (51, 52, 0),
    (51, 53, 2),
    (51, 54, 10),
    (51, 154, 1),
];

#[test]
fn misthalin_spawns_lie_where_2011_had_them() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| take_each(engine, &MISTHALIN));
}

#[test]
fn misthalin_squares_hold_2011s_spawns() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| count_each(engine, &MISTHALIN_SQUARES));
}

/// A taken spawn comes back after its obj's respawn time, which stays 289's: the Varrock Sewers'
/// iron hatchet and the Edgeville Dungeon's ruby ring, 500 ticks each (289's axes.obj, rings.obj);
/// no 2011 source gives another.
#[test]
fn misthalin_spawns_keep_289s_respawn_times() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        for name in ["iron_axe", "ruby_ring"] {
            let obj = engine.cache.objs.get_by_debugname(name).unwrap();
            assert_eq!(obj.respawnrate, 500, "{name}");
        }
    });
}
