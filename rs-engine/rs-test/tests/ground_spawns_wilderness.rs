//! The Wilderness's ground-item spawns at 2011 (rev 647).
//!
//! 647's `maps/o*.jm2` start from 289's spawns. Each is checked against the 2011 wiki (item and
//! place pages near May 2011) and cache 786's map, with Void-634's tiles where 2011 moved a
//! place; each file's header names its sources. The cases check one spawn per map square (it
//! lies on its tile, and a player beside it takes it) and how many spawns each square holds.
//! Other areas have their own `ground_spawns_<area>.rs`.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_entity::lifetime::EntityLifeTime;
use rs_test::runner;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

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
        let (bx, bz) = next_to(x, level, z);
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

/// One Wilderness spawn per map square: (obj, count, x, level, z). Among them the planks a free
/// player needs for Dragon Slayer: the Graveyard of Shadows' (2011 wiki, Graveyard of Shadows,
/// rev 535309: "5 plank ... respawns"), east of the Wilderness Volcano by 2011, and the ruins'.
const WILDERNESS: [(&str, u32, u16, u8, u16); 24] = [
    ("skull", 1, 2977, 0, 3529),
    ("woodplank", 1, 2952, 0, 3704),
    ("bones", 1, 2978, 0, 3763),
    ("cosmicrune", 3, 2947, 0, 3898),
    ("bones", 1, 2992, 0, 3920),
    ("chaosrune", 5, 3021, 0, 3640),
    ("tomato", 1, 3039, 0, 3706),
    ("iron_full_helm", 1, 3069, 0, 3831),
    ("gold_necklace", 1, 3065, 0, 3864),
    ("half_a_redberry_pie", 1, 3042, 0, 3952),
    ("coins", 4, 3097, 0, 3578),
    ("bronze_arrow", 2, 3098, 0, 3600),
    ("staff_of_earth", 1, 3100, 0, 3862),
    ("chaosrune", 1, 3139, 0, 3814),
    ("sapphire", 1, 3170, 0, 3885),
    ("bodyrune", 2, 3223, 0, 3583),
    ("bones", 1, 3232, 0, 3605),
    ("woodplank", 1, 3209, 0, 3681),
    ("tinderbox", 1, 3209, 0, 3737),
    ("iron_kiteshield", 1, 3247, 0, 3795),
    ("bones", 1, 3232, 0, 3948),
    ("woodplank", 1, 3275, 0, 3664),
    ("bloodrune", 1, 3297, 0, 3890),
    ("bronze_sq_shield", 1, 3294, 1, 3935),
];

/// Spawns per Wilderness map square: (mx, mz, spawns). The zeros are 289's squares that 2011
/// rebuilt: the Wilderness Volcano (48_57, 49_57, 49_58) and the Clan Wars cliffs (51_58,
/// 51_59).
const WILDERNESS_SQUARES: [(u16, u16, usize); 29] = [
    (46, 55, 2),
    (46, 57, 34),
    (46, 58, 2),
    (46, 60, 2),
    (46, 61, 5),
    (47, 56, 7),
    (47, 57, 2),
    (47, 59, 1),
    (47, 60, 1),
    (47, 61, 1),
    (48, 55, 6),
    (48, 56, 9),
    (48, 57, 0),
    (48, 60, 5),
    (49, 57, 0),
    (49, 58, 0),
    (49, 59, 8),
    (49, 60, 8),
    (50, 55, 4),
    (50, 56, 15),
    (50, 57, 13),
    (50, 58, 20),
    (50, 59, 9),
    (50, 61, 6),
    (51, 57, 16),
    (51, 58, 0),
    (51, 59, 0),
    (51, 60, 11),
    (51, 61, 7),
];

#[test]
fn wilderness_spawns_lie_where_2011_had_them() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| take_each(engine, &WILDERNESS));
}

#[test]
fn wilderness_squares_hold_2011s_spawns() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| count_each(engine, &WILDERNESS_SQUARES));
}

/// A taken spawn comes back after its obj's respawn time, which stays 289's: the Wilderness
/// sapphire's 1000 ticks (289's cut_gems.obj); no 2011 source gives another.
#[test]
fn the_wilderness_sapphire_keeps_289s_respawn_time() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        assert_eq!(
            engine
                .cache
                .objs
                .get_by_debugname("sapphire")
                .unwrap()
                .respawnrate,
            1000
        );
    });
}
