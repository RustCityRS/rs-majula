//! Icthlarin's Little Helper at 2011 (rev 647): the burial chamber ladder.
//!
//! Sources: 647 map l51_143 (ics_ladder at 13,20, op "Climb-up") and the 2016 Wayback copy of
//! the wiki transcript. The exit tile is this port's (listed in the PR).

#![cfg(all(since_647, before_742))]

use rs_util::Pid;
use rs_engine::counters::{self, COUNTERS};
use rs_pack::cache::VarValue;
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
        let c = engine.harness_player(client.pid).unwrap().pathing.coord;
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

/// The pit at stage 5 starts flashback 2 (stage 27, the guardian is spawned).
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
