//! Myths of the White Lands, part 1: Explorer Jack's offer (`motwl_main` 5 when accepted, 0 when
//! declined), the quest list's progress and Isidor's teleport to the Land of Snow when the phrase
//! is given. The lines are the 2020 transcript's (RuneScape Wiki, oldid 32992590), later than 2011.

// 2011 content: the quest list row 148 and Isidor are 647's.
#![cfg(since_647)]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_test::runner;
use rs_test::talk::{converse, talk_to};
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

/// `motwl_main`: bits 0-6 of varp 1365 (`motwl_xmas08`).
fn main_stage(engine: &Engine, client: &HarnessClient) -> i32 {
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(1365)
        .as_int()
        & 0x7f
}

fn login(engine: &mut Engine, name: &str) -> HarnessClient {
    engine.harness_reset();
    let mut client = engine
        .harness_login_returning_at(name, 3222, 3218)
        .expect("login");
    for _ in 0..10 {
        engine.cycle();
    }
    client.packets();
    client
}

/// Stands the player beside the npc `debugname` and talks to it, answering with `choices`.
fn talk_with(
    engine: &mut Engine,
    client: &mut HarnessClient,
    debugname: &str,
    choices: &[&str],
) -> rs_test::talk::Conversation {
    let id = engine.cache.npcs.get_by_debugname(debugname).unwrap().id;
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
        .unwrap_or_else(|| panic!("{debugname} is spawned"));
    let (sx, sz) = [(1i16, 0i16), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
        .find(|&(x, z)| !rsmod::is_flagged(x, z, y, 0x100 | 0x200000))
        .expect("a tile beside the npc");
    engine.harness_telejump(client.pid, sx, y, sz);
    for _ in 0..3 {
        engine.cycle();
    }
    client.packets();
    talk_to(client, nid);
    converse(engine, client, choices, 600)
}

#[test]
fn accepting_jacks_offer_starts_the_quest() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "motwl_accept");
        assert_eq!(main_stage(engine, &client), 0);
        let talk = talk_with(
            engine,
            &mut client,
            "atlum_explorer_jack",
            &["Myths of the White Lands.", "Yes.", "Actually, never mind."],
        );
        assert!(talk.said("Splendid!"), "{:?}", talk.texts);
        assert_eq!(main_stage(engine, &client), 5, "started");
        assert!(engine.script_errors.take().is_empty());
    });
}

#[test]
fn declining_leaves_the_quest_unstarted() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "motwl_decline");
        let talk = talk_with(
            engine,
            &mut client,
            "atlum_explorer_jack",
            &["Myths of the White Lands.", "No."],
        );
        assert!(talk.said("don't underestimate yourself"), "{:?}", talk.texts);
        assert_eq!(main_stage(engine, &client), 0);
    });
}

#[test]
fn isidor_teleports_to_the_land_of_snow_for_the_phrase() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "motwl_isidor");
        let talk = talk_with(engine, &mut client, "motwl_isidor", &["Ectosum glissendo."]);
        assert!(talk.said("Ectossum glissendo!"), "{:?}", talk.texts);
        for _ in 0..4 {
            engine.cycle();
        }
        let at = engine.harness_player(client.pid).unwrap().pathing.coord;
        // map square 32_90's tile 44,35, level 0.
        assert_eq!((at.x(), at.y(), at.z()), (2048 + 44, 0, 5760 + 35));
        assert!(engine.script_errors.take().is_empty());
    });
}
