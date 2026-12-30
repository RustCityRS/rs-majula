//! Icthlarin's Little Helper at 2011 (rev 647): the pyramid pieces, and the quest from first talk to reward.
//!
//! Sources: 647 map l51_143 (ics_ladder at 13,20, op "Climb-up") and the 2016 Wayback copy of
//! the wiki transcript. The exit tile is this port's (listed in the PR).

#![cfg(all(since_647, before_742))]

use rs_util::Pid;
use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::types::NpcStat;
use rs_test::names::{BACKPACK, com};
use rs_test::talk::{converse, talk_to};
use rs_engine::counters::{self, COUNTERS};
use rs_pack::cache::VarValue;
use rs_pack::cache::varp::VarPlayerScope;
use rs_test::life;
use rs_test::runner;
use rs_ver::TypeId;

/// Ladder at square 51_143, tile 13 20.
const LADDER: (u16, u16) = (3277, 9172);
/// Town side of the pyramid door, 51_43 tile 30 25.
const EXIT: (u16, u16) = (3294, 2777);

#[test]
fn ladder_leaves_the_burial_chamber() {
    runner::on_loaded_engine(|engine| {
        engine.harness_reset();
        let mut client = engine.harness_login_returning("ics_ladder").expect("login");
        engine.tick();
        engine.harness_telejump(client.pid, LADDER.0, 0, LADDER.1 + 1);
        for _ in 0..2 {
            engine.tick();
        }
        client.packets();
        let l = engine
            .cache
            .locs
            .get_by_debugname("ics_ladder")
            .expect("no loc ics_ladder")
            .id;
        let errors_before = counters::get(&COUNTERS.script_errors);
        client.op_loc(1, LADDER.0, LADDER.1, l);
        for _ in 0..16 {
            engine.tick();
        }
        assert_eq!(counters::get(&COUNTERS.script_errors), errors_before);
        let c = engine.harness_player(client.pid).expect("player gone").pathing.coord;
        assert_eq!((c.x(), c.z()), EXIT);
    });
}

/// Pit in the burial chamber, west side (square 51_143, tile 27 42).
const PIT: (u16, u16) = (3291, 9194);
/// Component 147:5, the first tile of the puzzle.
const TILE1: i32 = (147 << 16) | 5;
const ALL_TILES: i32 = 0x1FF_FFFF;

fn main_var(engine: &rs_engine::Engine, pid: Pid) -> i32 {
    let id = engine.cache.varps.get_by_debugname("main_ics_var").expect("varp").id;
    engine.harness_player(pid).unwrap().vars.get(id.g2()).as_int()
}

fn set_main_var(engine: &mut rs_engine::Engine, pid: Pid, value: i32) {
    let id = engine.cache.varps.get_by_debugname("main_ics_var").expect("varp").id;
    engine
        .harness_player_mut(pid)
        .unwrap()
        .vars
        .set(id.g2(), VarValue::Int(value));
}

/// The pit at stage 5 starts flashback 2 (stage 27).
#[test]
fn pit_jump_at_stage_five_starts_flashback_two() {
    runner::on_loaded_engine(|engine| {
        engine.harness_reset();
        let mut client = engine.harness_login_returning("ics_pit").expect("login");
        engine.tick();
        set_main_var(engine, client.pid, 5);
        engine.tick();
        engine.harness_telejump(client.pid, PIT.0 - 1, 0, PIT.1);
        for _ in 0..2 {
            engine.tick();
        }
        client.packets();
        let l = engine.cache.locs.get_by_debugname("ics_little_pit_to").unwrap().id;
        let errors_before = counters::get(&COUNTERS.script_errors);
        client.op_loc(2, PIT.0, PIT.1, l);
        for _ in 0..16 {
            engine.tick();
        }
        assert_eq!(counters::get(&COUNTERS.script_errors), errors_before);
        assert_eq!(main_var(engine, client.pid) & 31, 27);
    });
}

