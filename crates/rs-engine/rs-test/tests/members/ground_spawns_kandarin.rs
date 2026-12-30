//! Kandarin's ground-item spawns at 2011 (rev 647), members: Ardougne, Yanille, the Feldip Hills
//! and Gu'Tanoth, the Tree Gnome Stronghold, the Fishing and Ranging Guilds, Seers' Village,
//! Camelot, the Barbarian Outpost and Arandar.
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
        engine.tick();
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
        engine.tick();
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

/// One spawn per map square: (obj, count, x, level, z). Among them the Observatory's super
/// antipoison (2011 wiki, Super antipoison, rev 556275), which replaces 289's plain one, and items
/// on Void-634's tiles where cache 786 rebuilt the place: the Fishing Guild's lobster pot, West
/// Ardougne's knife and East Ardougne's iron mace.
const KANDARIN: [(&str, u32, u16, u8, u16); 30] = [
    ("red_spiders_eggs", 1, 2336, 0, 3316),
    ("swamp_toad", 1, 2382, 0, 3411),
    ("swamp_toad", 1, 2407, 0, 3516),
    ("1dose2antipoison", 1, 2467, 0, 3176),
    ("bones", 1, 2455, 0, 3234),
    ("cocktail_glass_empty", 1, 2483, 1, 3482),
    ("deathrune", 1, 2500, 0, 2967),
    ("bones", 1, 2512, 0, 3021),
    ("jangerberries", 1, 2510, 0, 3090),
    ("iron_med_helm", 1, 2540, 0, 3249),
    ("knife", 1, 2542, 0, 3286),
    ("woodplank", 1, 2552, 0, 3574),
    ("tomato", 1, 2581, 0, 2965),
    ("rope", 1, 2571, 0, 3026),
    ("jug_water", 1, 2568, 0, 3102),
    ("lit_candle", 1, 2598, 0, 3211),
    ("lobster_pot", 1, 2605, 0, 3401),
    ("equa_leaves", 1, 2639, 0, 2952),
    ("iron_mace", 1, 2676, 0, 3302),
    ("bowl_empty", 1, 2667, 0, 3387),
    ("longbow", 1, 2678, 0, 3427),
    ("dwellberries", 1, 2633, 0, 3496),
    ("papyrus", 1, 2724, 0, 3367),
    ("knife", 1, 2700, 0, 3407),
    ("knife", 1, 2704, 0, 3475),
    ("rope", 1, 2785, 0, 3279),
    // Sea Slug's, on the Fishing Platform (rs-majula-spec 647/quests/sea_slug.toml; 289's tiles).
    ("broken_glass", 1, 2765, 0, 3278),
    ("broken_glass", 1, 2765, 0, 3289),
    ("damp_sticks", 1, 2784, 0, 3289),
    ("firerune", 2, 2768, 1, 3500),
];

/// Spawns per map square: (mx, mz, spawns). The zero is a 289 square left out: Castle Wars
/// (37_48: its tools are the minigame's, which 647's Castle Wars does not hand out yet). The
/// Sinclair Mansion (42_55) holds Murder Mystery's two spawns, 289's tiles (no 2011 tile source).
const KANDARIN_SQUARES: [(u16, u16, usize); 29] = [
    (36, 51, 3),
    (37, 48, 0),
    (37, 53, 7),
    (37, 54, 28),
    (38, 49, 6),
    (38, 50, 11),
    (38, 54, 2),
    (39, 46, 10),
    (39, 47, 13),
    (39, 48, 15),
    (39, 50, 1),
    (39, 51, 2),
    (39, 55, 4),
    (40, 46, 9),
    (40, 47, 7),
    (40, 48, 3),
    (40, 50, 3),
    (40, 53, 3),
    (41, 46, 3),
    (41, 51, 3),
    (41, 52, 2),
    (41, 53, 20),
    (41, 54, 5),
    (42, 52, 1),
    (42, 53, 1),
    (42, 54, 1),
    (42, 55, 2),
    (43, 51, 6),
    (43, 54, 1),
];

#[test]
fn kandarin_spawns_lie_where_2011_had_them() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| take_each(engine, &KANDARIN));
}

#[test]
fn kandarin_squares_hold_2011s_spawns() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| count_each(engine, &KANDARIN_SQUARES));
}

/// Spawns only Telegrab reaches: (x, level, z). The swamp toad at 2388,3410 stands in the swamp
/// with no open side, in 289 as in cache 786; it is 289's spawn, kept as 289 had it.
const KANDARIN_TELEGRAB: [(u16, u8, u16); 1] = [(2388, 0, 3410)];

#[test]
fn kandarin_spawns_can_be_taken() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| reach_each(engine, &KANDARIN_SQUARES, &KANDARIN_TELEGRAB));
}
