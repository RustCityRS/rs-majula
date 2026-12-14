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

/// `motwl_room`: bits 7-9 of varp 1365 (`motwl_xmas08`).
fn room(engine: &Engine, client: &HarnessClient) -> i32 {
    (engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(1365)
        .as_int()
        >> 7)
        & 0x7
}

fn settle(engine: &mut Engine, client: &mut HarnessClient, cycles: usize) {
    for _ in 0..cycles {
        engine.cycle();
    }
    client.packets();
}

fn coord_of(engine: &Engine, client: &HarnessClient) -> (u16, u8, u16) {
    let at = engine.harness_player(client.pid).unwrap().pathing.coord;
    (at.x(), at.y(), at.z())
}

/// Isidor's teleport, so the Land of Snow's ice is armed the way a player's arrival does it.
fn arrive(engine: &mut Engine, client: &mut HarnessClient) {
    talk_with(engine, client, "motwl_isidor", &["Ectosum glissendo."]);
    settle(engine, client, 4);
}

#[test]
fn the_ice_slides_the_player_on_until_something_blocks() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "motwl_slide");
        arrive(engine, &mut client);
        // The corridor west of the cave entrance (map square 32_90, x 45, z 32-38): one tile
        // north is clicked, the ice carries the player on to the corridor's end.
        engine.harness_telejump(client.pid, 2048 + 45, 0, 5760 + 35);
        settle(engine, &mut client, 3);
        client.move_gameclick(2048 + 45, 5760 + 36);
        settle(engine, &mut client, 20);
        let (x, y, z) = coord_of(engine, &client);
        assert_eq!((x, y), (2048 + 45, 0));
        assert!(z > 5760 + 36, "slid on past the clicked tile: z {}", z - 5760);
        // It has stopped: another few ticks leave it where it is.
        settle(engine, &mut client, 5);
        assert_eq!(coord_of(engine, &client), (x, y, z));
        assert!(engine.script_errors.take().is_empty());
    });
}

#[test]
fn squeezing_through_the_cave_entrance_enters_the_first_room() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "motwl_squeeze");
        assert_eq!(room(engine, &client), 0);
        engine.harness_telejump(client.pid, 2048 + 45, 0, 5760 + 35);
        settle(engine, &mut client, 3);
        let loc = engine
            .cache
            .locs
            .get_by_debugname("motwl_crevice_entrance")
            .unwrap()
            .id;
        client.op_loc(1, 2048 + 46, 5760 + 35, loc);
        settle(engine, &mut client, 10);
        // Map square 31_89's tile 2,6: beside the first room's archway.
        assert_eq!(coord_of(engine, &client), (1984 + 2, 0, 5696 + 6));
        assert_eq!(room(engine, &client), 1);
        assert!(engine.script_errors.take().is_empty());
    });
}

#[test]
fn exit_cave_on_an_archway_leaves_the_caves() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "motwl_exitcave");
        engine.harness_telejump(client.pid, 1984 + 2, 0, 5696 + 6);
        settle(engine, &mut client, 3);
        let loc = engine
            .cache
            .locs
            .get_by_debugname("motwl_archway")
            .unwrap()
            .id;
        client.op_loc(2, 1984, 5696 + 6, loc);
        settle(engine, &mut client, 10);
        assert_eq!(coord_of(engine, &client), (2048 + 45, 0, 5760 + 35));
        assert_eq!(room(engine, &client), 0);
        assert!(engine.script_errors.take().is_empty());
    });
}

#[test]
fn the_exit_portal_returns_to_the_wizards_tower() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "motwl_portal");
        engine.harness_telejump(client.pid, 2048 + 23, 0, 5760 + 43);
        settle(engine, &mut client, 3);
        let loc = engine
            .cache
            .locs
            .get_by_debugname("motwl_exit_portal")
            .unwrap()
            .id;
        client.op_loc(1, 2048 + 22, 5760 + 43, loc);
        settle(engine, &mut client, 10);
        // Map square 48_149's tile 29,36, level 0: beside Isidor.
        assert_eq!(coord_of(engine, &client), (3072 + 29, 0, 9536 + 36));
        assert!(engine.script_errors.take().is_empty());
    });
}
