//! 2011's Lumbridge and Draynor Tasks completed by talking: Doom! (62). Also Beefy Bill's greeting.
// 2009 has no task system, and 742 has its own task set.
#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_test::runner;
use rs_test::talk::{converse, talk_to};
use rsmod::rsmod::collision::collision_strategy::CollisionType;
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

/// task_progress_overall (varpbit 8601: varp 1958 bits 0-11).
fn overall(engine: &Engine, client: &HarnessClient) -> i32 {
    varp(engine, client, 1958) & 0xFFF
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
    let line = format!("You have completed the Task '{task}'!");
    messages.contains(&line)
}

/// The spawned npc `name` nearest the origin of the list: its nid, level and a walkable tile beside
/// it.
fn beside(engine: &Engine, name: &str) -> (u16, u16, u8, u16) {
    let id = engine
        .cache
        .npcs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("npc.pack names {name}"))
        .id;
    let (nid, x, y, z) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == id)
        .map(|n| {
            let c = n.npc.pathing.coord;
            (n.npc.uid.nid(), c.x(), c.y(), c.z())
        })
        .unwrap_or_else(|| panic!("{name} is spawned"));
    // A walkable tile can still be across a wall from the npc (Father Urhney's at 3210,3149 has
    // one east of him), so the step from the npc to the tile must be open too.
    let (sx, sz) = [(1i8, 0i8), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, -1)]
        .into_iter()
        .filter(|&(dx, dz)| rsmod::can_travel(y, x, z, dx, dz, 1, 0, CollisionType::Normal))
        .map(|(dx, dz)| {
            (
                x.wrapping_add_signed(dx as i16),
                z.wrapping_add_signed(dz as i16),
            )
        })
        .find(|&(x, z)| !rsmod::is_flagged(x, z, y, 0x100 | 0x200000))
        .unwrap_or_else(|| panic!("a walkable tile beside {name}"));
    (nid, sx, y, sz)
}

/// Stands a new player beside npc `name`, talks to it, answers the dialogue with `choices`, and
/// gives the game messages said.
fn talk(
    engine: &mut Engine,
    name: &str,
    player: &str,
    setup: impl Fn(&mut Engine, &HarnessClient),
    choices: &[&str],
) -> (HarnessClient, Vec<String>) {
    let mut client = login(engine, player, 3222, 3218);
    let (nid, x, y, z) = beside(engine, name);
    engine.harness_telejump(client.pid, x, y, z);
    setup(engine, &client);
    for _ in 0..3 {
        engine.cycle();
    }
    client.packets();
    talk_to(&mut client, nid);
    let talk = converse(engine, &mut client, choices, 400);
    let mut messages = talk.messages;
    for _ in 0..4 {
        engine.cycle();
        messages.extend(
            HarnessClient::game_messages(&client.packets())
                .into_iter()
                .map(|(_, t)| t),
        );
    }
    (client, messages)
}

/// "Doom!" (task 62, bit 1 of varp 1256): the whole dialogue, then the task.
#[test]
fn hearing_the_doomsayer_out_completes_doom() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (client, messages) = talk(engine, "cws_doomsayer", "task_doom", |_, _| {}, &[]);
        assert!(completed(&messages, "Doom!"), "{messages:?}");
        assert!(done(engine, &client, 1256, 1));
        assert_eq!(overall(engine, &client), 1, "one task in total");
    });
}

/// Beefy Bill's greeting (a 2011-04-05 recording's, cited in beefy_bill.rs2).
#[test]
fn beefy_bill_greets_with_what_he_banks() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "task_bill", 3222, 3218);
        let (nid, x, y, z) = beside(engine, "gnomecopter_merchant");
        engine.harness_telejump(client.pid, x, y, z);
        for _ in 0..3 {
            engine.cycle();
        }
        client.packets();
        talk_to(&mut client, nid);
        let talk = converse(engine, &mut client, &[], 400);
        assert!(talk.said("Beefy Bill at your service!"), "{:?}", talk.texts);
        assert!(
            talk.said(
                "I can bank your beef, your cowhides and your flour, and I've got other stuff \
                 for trade. What's it to be?"
            ),
            "{:?}",
            talk.texts
        );
    });
}
