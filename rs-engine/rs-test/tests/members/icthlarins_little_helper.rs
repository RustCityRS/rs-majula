//! Icthlarin's Little Helper at 2011 (rev 647): the burial chamber ladder.
//!
//! Sources: 647 map l51_143 (ics_ladder at 13,20, op "Climb-up") and the 2016 Wayback copy of
//! the wiki transcript. The exit tile is this port's (listed in the PR).

#![cfg(all(since_647, before_742))]

use rs_engine::counters::{self, COUNTERS};
use rs_test::runner;

/// Ladder at square 51_143, tile 13 20.
const LADDER: (u16, u16) = (3277, 9172);
/// Town side of the pyramid door, 51_43 tile 30 25.
const EXIT: (u16, u16) = (3294, 2777);

#[test]
fn ladder_leaves_the_burial_chamber() {
    runner::on_loaded_engine(|engine| {
        engine.harness_reset();
        let mut client = engine.harness_login_returning("ics_ladder").expect("login");
        engine.cycle();
        engine.harness_telejump(client.pid, LADDER.0, 0, LADDER.1 + 1);
        for _ in 0..2 {
            engine.cycle();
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
            engine.cycle();
        }
        assert_eq!(counters::get(&COUNTERS.script_errors), errors_before);
        let c = engine.harness_player(client.pid).unwrap().pathing.coord;
        assert_eq!((c.x(), c.z()), EXIT);
    });
}
