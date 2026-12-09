//! Run energy back while standing or walking, not resting, at 2011: the
//! Energy wiki page (Wayback, 2011-09-27) gives "0.45 per second" at agility
//! 1, "no difference when walking or standing still". Energy counts 1/100ths
//! of a percent and a tick is 0.6 s, so 0.45%/s is 27 a tick.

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
fn standing_at_agility_1_comes_back_at_045_percent_a_second() {
    runner::on_loaded_engine(|engine| {
        // 0.45%/s * 0.6 s = 0.27% = 27 of 10000
        assert_eq!(gained_in_a_tick(engine, 1), 27);
    });
}

#[test]
fn a_higher_agility_comes_back_faster() {
    runner::on_loaded_engine(|engine| {
        let low = gained_in_a_tick(engine, 1);
        let high = gained_in_a_tick(engine, 60);
        assert!(high > low, "agility 60 gave {high}, agility 1 gave {low}");
    });
}