/// Under 20 run energy the jump fails: 50 life points, and the player has not crossed.
#[test]
fn a_tired_player_falls_into_the_pit() {
    runner::on_loaded_engine(|engine| {
        engine.harness_reset();
        let mut client = engine.harness_login_returning("ics_fall").expect("login");
        engine.tick();
        set_main_var(engine, client.pid, 5);
        engine.tick();
        engine.harness_telejump(client.pid, PIT.0, 0, PIT.1 - 1);
        ticks(engine, 2);
        engine.harness_player_mut(client.pid).unwrap().runenergy = 1000;
        let before = life::get(engine, client.pid);
        client.packets();
        let l = loc(engine, "ics_little_pit_to");
        let errors_before = counters::get(&COUNTERS.script_errors);
        client.op_loc(2, PIT.0, PIT.1, l);
        ticks(engine, 6);
        assert_eq!(counters::get(&COUNTERS.script_errors), errors_before);
        assert_eq!(before - life::get(engine, client.pid), 50);
        assert!(here(engine, &client).1 < PIT.1, "crossed the pit");
        assert_eq!(stage(engine, &client), 5);
    });
}

/// Turning the first tile turns it and its neighbours (bits 6, 7, 11, 12 of main_ics_var).
#[test]
fn tile_button_turns_the_neighbours() {
    runner::on_loaded_engine(|engine| {
        engine.harness_reset();
        let mut client = engine.harness_login_returning("ics_tile").expect("login");
        engine.tick();
        set_main_var(engine, client.pid, 2);
        engine.tick();
        engine.harness_open_main(client.pid, 147);
        engine.tick();
        client.packets();
        let before = main_var(engine, client.pid);
        let errors_before = counters::get(&COUNTERS.script_errors);
        client.if_button(1, TILE1, u16::MAX, TypeId::NULL);
        for _ in 0..4 {
            engine.tick();
        }
        assert_eq!(counters::get(&COUNTERS.script_errors), errors_before);
        let mask = (1 << 6) | (1 << 7) | (1 << 11) | (1 << 12);
        assert_eq!(main_var(engine, client.pid) ^ before, mask);
    });
}

/// With one press left to solve, the last tile ends flashback 1 (stage 3).
#[test]
fn solving_the_puzzle_ends_flashback_one() {
    runner::on_loaded_engine(|engine| {
        engine.harness_reset();
        let mut client = engine.harness_login_returning("ics_solve").expect("login");
        engine.tick();
        let mask = (1 << 6) | (1 << 7) | (1 << 11) | (1 << 12);
        set_main_var(engine, client.pid, 2 | ((ALL_TILES << 6) ^ mask));
        engine.tick();
        engine.harness_open_main(client.pid, 147);
        engine.tick();
        client.packets();
        let errors_before = counters::get(&COUNTERS.script_errors);
        client.if_button(1, TILE1, u16::MAX, TypeId::NULL);
        for _ in 0..8 {
            engine.tick();
        }
        assert_eq!(counters::get(&COUNTERS.script_errors), errors_before);
        assert_eq!(main_var(engine, client.pid) & 31, 3);
    });
}

fn ticks(engine: &mut Engine, n: usize) {
    for _ in 0..n {
        engine.tick();
    }
}

fn obj(engine: &Engine, name: &str) -> TypeId {
    *engine.cache.objs.debugnames.get(name).unwrap_or_else(|| panic!("no obj {name}"))
}

fn loc(engine: &Engine, name: &str) -> TypeId {
    *engine.cache.locs.debugnames.get(name).unwrap_or_else(|| panic!("no loc {name}"))
}

fn slot_of(engine: &Engine, pid: Pid, name: &str) -> Option<u16> {
    let o = obj(engine, name);
    let inv = *engine.cache.invs.debugnames.get("inv").expect("inv");
    let inv = engine.harness_player(pid).expect("player gone").invs.get(&inv)?;
    (0..28).find(|&s| inv.get(s).is_some_and(|i| i.obj == o))
}

/// Fill the backpack from the first slot; a player who has held nothing has no backpack yet.
fn give(engine: &mut Engine, pid: Pid, items: &[(&str, u32)]) {
    let inv = *engine.cache.invs.debugnames.get("inv").expect("inv");
    for (slot, (name, count)) in items.iter().enumerate() {
        let o = obj(engine, name);
        engine
            .harness_player_mut(pid)
            .expect("player gone")
            .invs
            .entry(inv)
            .or_insert_with(|| rs_inv::Inventory::new(28))
            .set(slot as u16, o, *count);
    }
}

