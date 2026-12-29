//! Resting on a free-to-play world (general/scripts/musician.rs2).

#![cfg(all(since_647, before_742))]

use rs_pack::types::PlayerStat;
use rs_test::runner;
use rs_ver::TypeId;

/// The run orb's background (topstat_run:run_background, 750:1).
const RUN_ORB: i32 = (750 << 16) | 1;

/// Agility makes no difference to a rest on a free world: the update
/// "caused Agility to offer no extra benefits on Free-to-play worlds"
/// (Agility, revid 4281185, 2011-05-15).
#[test]
fn agility_does_not_speed_a_rest_up() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut targets = Vec::new();
        for level in [1, 99] {
            engine.harness_reset();
            let mut client = engine
                .harness_login_returning("free_rester")
                .expect("login");
            for _ in 0..10 {
                engine.tick();
            }
            // Lumbridge, clear of the musician.
            engine.harness_telejump(client.pid, 3235, 0, 3225);
            for _ in 0..3 {
                engine.tick();
            }
            let player = engine.harness_player_mut(client.pid).unwrap();
            player.stats.base_levels[PlayerStat::Agility as usize] = level;
            player.stats.levels[PlayerStat::Agility as usize] = level;
            client.if_button(2, RUN_ORB, 0xFFFF, TypeId::NULL);
            engine.tick();
            engine.harness_player_mut(client.pid).unwrap().runenergy = 0;
            for _ in 0..6 {
                engine.tick();
            }
            let before = engine.harness_player(client.pid).unwrap().runenergy;
            for _ in 0..10 {
                engine.tick();
            }
            let after = engine.harness_player(client.pid).unwrap().runenergy;
            targets.push(after - before);
        }
        // 168 a tick, 2.8% a second, at agility 1.
        assert_eq!(targets, [1680, 1680], "agility 1 and 99");
    });
}
