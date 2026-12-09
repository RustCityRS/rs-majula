//! 2011's Lumbridge and Draynor Tasks completed by talking: Doom! (62), Sage Advice (69) and The Rules of Engagement (72).
// 2009 has no task system, and 742 has its own task set.
#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::life;
use rs_test::names::{BACKPACK, com};
use rs_test::runner;
use rs_test::world;
use rs_test::talk::{converse, talk_to};
use rs_ver::TypeId;
use rsmod::rsmod::collision::collision_strategy::CollisionType;
use std::sync::Mutex;

const MINING: usize = 14;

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

/// "Sage Advice" (task 69, bit 8 of varp 1256): asking who he is.
#[test]
fn asking_the_sage_who_he_is_completes_sage_advice() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (client, messages) = talk(
            engine,
            "lumbridge_guide",
            "task_sage",
            |_, _| {},
            &["Who are you?"],
        );
        assert!(completed(&messages, "Sage Advice"), "{messages:?}");
        assert!(done(engine, &client, 1256, 8));
    });
}

/// Walking away from the Sage's first menu does not complete it.
#[test]
fn declining_the_sage_does_not_complete_sage_advice() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (client, messages) = talk(
            engine,
            "lumbridge_guide",
            "task_sage_no",
            |_, _| {},
            &["I'm fine for now, thanks."],
        );
        assert!(!completed(&messages, "Sage Advice"), "{messages:?}");
        assert!(!done(engine, &client, 1256, 8));
    });
}

/// "The Rules of Engagement" (task 72, bit 11 of varp 1256): asking the Draynor town crier about
/// the Rules of RuneScape.
#[test]
fn asking_the_town_crier_about_the_rules_completes_the_rules_of_engagement() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (client, messages) = talk(
            engine,
            "pmod_town_crier_draynor",
            "task_crier",
            |_, _| {},
            &["Tell me about the Rules of RuneScape."],
        );
        assert!(
            completed(&messages, "The Rules of Engagement"),
            "{messages:?}"
        );
        assert!(done(engine, &client, 1256, 11));
    });
}