/// Pot, jar and guardian by ics_little_jar_multi (ics_little_multi bits 0-2), with the pot's tile z.
const JARS: [(&str, &str, &str, u16); 4] = [
    ("ics_little_pot_liver_multi", "ics_little_canopic_jar_liver", "ics_little_het", 42),
    ("ics_little_pot_lungs_multi", "ics_little_canopic_jar_lungs", "ics_little_apmeken", 43),
    ("ics_little_pot_stomach_multi", "ics_little_canopic_jar_stomach", "ics_little_scabaras", 44),
    ("ics_little_pot_intestines_multi", "ics_little_canopic_jar_intestines", "ics_little_crondis", 41),
];

fn multi_var(engine: &Engine, name: &str) -> u16 {
    engine.cache.varps.get_by_debugname(name).unwrap_or_else(|| panic!("no varp {name}")).id.g2()
}

fn jar(engine: &Engine, pid: Pid) -> usize {
    let id = multi_var(engine, "ics_little_multi");
    (engine.harness_player(pid).expect("player gone").vars.get(id).as_int() & 7) as usize
}

/// Progress, the jar and the cat talk all have to outlast a logout.
#[test]
fn quest_varps_are_saved() {
    runner::on_loaded_engine(|engine| {
        for name in ["main_ics_var", "ics_little_multi", "ics_little_multi_extra"] {
            let varp = engine.cache.varps.get_by_debugname(name).expect("varp");
            assert!(varp.scope == VarPlayerScope::Perm, "{name} is not saved");
        }
    });
}

/// Each jar has its own guardian, and only your own jar can be taken.
#[test]
fn every_jar_wakes_its_own_guardian() {
    runner::on_loaded_engine(|engine| {
        for (n, (pot, jar_obj, guardian, z)) in JARS.iter().enumerate() {
            engine.harness_reset();
            let mut client = engine.harness_login_returning(&format!("ics_jar{n}")).expect("login");
            engine.tick();
            set_main_var(engine, client.pid, 27);
            let id = multi_var(engine, "ics_little_multi");
            engine.harness_player_mut(client.pid).unwrap().vars.set(id, VarValue::Int(n as i32));
            let p = engine.harness_player_mut(client.pid).unwrap();
            for s in 0..7 {
                p.stats.levels[s] = 99;
                p.stats.base_levels[s] = 99;
            }
            ticks(engine, 1);
            let (x, z) = at(51, 143, 22, *z);
            engine.harness_telejump(client.pid, x - 1, 0, z);
            ticks(engine, 3);
            client.packets();
            let errors_before = counters::get(&COUNTERS.script_errors);
            let other = JARS[(n + 1) % 4];
            click_loc(engine, &mut client, 1, at(51, 143, 22, other.3), other.0);
            assert!(!spawned(engine, other.2), "{} woke for another's jar", other.2);
            click_loc(engine, &mut client, 1, (x, z), pot);
            kill(engine, &mut client, guardian, 6);
            assert_eq!(stage(engine, &client), 6, "{guardian}");
            assert!(slot_of(engine, client.pid, jar_obj).is_some(), "no {jar_obj}");
            assert_eq!(counters::get(&COUNTERS.script_errors), errors_before);
        }
    });
}

fn spawned(engine: &Engine, name: &str) -> bool {
    let id = *engine.cache.npcs.debugnames.get(name).unwrap_or_else(|| panic!("no npc {name}"));
    engine.npc_list.npcs.iter().flatten().any(|n| n.npc.uid.id() == id)
}

fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    main_var(engine, client.pid) & 31
}

/// Where the walk is, so a failure names its step.
fn note(engine: &Engine, client: &HarnessClient, step: &str) {
    let at = here(engine, client);
    let stage = stage(engine, client);
    eprintln!("ics step: {step} at {at:?} stage {stage}");
}

/// Square-local tile as a world tile.
fn at(sx: u16, sz: u16, x: u16, z: u16) -> (u16, u16) {
    (sx * 64 + x, sz * 64 + z)
}

fn here(engine: &Engine, client: &HarnessClient) -> (u16, u16) {
    let c = engine.harness_player(client.pid).expect("player gone").pathing.coord;
    (c.x(), c.z())
}

/// A long journey the test may skip: land beside `(x, z)`.
fn travel(engine: &mut Engine, client: &mut HarnessClient, (x, z): (u16, u16)) {
    note(engine, client, &format!("travel {x} {z}"));
    let (bx, bz) = rs_test::world::beside(0, x, z).unwrap_or((x, z));
    engine.harness_telejump(client.pid, bx, 0, bz);
    ticks(engine, 3);
    client.packets();
}

