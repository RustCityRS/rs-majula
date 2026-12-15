//! Lumbridge and Draynor Task 90, the Wise Old Man's telescope. Its var is varp 1257 bit 6 (cache 786's task struct).

// 2009 has no task system, and 742 has its own task set.
#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_test::runner;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

fn varp(engine: &Engine, client: &HarnessClient, id: u16) -> i32 {
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(id)
        .as_int()
}

/// Whether the task whose var is bit `bit` of varp `id` is done.
fn done(engine: &Engine, client: &HarnessClient, id: u16, bit: u32) -> bool {
    (varp(engine, client, id) as u32 >> bit) & 1 == 1
}

fn login(engine: &mut Engine, name: &str, x: u16, z: u16) -> HarnessClient {
    engine.harness_reset();
    let mut client = engine
        .harness_login_returning_at(name, x, z)
        .expect("login");
    for _ in 0..10 {
        engine.cycle();
    }
    client.packets();
    client
}

fn completed(messages: &[String], task: &str) -> bool {
    rs_test::talk::completed(messages, task)
}

/// Task 90: observing the telescope (level 1, 3089,3251).
#[test]
fn observing_the_telescope_completes_eye_on_the_prize() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "task_wom_scope", 3089, 3252);
        engine.harness_telejump(client.pid, 3089, 1, 3252);
        for _ in 0..3 {
            engine.cycle();
        }
        client.packets();
        let loc = engine
            .cache
            .locs
            .get_by_debugname("wise_old_man_telescope")
            .expect("loc.pack names the telescope")
            .id;
        client.op_loc(1, 3089, 3251, loc);
        let talk = rs_test::talk::converse(engine, &mut client, &[], 80);
        assert!(talk.said("You look through the telescope..."), "{talk:?}");
        assert!(
            talk.said("So you're not planning to attack the Tower?"),
            "{talk:?}"
        );
        let mut messages = talk.messages;
        for _ in 0..3 {
            engine.cycle();
            let said = HarnessClient::game_messages(&client.packets());
            messages.extend(said.into_iter().map(|(_, t)| t));
        }
        assert!(completed(&messages, "Eye on the Prize"), "{messages:?}");
        assert!(done(engine, &client, 1257, 6));
    });
}
