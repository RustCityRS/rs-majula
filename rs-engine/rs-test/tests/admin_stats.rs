//! The admin API's player edits name and reach every stat the revision has.
//!
//! From 530 the client keeps 25 stats, 21 to 24 being Hunter, Construction,
//! Summoning and Dungeoneering (`stat.pack`). Before 530 (where rs-test
//! doesn't run) 289's slots end at Runecraft (20): `console`'s unit tests.

#![cfg(since_530)]

use rs_engine::PlayerProfile;
use rs_engine::console::Change;
use rs_entity::build::STAT_COUNT;
use rs_test::runner;

const SUMMONING: u8 = 23;

fn blank_profile() -> PlayerProfile {
    PlayerProfile {
        x: 3222,
        z: 3218,
        y: 0,
        body: [0, 10, 18, 26, 33, 36, 42],
        colors: [0; 5],
        gender: 0,
        runenergy: 10000,
        playtime: 0,
        stats: [0; STAT_COUNT],
        levels: [1; STAT_COUNT],
        varps: Vec::new(),
        invs: Vec::new(),
        afk_zones: [0; 2],
        last_afk_zone: 0,
        public_chat: 0,
        private_chat: 0,
        trade_chat: 0,
        last_date: 0,
        exit: None,
        #[cfg(since_647)]
        display_name: None,
        #[cfg(all(since_647, before_742))]
        stockmarket: Default::default(),
    }
}

#[test]
fn set_stat_reaches_summoning_in_a_save() {
    runner::on_loaded_engine(|engine| {
        let mut profile = blank_profile();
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
        assert_eq!(sheet.stats.len(), 25);
        let summoning = sheet.stats.iter().find(|s| s.id == SUMMONING).unwrap();
        assert_eq!(summoning.name, "Summoning");
        assert_eq!(summoning.base, 50);
        let last = sheet.stats.last().unwrap();
        assert_eq!((last.id, last.name.as_str()), (24, "Dungeoneering"));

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
        let said = engine.edit_player(
            user37,
            &Change::SetStat {
                stat: SUMMONING,
                level: 40,
            },
        );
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