fn click_loc(engine: &mut Engine, client: &mut HarnessClient, op: u8, (x, z): (u16, u16), name: &str) {
    note(engine, client, &format!("loc {name} op {op}"));
    let l = loc(engine, name);
    client.op_loc(op, x, z, l);
    ticks(engine, 16);
}

fn use_on_loc(engine: &mut Engine, client: &mut HarnessClient, (x, z): (u16, u16), name: &str, item: &str) {
    note(engine, client, &format!("use {item} on {name}"));
    let l = loc(engine, name);
    let slot = slot_of(engine, client.pid, item).unwrap_or_else(|| panic!("not carrying {item}"));
    let o = obj(engine, item);
    client.op_loc_t(x, z, l, BACKPACK, slot, o);
    ticks(engine, 16);
}

fn find_npc(engine: &Engine, name: &str, near: (u16, u16)) -> rs_util::Nid {
    let id = *engine.cache.npcs.debugnames.get(name).unwrap_or_else(|| panic!("no npc {name}"));
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .filter(|n| n.npc.uid.id() == id)
        .min_by_key(|n| {
            let c = n.npc.pathing.coord;
            c.x().abs_diff(near.0) as u32 + c.z().abs_diff(near.1) as u32
        })
        .map(|n| n.npc.uid.nid())
        .unwrap_or_else(|| panic!("no spawned npc {name}"))
}

fn chat(engine: &mut Engine, client: &mut HarnessClient, npc: &str, choices: &[&str]) {
    note(engine, client, &format!("talk {npc}"));
    let nid = find_npc(engine, npc, here(engine, client));
    talk_to(client, nid);
    converse(engine, client, choices, 600);
    ticks(engine, 4);
}

/// Attack a guardian down to its last hitpoint until the stage moves on.
fn kill(engine: &mut Engine, client: &mut HarnessClient, npc: &str, next: i32) {
    note(engine, client, &format!("kill {npc}"));
    // A strong player's auto-retaliate may have finished it during the ticks that woke it.
    let near = here(engine, client);
    for _ in 0..20 {
        if stage(engine, client) == next {
            break;
        }
        let nid = find_npc(engine, npc, near);
        if let Some(n) = engine.get_npc_mut(nid) {
            n.npc.stats.levels[NpcStat::Hitpoints as usize] = 1;
            client.op_npc(2, nid);
        }
        ticks(engine, 8);
    }
    converse(engine, client, &[], 100);
    ticks(engine, 4);
}

/// Solve interface 147 from the tiles as they lie: press the set of tiles that turns every clear one.
fn solve_tiles(engine: &mut Engine, client: &mut HarnessClient) {
    note(engine, client, "tiles");
    let tiles = (main_var(engine, client.pid) >> 6) & ALL_TILES;
    let turns = |i: i32| {
        let mut m = 0;
        for r in i / 5 - 1..=i / 5 + 1 {
            for c in i % 5 - 1..=i % 5 + 1 {
                if (0..5).contains(&r) && (0..5).contains(&c) {
                    m |= 1 << (r * 5 + c);
                }
            }
        }
        m
    };
    let presses = (0..1i32 << 25)
        .find(|set| {
            let mut t = tiles;
            let mut rest = *set;
            while rest != 0 {
                t ^= turns(rest.trailing_zeros() as i32);
                rest &= rest - 1;
            }
            t == ALL_TILES
        })
        .expect("unsolvable tiles");
    for i in 0..25 {
        if presses & (1 << i) != 0 {
            let button = com(&format!("icthalarins_tile_game:ics_{}", i + 1));
            client.if_button(1, button, u16::MAX, TypeId::NULL);
            ticks(engine, 2);
        }
    }
    ticks(engine, 6);
    converse(engine, client, &[], 100);
    ticks(engine, 4);
}

fn login_at(engine: &mut Engine, name: &str, (x, z): (u16, u16), var: i32) -> HarnessClient {
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    engine.tick();
    set_main_var(engine, client.pid, var);
    life::set(engine.harness_player_mut(client.pid).unwrap(), 99 * life::SCALE);
    engine.harness_telejump(client.pid, x, 0, z);
    ticks(engine, 3);
    client.packets();
    client
}

