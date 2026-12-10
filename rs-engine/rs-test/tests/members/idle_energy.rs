//! Run energy back while standing or walking, not resting, at May 2011: the
//! Energy wiki page (revisions 4281476, 2011-05-15, and 4295962, 2011-05-19)
//! gives 0.45 a second at agility 1, full in 1 min 47 s at 70 and 1 min 27 s
//! at 90. Energy counts 1/100ths of a percent and a tick is 0.6 s, so that is
//! 27, 56.07 and 68.97 a tick. On a free world agility gives nothing, so the
//! free suite (`free/idle_energy.rs` shares this file) asserts 27 at 70.

#![cfg(since_647)]

use rs_engine::Engine;
use rs_test::runner;

const AGILITY: usize = 16;

/// What one idle tick adds to a player of this agility, from empty.
fn gained_in_a_tick(engine: &mut Engine, agility: u16) -> u16 {
    let client = engine.harness_login_returning("idleenergy").expect("login");
    for _ in 0..3 {
        engine.cycle();
    }
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.stats.base_levels[AGILITY] = agility;
    player.runenergy = 0;
    engine.cycle();
    engine.harness_player(client.pid).unwrap().runenergy
}

#[test]
fn standing_comes_back_by_agility_on_a_members_world() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        if !crate::MEMBERS {
            assert_eq!(gained_in_a_tick(engine, 70), 27, "free world, agility 70");
            return;
        }
        assert_eq!(gained_in_a_tick(engine, 1), 27, "0.45%/s");
        assert_eq!(gained_in_a_tick(engine, 70), 56, "full in 1 min 47 s");
        assert_eq!(gained_in_a_tick(engine, 90), 69, "full in 1 min 27 s");
    });
}
