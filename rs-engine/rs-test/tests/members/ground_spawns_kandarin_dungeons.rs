//! Kandarin's dungeons and Tirannwn: ground-item spawns at 2011 (rev 647), members: the
//! Underground Pass, Brimstail's cave, the Skavid caves and the ogre enclave, the Yanille Agility
//! dungeon, the caves under Ardougne, the Temple of Ikov's dungeon, and Tirannwn (Isafdar and Lord
//! Iorwerth's camp).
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

/// One spawn per map square: (obj, count, x, level, z). Among them the boots of lightness (2011
/// wiki, Boots of lightness, rev 522940: "can be obtained and worn by anyone ... even without
/// starting the quest"), a Skavid cave's nightshade, and the lockpick on Void-634's tile (cache
/// 786 puts a loc on 289's).
const KANDARIN_DUNGEONS: [(&str, u32, u16, u8, u16); 14] = [
    ("pot_empty", 1, 2199, 0, 3257),
    ("white_berries", 1, 2262, 0, 3168),
    ("bucket_empty", 1, 2309, 0, 9801),
    ("rope", 1, 2403, 0, 9660),
    ("premade_choc_saturday", 1, 2387, 0, 9810),
    ("woodplank", 1, 2435, 0, 9726),
    ("nightshade", 1, 2528, 0, 9415),
    ("bones", 1, 2613, 0, 9441),
    ("knife", 1, 2567, 0, 9526),
    ("lockpick", 1, 2615, 0, 9569),
    ("knife", 1, 2564, 0, 9669),
    ("bones", 1, 2580, 0, 9732),
    ("ikov_bootsoflightness", 1, 2654, 0, 9767),
    ("digsitearrow", 1, 2643, 0, 9853),
];

/// Spawns per map square: (mx, mz, spawns). The zeros are 289's squares left out: 37_147 (no
/// map square at 647), 34_49 (Regicide's barrels), 37_151 and 38_150 (Underground Pass items),
/// 40_150 (Clock Tower's cogs and rat poison), 41_154 (Temple of Ikov's staff and key) and
/// 42_153 (cache 786 blocks every tile). 40_150's one spawn is Monk's Friend's childs_blanket
/// (#151: 289's spawn, on cache 786's table, 2011-04-30 wiki).
const KANDARIN_DUNGEONS_SQUARES: [(u16, u16, usize); 21] = [
    (34, 49, 0),
    (34, 50, 1),
    (35, 49, 1),
    (36, 153, 1),
    (37, 147, 0),
    (37, 150, 1),
    (37, 151, 0),
    (37, 153, 1),
    (38, 150, 0),
    (38, 151, 1),
    (39, 147, 18),
    (40, 147, 14),
    (40, 148, 2),
    (40, 149, 1),
    (40, 150, 1),
    (40, 151, 1),
    (40, 152, 9),
    (41, 152, 2),
    (41, 153, 8),
    (41, 154, 0),
    (42, 153, 0),
];

#[test]
fn kandarin_dungeons_spawns_lie_where_2011_had_them() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| take_each(engine, &KANDARIN_DUNGEONS));
}

#[test]
fn kandarin_dungeons_squares_hold_2011s_spawns() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| count_each(engine, &KANDARIN_DUNGEONS_SQUARES));
}

/// Spawns only Telegrab reaches: (x, level, z). None here: every spawn can be taken on foot.
const KANDARIN_DUNGEONS_TELEGRAB: [(u16, u8, u16); 0] = [];

#[test]
fn kandarin_dungeons_spawns_can_be_taken() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        reach_each(
            engine,
            &KANDARIN_DUNGEONS_SQUARES,
            &KANDARIN_DUNGEONS_TELEGRAB,
        )
    });
}
