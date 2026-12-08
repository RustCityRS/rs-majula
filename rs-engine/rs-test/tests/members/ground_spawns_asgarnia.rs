//! Asgarnia's, Crandor's and free Karamja's ground-item spawns at 2011 (rev 647): Port Sarim,
//! Rimmington, the Crafting Guild, the Monastery, the Dwarven Mine, the Asgarnian Ice Dungeon,
//! Crandor and Musa Point.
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

/// One spawn per map square: (obj, count, x, level, z). Among them a plank on Crandor's beach
/// (Dragon Slayer), Nurmof's pie dish in the Dwarven Mine (The Knight's Sword) and Wydin's white
/// apron (Pirate's Treasure).
const ASGARNIA: [(&str, u32, u16, u8, u16); 13] = [
    ("bones", 1, 2829, 0, 9564),
    ("coins", 1, 2856, 0, 9645),
    ("woodplank", 1, 2847, 0, 3238),
    ("rope", 1, 2904, 0, 3152),
    ("snape_grass", 1, 2906, 0, 3297),
    ("coins", 1, 2987, 0, 9583),
    ("piedish", 1, 2993, 0, 9847),
    ("logs", 1, 2955, 0, 3202),
    ("bucket_empty", 1, 2958, 0, 3510),
    ("white_apron", 1, 3010, 0, 3208),
    ("egg", 1, 3016, 0, 3295),
    ("bronze_pickaxe", 1, 3009, 0, 3342),
    ("monkrobetop", 1, 3059, 1, 3487),
];

/// Spawns per map square: (mx, mz, spawns). 45_54 keeps main's three Witch's House spawns
/// beside the wine of zamorak.
const ASGARNIA_SQUARES: [(u16, u16, usize); 14] = [
    (44, 149, 8),
    (44, 150, 5),
    (44, 50, 5),
    (45, 49, 5),
    (45, 51, 13),
    (45, 54, 4),
    (46, 149, 3),
    (46, 153, 4),
    (46, 50, 5),
    (46, 54, 1),
    (47, 50, 3),
    (47, 51, 4),
    (47, 52, 1),
    (47, 54, 2),
];

#[test]
fn asgarnia_spawns_lie_where_2011_had_them() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| take_each(engine, &ASGARNIA));
}

#[test]
fn asgarnia_squares_hold_2011s_spawns() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| count_each(engine, &ASGARNIA_SQUARES));
}

/// The Chaos Temple's wine of zamorak lies by its table again, so 647's theft script
/// (general/scripts/misc/wine_of_zamorak.rs2, which waits for a spawn at 0_45_54_50_59) runs
/// when a player tries to take it: "STOP STEALING MY WINE! GAH!" (2011 wiki, Wine of zamorak,
/// rev 561588), and with the monks there the wine stays on the table, as that script has it.
#[test]
fn the_chaos_temple_wine_can_be_stolen_again() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        engine.harness_reset();
        let wine = engine
            .cache
            .objs
            .get_by_debugname("wine_of_zamorak")
            .unwrap()
            .id;
        let (x, z) = (2930, 3515);
        let (bx, bz) = stand_for(x, 0, z);
        let mut client = engine.harness_login_returning("wine_thief").expect("login");
        engine.cycle();
        engine.harness_telejump(client.pid, bx, 0, bz);
        ticks(engine, &mut client, 3);
        client.op_obj(3, x, z, wine);
        let mut said = Vec::new();
        for _ in 0..6 {
            engine.cycle();
            said.extend(HarnessClient::game_messages(&client.packets()));
        }
        assert!(
            said.iter().any(|(_, m)| m == "STOP STEALING MY WINE! GAH!"),
            "{said:?}"
        );
        assert!(engine.script_errors.take().is_empty());
    });
}

/// A taken spawn comes back after its obj's respawn time, which stays 289's: the Crafting
/// Guild's amulet, ring, holy symbol and necklace moulds (200 ticks) and the Witch's House diary (30)
/// and door key (95); no 2011 source gives others.
#[test]
fn asgarnia_spawns_keep_289s_respawn_times() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        for (name, rate) in [
            ("amulet_mould", 200),
            ("ring_mould", 200),
            ("holy_symbol_mould", 200),
            ("necklace_mould", 200),
            ("witches_diary", 30),
            ("witches_doorkey", 95),
        ] {
            let obj = engine.cache.objs.get_by_debugname(name).unwrap();
            assert_eq!(obj.respawnrate, rate, "{name}");
        }
    });
}