/// The salt lake west of the city fills an empty bucket.
#[test]
fn the_salt_lake_fills_a_bucket() {
    runner::on_loaded_engine(|engine| {
        let water = at(51, 44, 25, 28);
        let mut client = login_at(engine, "ics_lake", (water.0 + 1, water.1), 8);
        give(engine, client.pid, &[("bucket_empty", 1)]);
        engine.tick();
        let errors_before = counters::get(&COUNTERS.script_errors);
        use_on_loc(engine, &mut client, water, "icthalarins_waters_edge", "bucket_empty");
        assert!(slot_of(engine, client.pid, "ics_little_saltwaterbucket").is_some());
        assert_eq!(counters::get(&COUNTERS.script_errors), errors_before);
    });
}

/// Once the Wanderer has shown it, the rock is a way into the city; the wall crack leads out.
#[test]
fn the_rock_passage_and_the_wall_crack() {
    runner::on_loaded_engine(|engine| {
        let rock = at(51, 44, 59, 41);
        let mut client = login_at(engine, "ics_rock", (rock.0 - 1, rock.1), 2);
        let id = multi_var(engine, "ics_little_multi");
        engine.harness_player_mut(client.pid).unwrap().vars.set(id, VarValue::Int(1 << 20));
        ticks(engine, 2);
        let errors_before = counters::get(&COUNTERS.script_errors);
        click_loc(engine, &mut client, 1, rock, "ics_little_entrance_multi");
        assert_eq!(here(engine, &client), at(51, 43, 55, 44));
        click_loc(engine, &mut client, 1, at(51, 43, 57, 44), "ics_wall_crack");
        assert_eq!(here(engine, &client), at(51, 43, 57, 44));
        click_loc(engine, &mut client, 1, at(51, 43, 57, 44), "ics_wall_crack");
        assert_eq!(here(engine, &client), at(51, 43, 56, 44));
        assert_eq!(counters::get(&COUNTERS.script_errors), errors_before);
    });
}

/// Standing on a wall crusher's tile in flashback 1 hurts.
#[test]
fn a_wall_crusher_crushes() {
    runner::on_loaded_engine(|engine| {
        // The door is what starts the watch.
        let outside = at(51, 43, 30, 29);
        let mut client = login_at(engine, "ics_crush", outside, 2);
        give(engine, client.pid, &[("kittenobject", 1)]);
        engine.tick();
        let errors_before = counters::get(&COUNTERS.script_errors);
        click_loc(engine, &mut client, 1, at(51, 43, 30, 26), "icthalarins_temple_door");
        converse(engine, &mut client, &[], 100);
        ticks(engine, 12);
        assert_eq!(here(engine, &client), at(51, 143, 13, 21));
        let before = life::get(engine, client.pid);
        let (x, z) = at(51, 143, 24, 19);
        engine.harness_telejump(client.pid, x, 0, z);
        ticks(engine, 1);
        engine.harness_telejump(client.pid, x - 1, 0, z);
        ticks(engine, 3);
        assert!(before - life::get(engine, client.pid) >= 80, "not crushed");
        assert_eq!(counters::get(&COUNTERS.script_errors), errors_before);
    });
}

/// Flashback 1's way from the ladder end to the pit's south side, weaving past every crusher: the turns of
/// a shortest path over l51_143 with the crusher tiles left out.
const CRUSHER_WEAVE: [(u16, u16); 45] = [
    (12, 21), (12, 19), (23, 19), (24, 18), (25, 18), (26, 19), (27, 19), (28, 18), (29, 18), (30, 19),
    (35, 19), (36, 18), (38, 18), (39, 19), (41, 19), (42, 18), (43, 18), (44, 19), (44, 29), (41, 32),
    (40, 32), (39, 33), (37, 33), (36, 32), (34, 32), (34, 25), (32, 23), (27, 23), (27, 31), (24, 31),
    (24, 29), (23, 28), (23, 23), (22, 22), (17, 22), (17, 23), (16, 23), (16, 24), (15, 24), (13, 26),
    (13, 35), (14, 36), (25, 36), (27, 38), (27, 41),
];

/// Click the ground and wait until the player stands there.
fn walk_to(engine: &mut Engine, client: &mut HarnessClient, (x, z): (u16, u16)) {
    client.move_gameclick(x, z);
    for _ in 0..60 {
        engine.tick();
        if here(engine, client) == (x, z) {
            client.packets();
            return;
        }
    }
    panic!("stopped at {:?} on the way to {:?}", here(engine, client), (x, z));
}

