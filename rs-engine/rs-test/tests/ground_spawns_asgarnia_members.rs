//! Members ground-item spawns at 2011 (rev 647) in Asgarnia and the members dungeons: Entrana,
//! Catherby, Taverley, Death Plateau, Taverley Dungeon, the dwarves' tunnel under White Wolf
//! Mountain, the Deep Wilderness Dungeon, the Edgeville Dungeon and the Lumbridge Swamp Caves.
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

/// Each spawn lies on its tile with its count, for spawns only Telegrab reaches (so a player
/// cannot take them on foot in the test).
fn lie_each(engine: &mut Engine, spawns: &[(&str, u32, u16, u8, u16)]) {
    engine.harness_reset();
    for &(name, count, x, level, z) in spawns {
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
    }
}

/// One spawn per map square: (obj, count, x, level, z). Among them Entrana's plank, which 289
/// did not have (2011 wiki, Plank, rev 547433: "On Entrana west of the Law altar (2)"), and
/// a blue dragon scale in Taverley Dungeon.
const ASGARNIA_MEMBERS: [(&str, u32, u16, u8, u16); 14] = [
    ("seaweed", 1, 2804, 0, 3380),
    ("woodplank", 1, 2846, 0, 3384),
    ("bucket_water", 1, 2823, 0, 3449),
    ("bucket_empty", 1, 2858, 0, 3586),
    ("bones", 1, 2829, 0, 9764),
    ("dwarven_stout", 1, 2861, 0, 9878),
    ("swamp_toad", 1, 2903, 0, 3400),
    ("blue_dragon_scale", 1, 2902, 0, 9806),
    ("bones", 1, 2966, 0, 9772),
    ("bones", 1, 3002, 0, 10343),
    ("1dose1attack", 1, 3026, 0, 10325),
    ("bones", 1, 3103, 0, 9953),
    ("steel_arrowheads", 1, 3125, 0, 9997),
    ("chocolate_bar", 1, 3152, 0, 9560),
];

/// Spawns per map square: (mx, mz, spawns). The zero is 289's egg in the Lumbridge Swamp Caves
/// (50_149): cache 786's rebuilt caves put rock on its tile, and Void-634 has no egg there.
const ASGARNIA_MEMBERS_SQUARES: [(u16, u16, usize); 15] = [
    (43, 52, 12),
    (44, 52, 9),
    (44, 53, 6),
    (44, 56, 1),
    (44, 152, 5),
    (44, 154, 3),
    (45, 53, 6),
    (45, 153, 33),
    (46, 152, 2),
    (46, 161, 3),
    (47, 161, 2),
    (48, 155, 13),
    (48, 156, 1),
    (49, 149, 1),
    (50, 149, 0),
];

#[test]
fn asgarnia_members_spawns_lie_where_2011_had_them() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| take_each(engine, &ASGARNIA_MEMBERS));
}

#[test]
fn asgarnia_members_squares_hold_2011s_spawns() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| count_each(engine, &ASGARNIA_MEMBERS_SQUARES));
}

/// Spawns only Telegrab reaches: (x, level, z). Entrana's 2 seaweed in the water (2011 wiki,
/// Entrana, rev 531052: "The Telegrab spell is needed to reach 2 of them"), and Caleb's jug in
/// Catherby, which has no open side at 289 as at 647 (289's spawn, kept as 289 had it).
const ASGARNIA_MEMBERS_TELEGRAB: [(u16, u8, u16); 3] =
    [(2803, 0, 3382), (2804, 0, 3385), (2820, 0, 3449)];

#[test]
fn asgarnia_members_spawns_can_be_taken() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        reach_each(
            engine,
            &ASGARNIA_MEMBERS_SQUARES,
            &ASGARNIA_MEMBERS_TELEGRAB,
        )
    });
}

/// Caleb's jug in Catherby is a jug of water, as the 2011 wiki names it ("pie dish, burnt fish,
/// jug of water, knife and bucket of water spawns in his house", Catherby, rev 524761,
/// 2011-05-14); 289 has an empty jug there. Only Telegrab reaches it, so the case checks it lies.
const CATHERBY_JUG: [(&str, u32, u16, u8, u16); 1] = [("jug_water", 1, 2820, 0, 3449)];

#[test]
fn catherby_jug_is_a_jug_of_water() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| lie_each(engine, &CATHERBY_JUG));
}
