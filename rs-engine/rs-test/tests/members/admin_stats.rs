//! The admin API's player edits name and reach every stat the revision has.
//!
//! From 530 the client keeps 25 stats, 21 to 24 being Hunter, Construction,
//! Summoning and Dungeoneering (`stat.pack`); Dungeoneering is listed from 647. Before 530 (where rs-test
//! doesn't run) 289's slots end at Runecraft (20): `console`'s unit tests.

#![cfg(since_530)]

use rs_engine::console::Change;
use rs_engine::with_engine;
use rs_entity::build::STAT_COUNT;
use rs_test::runner;

const SUMMONING: u8 = 23;

#[test]
fn set_stat_reaches_summoning_in_a_save() {
    runner::on_loaded_engine(|engine| {
        let mut profile = engine.harness_returning_profile().expect("profile");
        let said = engine.edit_profile(
            &mut profile,
            &Change::SetStat {
                stat: SUMMONING,
                level: 50,
            },
        );
        assert_eq!(said, Ok("Set Summoning to 50.".to_owned()));
        assert_eq!(profile.levels[SUMMONING as usize], 50);
        assert!(profile.stats[SUMMONING as usize] > 0);

        let sheet = engine.profile_sheet(&profile);
        #[cfg(since_647)]
        assert_eq!(sheet.stats.len(), 25);
        #[cfg(before_647)]
        assert_eq!(sheet.stats.len(), 24);
        let summoning = sheet.stats.iter().find(|s| s.id == SUMMONING).unwrap();
        assert_eq!(summoning.name, "Summoning");
        assert_eq!(summoning.base, 50);
        let last = sheet.stats.last().unwrap();
        // Dungeoneering came out in April 2010, after 530.
        #[cfg(since_647)]
        assert_eq!((last.id, last.name.as_str()), (24, "Dungeoneering"));
        #[cfg(before_647)]
        assert_eq!((last.id, last.name.as_str()), (23, "Summoning"));
        #[cfg(before_647)]
        assert_eq!(
            engine.edit_profile(&mut profile, &Change::SetStat { stat: 24, level: 5 }),
            Err("There's no stat 24.".to_owned())
        );

        let said = engine.edit_profile(
            &mut profile,
            &Change::SetStat {
                stat: STAT_COUNT as u8,
                level: 50,
            },
        );
        assert_eq!(said, Err("There's no stat 25.".to_owned()));
    });
}

#[test]
fn set_stat_reaches_summoning_online() {
    runner::on_loaded_engine(|engine| {
        engine.harness_reset();
        let client = engine.harness_login_returning("summoner").expect("login");
        engine.cycle();
        let user37 = engine.harness_player(client.pid).unwrap().uid.username37();
        // As the server applies it: inside the engine's scripting scope.
        let said = with_engine(engine, |engine| {
            engine.edit_player(
                user37,
                &Change::SetStat {
                    stat: SUMMONING,
                    level: 40,
                },
            )
        });
        assert_eq!(said, Some(Ok("Set Summoning to 40.".to_owned())));
        let player = engine.harness_player(client.pid).unwrap();
        assert_eq!(player.stats.base_levels[SUMMONING as usize], 40);
        assert_eq!(player.stats.levels[SUMMONING as usize], 40);
        let sheet = engine.player_sheet(user37).unwrap();
        assert!(
            sheet
                .stats
                .iter()
                .any(|s| s.id == 23 && s.name == "Summoning")
        );
    });
}