/// From the Wanderer's first talk to the reward, with no stage set and no teleport inside the pyramid.
#[test]
fn quest_plays_from_first_talk_to_reward() {
    let town = |x, z| at(51, 43, x, z);
    let tomb = |x, z| at(51, 143, x, z);
    runner::on_loaded_engine(move |engine| {
        engine.harness_reset();
        let mut client = engine.harness_login_returning("ics_full").expect("login");
        engine.tick();
        eprintln!("ics step: logged in");
        // Items from elsewhere: the cat is Gertrude's Cat's, the salt from the lake and the font.
        give(
            engine,
            client.pid,
            &[
                ("kittenobject", 1),
                ("water_skin4", 1),
                ("tinderbox", 1),
                ("coins", 100),
                ("willow_logs", 1),
                ("knife", 1),
                ("bucket_empty", 1),
            ],
        );
        let p = engine.harness_player_mut(client.pid).unwrap();
        for s in 0..7 {
            p.stats.levels[s] = 99;
            p.stats.base_levels[s] = 99;
        }
        engine.tick();
        let errors_before = counters::get(&COUNTERS.script_errors);
        eprintln!("ics step: items given");

        travel(engine, &mut client, at(51, 44, 51, 33));
        chat(engine, &mut client, "ics_little_multi_wanderer", &["Ok I'll get your supplies."]);
        assert_eq!(stage(engine, &client), 1);
        chat(engine, &mut client, "ics_little_multi_wanderer", &["Yes I have them here."]);
        assert_eq!(stage(engine, &client), 2);

        // Flashback 1: the cat opens the door; the tile puzzle.
        click_loc(engine, &mut client, 1, town(30, 26), "icthalarins_temple_door");
        converse(engine, &mut client, &[], 100);
        ticks(engine, 12);
        assert_eq!(here(engine, &client), tomb(13, 21));
        // Past the crushers, over the pit, and the puzzle at the west door.
        note(engine, &client, "walk past the crushers");
        let before = life::get(engine, client.pid);
        for (x, z) in CRUSHER_WEAVE {
            walk_to(engine, &mut client, tomb(x, z));
        }
        assert!(life::get(engine, client.pid) >= before, "crushed on the way");
        click_loc(engine, &mut client, 2, tomb(27, 42), "ics_little_pit_to");
        assert!(here(engine, &client).1 > tomb(0, 44).1, "north of the pit");
        click_loc(engine, &mut client, 1, tomb(16, 47), "icthalarins_ancient_temple_door");
        solve_tiles(engine, &mut client);
        assert_eq!(stage(engine, &client), 3);

        travel(engine, &mut client, town(34, 35));
        chat(engine, &mut client, "sphinx", &["The answer's 9.", "I've got to get going."]);
        assert_eq!(stage(engine, &client), 4);
        travel(engine, &mut client, town(17, 24));
        chat(engine, &mut client, "ics_little_hipriest_town", &[]);
        assert_eq!(stage(engine, &client), 5);

        // Flashback 2: door, pit, west chamber, jar, guardian.
        let (pot, jar_obj, guardian, pot_z) = JARS[jar(engine, client.pid)];
        travel(engine, &mut client, town(30, 29));
        click_loc(engine, &mut client, 1, town(30, 26), "icthalarins_temple_door");
        assert_eq!(here(engine, &client), tomb(13, 21), "into the pyramid at stage 5");
        click_loc(engine, &mut client, 2, tomb(27, 42), "ics_little_pit_to");
        assert!(here(engine, &client).1 > tomb(0, 44).1, "north of the pit");
        assert_eq!(stage(engine, &client), 27);
        click_loc(engine, &mut client, 1, tomb(16, 47), "icthalarins_ancient_temple_door");
        click_loc(engine, &mut client, 1, tomb(22, pot_z), pot);
        kill(engine, &mut client, guardian, 6);
        assert_eq!(stage(engine, &client), 6);
        click_loc(engine, &mut client, 1, tomb(16, 47), "icthalarins_ancient_temple_door");
        solve_tiles(engine, &mut client);
        use_on_loc(engine, &mut client, tomb(22, pot_z), pot, jar_obj);
        converse(engine, &mut client, &[], 100);
        ticks(engine, 4);
        assert_eq!(stage(engine, &client), 7);
        click_loc(engine, &mut client, 1, tomb(16, 47), "icthalarins_ancient_temple_door");
        click_loc(engine, &mut client, 2, tomb(27, 44), "ics_little_pit_to");
        click_loc(engine, &mut client, 1, tomb(13, 20), "ics_ladder");
        assert_eq!(here(engine, &client), town(30, 29));

        // The errands.
        travel(engine, &mut client, town(17, 24));
        chat(engine, &mut client, "ics_little_hipriest_town", &[]);
        assert_eq!(stage(engine, &client), 8);
        // The salt: the lake, the font, the font again.
        travel(engine, &mut client, at(51, 44, 26, 28));
        use_on_loc(engine, &mut client, at(51, 44, 25, 28), "icthalarins_waters_edge", "bucket_empty");
        let font = town(41, 4);
        travel(engine, &mut client, font);
        use_on_loc(engine, &mut client, font, "icthalarins_suntrap_centre", "ics_little_saltwaterbucket");
        click_loc(engine, &mut client, 1, font, "icthalarins_suntrap_centre");
        assert!(slot_of(engine, client.pid, "ics_little_pileofsalt").is_some());
        travel(engine, &mut client, town(18, 14));
        chat(engine, &mut client, "embalmer", &[]);
        travel(engine, &mut client, town(40, 37));
        chat(engine, &mut client, "raetul", &[]);
        travel(engine, &mut client, at(36, 55, 4, 50));
        use_on_loc(engine, &mut client, at(36, 55, 4, 50), "evergreen", "knife");
        travel(engine, &mut client, town(49, 19));
        chat(engine, &mut client, "carpenter", &["Alright, I'll get the wood for you."]);
        chat(engine, &mut client, "carpenter", &[]);
        travel(engine, &mut client, town(18, 14));
        chat(engine, &mut client, "embalmer", &[]);
        travel(engine, &mut client, town(49, 19));
        chat(engine, &mut client, "carpenter", &[]);
        assert_eq!(stage(engine, &client), 18);

        // Flashback 3: the unholy symbol in the east chamber.
        travel(engine, &mut client, town(30, 29));
        click_loc(engine, &mut client, 1, town(30, 26), "icthalarins_temple_door");
        click_loc(engine, &mut client, 2, tomb(31, 42), "ics_little_pit_to");
        converse(engine, &mut client, &[], 100);
        ticks(engine, 4);
        assert_eq!(stage(engine, &client), 28);
        click_loc(engine, &mut client, 1, tomb(42, 47), "icthalarins_ancient_temple_door");
        use_on_loc(engine, &mut client, tomb(35, 42), "ics_sarcophigi_door_2", "ics_little_unholy_symbol");
        converse(engine, &mut client, &[], 100);
        ticks(engine, 4);
        assert_eq!(stage(engine, &client), 19);

        // The ceremony, the Possessed Priest and the temple High Priest.
        click_loc(engine, &mut client, 1, tomb(42, 47), "icthalarins_ancient_temple_door");
        click_loc(engine, &mut client, 1, tomb(42, 47), "icthalarins_ancient_temple_door");
        converse(engine, &mut client, &[], 100);
        ticks(engine, 4);
        assert_eq!(stage(engine, &client), 20);
        kill(engine, &mut client, "ics_little_possessedpriest", 21);
        assert_eq!(stage(engine, &client), 21);
        chat(engine, &mut client, "ics_little_hipriest", &[]);
        converse(engine, &mut client, &[], 200);
        ticks(engine, 8);
        assert_eq!(stage(engine, &client), 25);

        // Out again and the reward.
        click_loc(engine, &mut client, 1, tomb(42, 47), "icthalarins_ancient_temple_door");
        click_loc(engine, &mut client, 2, tomb(31, 44), "ics_little_pit_to");
        click_loc(engine, &mut client, 1, tomb(13, 20), "ics_ladder");
        assert_eq!(here(engine, &client), town(30, 29));
        travel(engine, &mut client, town(17, 24));
        chat(engine, &mut client, "ics_little_hipriest_town", &[]);
        ticks(engine, 6);
        assert_eq!(stage(engine, &client), 26);
        assert!(slot_of(engine, client.pid, "ics_little_amulet_of_catspeak").is_some());
        assert_eq!(counters::get(&COUNTERS.script_errors), errors_before);
    });
}
