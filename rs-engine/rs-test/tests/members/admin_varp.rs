//! The admin API's player edit sets a player variable (a quest's stage, the Bank PIN's state) by
//! its config name or its id, in a save or on a player who is logged in.
//!
//! `cookquest` is varp 29 (`varp.pack`, identical at 530, 647 and 742): saved and sent to the
//! client; `eat_delay` is a temp varp that is neither.

#![cfg(since_530)]

use rs_engine::console::Change;
use rs_engine::with_engine;
use rs_test::runner;
use rs_test::server;

const COOKQUEST: u16 = 29;

fn set(varp: &str, value: i32) -> Change {
    Change::SetVarp {
        varp: varp.to_owned(),
        value,
    }
}

#[test]
fn set_varp_by_name_or_id_in_a_save() {
    runner::on_loaded_engine(|engine| {
        let mut profile = engine.harness_returning_profile().expect("profile");
        assert_eq!(
            engine.edit_profile(&mut profile, &set("cookquest", 2)),
            Ok("Set varp cookquest to 2.".to_owned())
        );
        assert!(profile.varps.contains(&(COOKQUEST, 2)));

        // By id, the reply still names it.
        assert_eq!(
            engine.edit_profile(&mut profile, &set("29", 1)),
            Ok("Set varp cookquest to 1.".to_owned())
        );
        let saved: Vec<_> = profile
            .varps
            .iter()
            .filter(|(v, _)| *v == COOKQUEST)
            .collect();
        assert_eq!(saved, [&(COOKQUEST, 1)], "one entry, replaced");

        // 0 is the default: saves leave it out.
        engine
            .edit_profile(&mut profile, &set("cookquest", 0))
            .unwrap();
        assert!(profile.varps.iter().all(|(v, _)| *v != COOKQUEST));

        assert_eq!(
            engine.edit_profile(&mut profile, &set("no_such_varp", 1)),
            Err("There's no varp no_such_varp.".to_owned())
        );
        assert_eq!(
            engine.edit_profile(&mut profile, &set("65000", 1)),
            Err("There's no varp 65000.".to_owned())
        );
        assert_eq!(
            engine.edit_profile(&mut profile, &set("eat_delay", 1)),
            Err("eat_delay isn't saved, so it can only be set while they're logged in.".to_owned())
        );
    });
}

#[test]
fn set_varp_online_updates_the_client() {
    runner::on_loaded_engine(|engine| {
        engine.harness_reset();
        let mut client = engine
            .harness_login_returning("questtester")
            .expect("login");
        engine.cycle();
        let user37 = engine.harness_player(client.pid).unwrap().uid.username37();
        client.packets();
        // As the server applies it: inside the engine's scripting scope.
        let said = with_engine(engine, |engine| {
            engine.edit_player(user37, &set("cookquest", 2))
        });
        assert_eq!(said, Some(Ok("Set varp cookquest to 2.".to_owned())));
        engine.cycle();
        let player = engine.harness_player(client.pid).unwrap();
        assert_eq!(player.vars.get(COOKQUEST).as_int(), 2);
        assert!(
            server::varps(&client.packets()).contains(&(COOKQUEST, 2)),
            "a transmitted varp reaches the client"
        );

        // By id too, and a varp that doesn't transmit is set without a packet.
        let said = with_engine(engine, |engine| engine.edit_player(user37, &set("29", 3)));
        assert_eq!(said, Some(Ok("Set varp cookquest to 3.".to_owned())));
        let said = with_engine(engine, |engine| {
            engine.edit_player(user37, &set("eat_delay", 5))
        });
        assert_eq!(said, Some(Ok("Set varp eat_delay to 5.".to_owned())));
        engine.cycle();
        let sent = server::varps(&client.packets());
        assert!(sent.contains(&(COOKQUEST, 3)));
        assert!(
            sent.iter()
                .all(|(v, _)| { Some(*v) != engine_varp(engine, "eat_delay") })
        );
    });
}

fn engine_varp(engine: &rs_engine::Engine, name: &str) -> Option<u16> {
    engine.cache.varps.get_by_debugname(name).map(|v| v.id.g2())
}
