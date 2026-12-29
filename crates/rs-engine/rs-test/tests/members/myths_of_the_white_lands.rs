//! Myths of the White Lands, part 1: Explorer Jack's offer (`motwl_main` 5 when accepted, 0 when
//! declined), the quest list's progress and Isidor's teleport to the Land of Snow when the phrase
//! is given. The lines are the 2020 transcript's (RuneScape Wiki, oldid 32992590), later than 2011.

// 2011 content: the quest list row 148 and Isidor are 647's.
#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::names::BACKPACK;
use rs_test::runner;
use rs_test::talk::{converse, talk_to};
use rs_util::Nid;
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
        engine.tick();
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
        engine.tick();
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
        assert!(
            talk.said("don't underestimate yourself"),
            "{:?}",
            talk.texts
        );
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
            engine.tick();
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
        engine.tick();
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
        assert!(
            z > 5760 + 36,
            "slid on past the clicked tile: z {}",
            z - 5760
        );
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
        // Map square 31_89's tile 1,6: the snow patch beside the first room's archway.
        assert_eq!(coord_of(engine, &client), (1984 + 1, 0, 5696 + 6));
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

// ---- Part 3: the cave rooms, the archways and the bonus walls ----

const CRAFTING: usize = 12;
const AGILITY: usize = 16;

fn varp_1365(engine: &Engine, client: &HarnessClient) -> i32 {
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(1365)
        .as_int()
}

fn set_varp_1365(engine: &mut Engine, client: &HarnessClient, value: i32) {
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(1365, VarValue::Int(value));
}

fn xp_of(engine: &Engine, client: &HarnessClient, stat: usize) -> i32 {
    engine.harness_player(client.pid).unwrap().stats.xp[stat]
}

/// Puts the named objs in the backpack's first slots.
fn give(engine: &mut Engine, client: &HarnessClient, objs: &[&str]) {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let ids: Vec<_> = objs
        .iter()
        .map(|o| engine.cache.objs.get_by_debugname(o).unwrap().id)
        .collect();
    let backpack = engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap();
    for (slot, id) in ids.into_iter().enumerate() {
        backpack.set(slot as u16, id, 1);
    }
}

fn loc_id(engine: &Engine, name: &str) -> rs_ver::TypeId {
    engine.cache.locs.get_by_debugname(name).unwrap().id
}

#[test]
fn the_crafting_wall_pays_2000_xp_once() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "motwl_crafting");
        set_varp_1365(engine, &client, 5);
        give(engine, &client, &["hammer", "chisel"]);
        engine.harness_telejump(client.pid, 1984 + 27, 0, 5696 + 2);
        settle(engine, &mut client, 3);
        // Below level 30 nothing is paid and the wall stays as it was.
        let icicle = loc_id(engine, "motwl_painting_crafting");
        client.op_loc(1, 1984 + 27, 5696, icicle);
        settle(engine, &mut client, 10);
        assert_eq!(xp_of(engine, &client, CRAFTING), 0);
        assert_eq!((varp_1365(engine, &client) >> 12) & 1, 0);
        engine.harness_add_xp(client.pid, CRAFTING, 140_000);
        settle(engine, &mut client, 2);
        let before = xp_of(engine, &client, CRAFTING);
        client.op_loc(1, 1984 + 27, 5696, icicle);
        settle(engine, &mut client, 10);
        // 2,000 xp, in the engine's tenths.
        assert_eq!(xp_of(engine, &client, CRAFTING) - before, 20_000);
        assert_eq!((varp_1365(engine, &client) >> 12) & 1, 1);
        // The cleared wall pays nothing more.
        let before = xp_of(engine, &client, CRAFTING);
        let cleared = loc_id(engine, "motwl_painting_crafting");
        client.op_loc(1, 1984 + 27, 5696, cleared);
        settle(engine, &mut client, 10);
        assert_eq!(xp_of(engine, &client, CRAFTING), before);
        assert!(engine.script_errors.take().is_empty());
    });
}

#[test]
fn the_agility_roots_open_the_upper_path_and_the_wall_pays_10000_xp_once() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "motwl_agility");
        set_varp_1365(engine, &client, 5);
        engine.harness_telejump(client.pid, 1984 + 61, 0, 5696 + 1);
        settle(engine, &mut client, 3);
        let roots = loc_id(engine, "motwl_climbing_roots");
        // Level 1 Agility cannot climb them.
        client.op_loc(1, 1984 + 60, 5696 + 1, roots);
        settle(engine, &mut client, 10);
        assert_eq!((varp_1365(engine, &client) >> 15) & 1, 0);
        engine.harness_add_xp(client.pid, AGILITY, 1_700_000);
        settle(engine, &mut client, 2);
        client.op_loc(1, 1984 + 60, 5696 + 1, roots);
        settle(engine, &mut client, 10);
        assert_eq!((varp_1365(engine, &client) >> 15) & 1, 1, "upper path");
        // Map square 31_89's tile 59,1: on the path beside the painting.
        assert_eq!(coord_of(engine, &client), (1984 + 59, 0, 5696 + 1));
        let wall = loc_id(engine, "motwl_painting_agility");
        let before = xp_of(engine, &client, AGILITY);
        client.op_loc(1, 1984 + 58, 5696, wall);
        settle(engine, &mut client, 10);
        assert_eq!(xp_of(engine, &client, AGILITY) - before, 100_000);
        assert_eq!((varp_1365(engine, &client) >> 14) & 1, 1);
        let before = xp_of(engine, &client, AGILITY);
        client.op_loc(1, 1984 + 58, 5696, wall);
        settle(engine, &mut client, 10);
        assert_eq!(xp_of(engine, &client, AGILITY), before, "paid once");
        // Climbing the roots again comes back down to the east.
        client.op_loc(1, 1984 + 60, 5696 + 1, roots);
        settle(engine, &mut client, 10);
        assert_eq!(coord_of(engine, &client), (1984 + 61, 0, 5696 + 1));
        assert!(engine.script_errors.take().is_empty());
    });
}

#[test]
fn exit_room_on_an_archway_goes_back_a_room_and_tracks_it() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "motwl_exitroom");
        engine.harness_telejump(client.pid, 1984 + 34, 0, 5696 + 6);
        settle(engine, &mut client, 3);
        let arch = loc_id(engine, "motwl_archway");
        client.op_loc(1, 1984 + 32, 5696 + 6, arch);
        settle(engine, &mut client, 10);
        // The previous room's start: map square 31_89's tile 17,6.
        assert_eq!(coord_of(engine, &client), (1984 + 17, 0, 5696 + 6));
        assert_eq!(room(engine, &client), 2);
        assert!(engine.script_errors.take().is_empty());
    });
}

#[test]
fn the_cave_floor_slides_like_the_ice() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "motwl_caveslide");
        set_varp_1365(engine, &client, 5);
        engine.harness_telejump(client.pid, 2048 + 45, 0, 5760 + 35);
        settle(engine, &mut client, 3);
        let loc = loc_id(engine, "motwl_crevice_entrance");
        client.op_loc(1, 2048 + 46, 5760 + 35, loc);
        settle(engine, &mut client, 10);
        assert_eq!(coord_of(engine, &client), (1984 + 1, 0, 5696 + 6));
        client.move_gameclick(1984 + 3, 5696 + 6);
        settle(engine, &mut client, 25);
        let (x, y, z) = coord_of(engine, &client);
        assert_eq!((y, z), (0, 5696 + 6));
        assert!(
            x > 1984 + 3,
            "slid on past the clicked tile: x {}",
            x - 1984
        );
        assert_eq!(room(engine, &client), 1);
        assert!(engine.script_errors.take().is_empty());
    });
}

#[test]
fn studying_the_instruction_wall_lets_the_pipe_be_shouted_into() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "motwl_study");
        set_varp_1365(engine, &client, 5);
        engine.harness_telejump(client.pid, 1984 + 33, 0, 5696 + 26);
        settle(engine, &mut client, 3);
        let wall = loc_id(engine, "motwl_painting_instruction");
        client.op_loc(1, 1984 + 32, 5696 + 27, wall);
        settle(engine, &mut client, 10);
        assert_eq!(main_stage(engine, &client), 30);
        assert!(engine.script_errors.take().is_empty());
    });
}

// ---- Part 4: the block-pushing room and the crevices ----

/// `motwl_temp`: varp 1366; `motwl_hint` is its bits 3-4.
fn hint_tries(engine: &Engine, client: &HarnessClient) -> i32 {
    (engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(1366)
        .as_int()
        >> 3)
        & 0x3
}

/// Squeezes through the cave entrance so the floor's slide is armed, then stands the player in
/// room 6 (the room tracked by the stage's varp bits 7-9).
fn enter_room_six(engine: &mut Engine, client: &mut HarnessClient, stage: i32, x: u16, z: u16) {
    engine.harness_telejump(client.pid, 2048 + 45, 0, 5760 + 35);
    settle(engine, client, 3);
    let loc = loc_id(engine, "motwl_crevice_entrance");
    client.op_loc(1, 2048 + 46, 5760 + 35, loc);
    settle(engine, client, 10);
    set_varp_1365(engine, client, stage | (6 << 7));
    engine.harness_telejump(client.pid, 1984 + x, 0, 5696 + z);
    settle(engine, client, 3);
}

#[test]
fn the_yetis_scream_throws_the_player_back_and_the_third_try_sets_the_hint() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "motwl_scream");
        enter_room_six(engine, &mut client, 5, 29, 23);
        settle(engine, &mut client, 10);
        engine.harness_telejump(client.pid, 1984 + 29, 0, 5696 + 23);
        settle(engine, &mut client, 5);
        assert_eq!(coord_of(engine, &client), (1984 + 29, 0, 5696 + 23));
        assert_eq!(hint_tries(engine, &client), 0);
        for tries in 1..=3 {
            // Each try starts at the doorway again (the throw leaves the walk's route behind).
            engine.harness_telejump(client.pid, 1984 + 29, 0, 5696 + 23);
            settle(engine, &mut client, 3);
            client.move_gameclick(1984 + 30, 5696 + 23);
            settle(engine, &mut client, 25);
            // Back at room 6's start, the stones loosened, the tries counted.
            assert_eq!(coord_of(engine, &client), (1984 + 17, 0, 5696 + 23));
            assert_eq!(main_stage(engine, &client), 10);
            assert_eq!(room(engine, &client), 6);
            assert_eq!(hint_tries(engine, &client), tries);
        }
        assert!(engine.script_errors.take().is_empty());
    });
}

/// The npc id of the `motwl_stone` standing on the given tile of map square 31_89.
fn stone_at(engine: &Engine, x: u16, z: u16) -> Option<Nid> {
    let id = engine
        .cache
        .npcs
        .get_by_debugname("motwl_stone")
        .unwrap()
        .id;
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| {
            let c = n.npc.pathing.coord;
            n.npc.active && n.npc.uid.id() == id && (c.x(), c.z()) == (1984 + x, 5696 + z)
        })
        .map(|n| n.npc.uid.nid())
}

#[test]
fn pushing_both_blocks_into_the_niches_sets_their_varbits_and_the_stage() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "motwl_blocks");
        set_varp_1365(engine, &client, 5 | (6 << 7));
        // Before the scream the blocks do not move.
        engine.harness_telejump(client.pid, 1984 + 21, 0, 5696 + 20);
        settle(engine, &mut client, 3);
        let nid = stone_at(engine, 21, 21).expect("the first block stands at 21,21");
        client.op_npc(1, nid);
        settle(engine, &mut client, 6);
        assert!(stone_at(engine, 21, 21).is_some());
        assert_eq!(coord_of(engine, &client), (1984 + 21, 0, 5696 + 20));
        // After it they slide one tile a push, away from the player, into the niche at 21,30.
        set_varp_1365(engine, &client, 10 | (6 << 7));
        for z in 22..=30 {
            let nid = stone_at(engine, 21, z - 1).expect("the block is where it was pushed to");
            client.op_npc(1, nid);
            settle(engine, &mut client, 6);
            assert_eq!(coord_of(engine, &client), (1984 + 21, 0, 5696 + z - 1));
        }
        assert!(
            stone_at(engine, 21, 30).is_none(),
            "the block fills the niche"
        );
        assert_eq!((varp_1365(engine, &client) >> 10) & 3, 1);
        assert_eq!(main_stage(engine, &client), 10);
        // The second block, from 24,18 north to the niche at 24,30.
        engine.harness_telejump(client.pid, 1984 + 24, 0, 5696 + 17);
        settle(engine, &mut client, 3);
        for z in 19..=30 {
            let nid = stone_at(engine, 24, z - 1).expect("the block is where it was pushed to");
            client.op_npc(1, nid);
            settle(engine, &mut client, 6);
        }
        assert_eq!((varp_1365(engine, &client) >> 10) & 3, 3);
        assert_eq!(main_stage(engine, &client), 20);
        assert!(engine.script_errors.take().is_empty());
    });
}

#[test]
fn the_crevices_lead_to_the_north_ledge_once_the_blocks_are_in_place() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "motwl_crevices");
        // Blocks not yet placed: the crevice does not open.
        set_varp_1365(engine, &client, 10 | (5 << 7));
        engine.harness_telejump(client.pid, 1984 + 14, 0, 5696 + 30);
        settle(engine, &mut client, 3);
        let c56 = loc_id(engine, "motwl_crevice_56");
        client.op_loc(1, 1984 + 15, 5696 + 30, c56);
        settle(engine, &mut client, 6);
        assert_eq!(coord_of(engine, &client), (1984 + 14, 0, 5696 + 30));
        // Both placed (stage 20): up onto the ledge, east along it, through to room 7 and back.
        set_varp_1365(engine, &client, 20 | (3 << 10) | (5 << 7));
        client.op_loc(1, 1984 + 15, 5696 + 30, c56);
        settle(engine, &mut client, 6);
        assert_eq!(coord_of(engine, &client), (1984 + 17, 1, 5696 + 30));
        assert_eq!(room(engine, &client), 6);
        engine.harness_telejump(client.pid, 1984 + 30, 1, 5696 + 30);
        settle(engine, &mut client, 3);
        let d = loc_id(engine, "motwl_crevice_67_2");
        client.op_loc(1, 1984 + 31, 5696 + 30, d);
        settle(engine, &mut client, 6);
        assert_eq!(coord_of(engine, &client), (1984 + 33, 0, 5696 + 30));
        assert_eq!(room(engine, &client), 7);
        let c = loc_id(engine, "motwl_crevice_67");
        client.op_loc(1, 1984 + 32, 5696 + 30, c);
        settle(engine, &mut client, 6);
        let (_, level, z) = coord_of(engine, &client);
        assert_eq!(
            (level, z),
            (1, 5696 + 30),
            "on the ledge (the ice may carry the player along it)"
        );
        let b = loc_id(engine, "motwl_crevice_56_2");
        engine.harness_telejump(client.pid, 1984 + 17, 1, 5696 + 30);
        settle(engine, &mut client, 3);
        client.op_loc(1, 1984 + 16, 5696 + 30, b);
        settle(engine, &mut client, 6);
        assert_eq!(coord_of(engine, &client), (1984 + 14, 0, 5696 + 30));
        assert_eq!(room(engine, &client), 5);
        assert!(engine.script_errors.take().is_empty());
    });
}

// ---- Part 5: the seventh room: the shout, the droppings and the Woodcutting wall ----

const WOODCUTTING: usize = 8;

fn count_of(engine: &Engine, client: &HarnessClient, obj: &str) -> u32 {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let id = engine.cache.objs.get_by_debugname(obj).unwrap().id;
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap()
        .total(id)
}

#[test]
fn shouting_into_the_pipe_faints_the_yeti_and_the_droppings_give_the_stones() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "motwl_shout");
        // Before the wall is studied the pipe has no Shout-in: the stage stays.
        set_varp_1365(engine, &client, 20 | (7 << 7));
        engine.harness_telejump(client.pid, 1984 + 34, 0, 5696 + 27);
        settle(engine, &mut client, 3);
        let pipe = loc_id(engine, "motwl_megaphone");
        client.op_loc(1, 1984 + 35, 5696 + 27, pipe);
        settle(engine, &mut client, 10);
        assert_eq!(main_stage(engine, &client), 20);
        // Studied (stage 30): the shout faints the yeti (stage 40).
        set_varp_1365(engine, &client, 30 | (7 << 7));
        client.op_loc(1, 1984 + 35, 5696 + 27, pipe);
        settle(engine, &mut client, 10);
        assert_eq!(main_stage(engine, &client), 40);
        // The droppings give the stones, once (the temporary varbit hides them until the relog).
        engine.harness_telejump(client.pid, 1984 + 44, 0, 5696 + 21);
        settle(engine, &mut client, 3);
        let drop = loc_id(engine, "motwl_yeti_droppings_base");
        client.op_loc(1, 1984 + 45, 5696 + 21, drop);
        settle(engine, &mut client, 10);
        assert_eq!(count_of(engine, &client, "motwl_yeti_dung"), 1);
        assert!(engine.script_errors.take().is_empty());
    });
}

#[test]
fn the_woodcutting_wall_pays_20000_xp_once() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "motwl_woodcutting");
        set_varp_1365(engine, &client, 5);
        engine.harness_telejump(client.pid, 1984 + 30, 1, 5696 + 27);
        settle(engine, &mut client, 3);
        let wall = loc_id(engine, "motwl_painting_woodcutting");
        // Level 1 and no hatchet: nothing is paid.
        client.op_loc(1, 1984 + 31, 5696 + 27, wall);
        settle(engine, &mut client, 10);
        assert_eq!(xp_of(engine, &client, WOODCUTTING), 0);
        engine.harness_add_xp(client.pid, WOODCUTTING, 20_000_000);
        settle(engine, &mut client, 2);
        client.op_loc(1, 1984 + 31, 5696 + 27, wall);
        settle(engine, &mut client, 10);
        assert_eq!(
            xp_of(engine, &client, WOODCUTTING),
            20_000_000,
            "no hatchet"
        );
        give(engine, &client, &["bronze_axe"]);
        // Before the yeti has fainted the player only remarks on the wall.
        client.op_loc(1, 1984 + 31, 5696 + 27, wall);
        settle(engine, &mut client, 10);
        assert_eq!(xp_of(engine, &client, WOODCUTTING), 20_000_000, "too early");
        set_varp_1365(engine, &client, 40);
        client.op_loc(1, 1984 + 31, 5696 + 27, wall);
        settle(engine, &mut client, 10);
        assert_eq!(xp_of(engine, &client, WOODCUTTING) - 20_000_000, 200_000);
        assert_eq!((varp_1365(engine, &client) >> 13) & 1, 1);
        let before = xp_of(engine, &client, WOODCUTTING);
        let cleared = loc_id(engine, "motwl_painting_woodcutting");
        client.op_loc(1, 1984 + 31, 5696 + 27, cleared);
        settle(engine, &mut client, 10);
        assert_eq!(xp_of(engine, &client, WOODCUTTING), before);
        assert!(engine.script_errors.take().is_empty());
    });
}

// ---- Part 6: the three snow imps and the enchanted stones ----

#[test]
fn imps_enchant_the_stones() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "motwl_imps");
        // The imps are spawned: Marvin, Marius and Benny.
        for imp in ["motwl_imp_1", "motwl_imp_2", "motwl_imp_3"] {
            let id = engine.cache.npcs.get_by_debugname(imp).unwrap().id;
            assert!(
                engine
                    .npc_list
                    .npcs
                    .iter()
                    .flatten()
                    .any(|n| n.npc.uid.id() == id),
                "{imp} is spawned"
            );
        }
        // Stage 40 with the stones: talking to an imp runs the scripted talk.
        set_varp_1365(engine, &client, 40 | (7 << 7));
        give(engine, &client, &["motwl_yeti_dung"]);
        let talk = talk_with(engine, &mut client, "motwl_imp_1", &[]);
        assert!(talk.said("We's snow imps!"), "{:?}", talk.texts);
        assert!(talk.said("The dung is enchanted"), "{:?}", talk.texts);
        assert!(
            talk.said("Teach that explorer a good lesson."),
            "{:?}",
            talk.texts
        );
        assert_eq!(count_of(engine, &client, "motwl_yeti_dung"), 0);
        assert_eq!(count_of(engine, &client, "motwl_yeti_dung_enchanted"), 1);
        assert_eq!(main_stage(engine, &client), 50);
        assert!(engine.script_errors.take().is_empty());
    });
}

#[test]
fn the_exit_portal_keeps_the_enchanted_stones() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "motwl_keep");
        set_varp_1365(engine, &client, 50);
        give(engine, &client, &["motwl_yeti_dung_enchanted"]);
        engine.harness_telejump(client.pid, 2048 + 23, 0, 5760 + 43);
        settle(engine, &mut client, 3);
        let loc = loc_id(engine, "motwl_exit_portal");
        client.op_loc(1, 2048 + 22, 5760 + 43, loc);
        settle(engine, &mut client, 10);
        assert_eq!(coord_of(engine, &client), (3072 + 29, 0, 9536 + 36));
        assert_eq!(count_of(engine, &client, "motwl_yeti_dung_enchanted"), 1);
        assert!(engine.script_errors.take().is_empty());
    });
}

// ---- Part 7: finishing with Explorer Jack ----

/// `motwl_temp` (varp 1366): bit 1 is `motwl_cash`.
fn set_varp_1366(engine: &mut Engine, client: &HarnessClient, value: i32) {
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(1366, VarValue::Int(value));
}

fn varp_1366(engine: &Engine, client: &HarnessClient) -> i32 {
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(1366)
        .as_int()
}

#[test]
fn finishing_with_jack_completes_the_quest() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        for (name, choice, line) in [
            (
                "motwl_finish_truth",
                "Tell the truth about what the stones are.",
                "Thanks for the heads-up, chum",
            ),
            (
                "motwl_finish_prank",
                "Carry on with the imps' prank.",
                "Did you mention a reward?",
            ),
        ] {
            let mut client = login(engine, name);
            set_varp_1365(engine, &client, 50);
            give(engine, &client, &["motwl_yeti_dung_enchanted"]);
            let talk = talk_with(
                engine,
                &mut client,
                "atlum_explorer_jack",
                &["Myths of the White Lands.", choice],
            );
            assert!(talk.said("Have you found the stones?"), "{:?}", talk.texts);
            assert!(talk.said(line), "{:?}", talk.texts);
            assert!(talk.said("this old lamp"), "{:?}", talk.texts);
            // The 2008-12-16 scroll, without its "!": one reward line, the lamp.
            assert!(
                talk.texts
                    .iter()
                    .any(|t| t == "You have completed Myths of the White Lands"),
                "{:?}",
                talk.texts
            );
            assert!(talk.said("500 xp reward lamp"), "{:?}", talk.texts);
            assert!(!talk.said("5,000 coins"), "{:?}", talk.texts);
            assert_eq!(main_stage(engine, &client), 60, "complete");
            assert_eq!(count_of(engine, &client, "atlum_easy_lamp"), 1);
            assert_eq!(count_of(engine, &client, "motwl_yeti_dung_enchanted"), 0);
            // The 5,000 coins wait for the relog or the five minutes.
            assert_eq!(count_of(engine, &client, "coins"), 0);
            assert_eq!(varp_1366(engine, &client) & 2, 2);
            assert!(engine.script_errors.take().is_empty());
        }
    });
}

#[test]
fn jack_without_the_enchanted_stones_sends_the_player_away() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "motwl_nostones");
        set_varp_1365(engine, &client, 50);
        let talk = talk_with(
            engine,
            &mut client,
            "atlum_explorer_jack",
            &["Myths of the White Lands."],
        );
        assert!(talk.said("Have you found the stones?"), "{:?}", talk.texts);
        assert_eq!(main_stage(engine, &client), 50);
        assert_eq!(count_of(engine, &client, "atlum_easy_lamp"), 0);
        assert!(engine.script_errors.take().is_empty());
    });
}

#[test]
fn relog_pays_5000_coins_once() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "motwl_cash");
        // Just completed: the temporary varbit holds the coins back; Jack gives the post-quest line.
        set_varp_1365(engine, &client, 60);
        set_varp_1366(engine, &client, 2);
        let talk = talk_with(
            engine,
            &mut client,
            "atlum_explorer_jack",
            &["Myths of the White Lands."],
        );
        assert!(talk.said("come back later"), "{:?}", talk.texts);
        assert_eq!(count_of(engine, &client, "coins"), 0);
        // After a relog the temporary varp is clear: Jack pays, once.
        set_varp_1366(engine, &client, 0);
        let talk = talk_with(
            engine,
            &mut client,
            "atlum_explorer_jack",
            &["Myths of the White Lands."],
        );
        assert!(talk.said("Sliding is great fun"), "{:?}", talk.texts);
        assert_eq!(count_of(engine, &client, "coins"), 5000);
        let talk = talk_with(
            engine,
            &mut client,
            "atlum_explorer_jack",
            &["Myths of the White Lands."],
        );
        assert!(talk.said("come back later"), "{:?}", talk.texts);
        assert_eq!(count_of(engine, &client, "coins"), 5000);
        assert!(engine.script_errors.take().is_empty());
    });
}

// ---- 2011 facts found after the port ----

/// The game messages of the next `cycles` ticks.
fn messages_of(engine: &mut Engine, client: &mut HarnessClient, cycles: usize) -> Vec<String> {
    let mut said = Vec::new();
    for _ in 0..cycles {
        engine.tick();
        said.extend(
            HarnessClient::game_messages(&client.packets())
                .into_iter()
                .map(|(_, t)| t),
        );
    }
    said
}

/// The cave rooms' circular snow patches (`motwl_ice_cave_platform`, map square 31_89, level 0).
const PATCHES: [(u16, u16); 20] = [
    (1, 6),
    (1, 22),
    (12, 23),
    (17, 6),
    (17, 23),
    (18, 14),
    (18, 26),
    (19, 20),
    (21, 28),
    (22, 21),
    (23, 18),
    (24, 25),
    (27, 20),
    (28, 29),
    (29, 17),
    (30, 21),
    (33, 6),
    (49, 6),
    (60, 1),
    (62, 12),
];

#[test]
fn a_snow_patch_stops_the_slide() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "motwl_patch");
        enter_room_six(engine, &mut client, 0, 17, 23);
        // A patch with two open tiles before it and two past it in a straight line, so only the
        // patch can stop a slide there.
        let open = |x: i32, z: i32| {
            (0..64).contains(&x)
                && (0..64).contains(&z)
                && !rsmod::is_flagged(
                    1984 + x as u16,
                    5696 + z as u16,
                    0,
                    0x100 | 0x200000 | 0x1ff,
                )
        };
        let (patch, (dx, dz)) = PATCHES
            .iter()
            .flat_map(|&(x, z)| {
                [(1, 0), (-1, 0), (0, 1), (0, -1)].map(|d| ((i32::from(x), i32::from(z)), d))
            })
            .find(|&((x, z), (dx, dz))| (-3..=2).all(|i| open(x + i * dx, z + i * dz)))
            .expect("a patch in open ice");
        let at = |i: i32| {
            (
                (1984 + patch.0 + i * dx) as u16,
                (5696 + patch.1 + i * dz) as u16,
            )
        };
        let (x, z) = at(-3);
        engine.harness_telejump(client.pid, x, 0, z);
        settle(engine, &mut client, 3);
        let (x, z) = at(-2);
        client.move_gameclick(x, z);
        settle(engine, &mut client, 20);
        let (x, z) = at(0);
        assert_eq!(
            coord_of(engine, &client),
            (x, 0, z),
            "patch {patch:?} {dx},{dz}"
        );
        // A click from the patch slides on past it.
        let (x, z) = at(1);
        client.move_gameclick(x, z);
        settle(engine, &mut client, 20);
        assert_ne!(
            coord_of(engine, &client),
            (x, 0, z),
            "slid on from the patch"
        );
        assert!(engine.script_errors.take().is_empty());
    });
}

#[test]
fn relogging_in_a_cave_room_restarts_it() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        engine.harness_reset();
        let mut client = engine
            .harness_login_returning_at("motwl_relog", 1984 + 40, 5696 + 6)
            .expect("login");
        settle(engine, &mut client, 10);
        assert_eq!(coord_of(engine, &client), (1984 + 33, 0, 5696 + 6));
        assert!(engine.script_errors.take().is_empty());
    });
}

#[test]
fn a_teleport_off_the_ice_ends_the_slide() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "motwl_telestop");
        arrive(engine, &mut client);
        engine.harness_telejump(client.pid, 2048 + 45, 0, 5760 + 35);
        settle(engine, &mut client, 3);
        client.move_gameclick(2048 + 45, 5760 + 36);
        engine.tick();
        engine.harness_telejump(client.pid, 3222, 0, 3218);
        settle(engine, &mut client, 10);
        assert_eq!(coord_of(engine, &client), (3222, 0, 3218));
        assert!(engine.script_errors.take().is_empty());
    });
}

#[test]
fn no_emotes_or_fires_on_the_ice() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "motwl_onice");
        arrive(engine, &mut client);
        // emotes (464), emote_wave (com 7).
        client.if_button(1, (464 << 16) | 7, 0xFFFF, rs_ver::TypeId::NULL);
        let said = messages_of(engine, &mut client, 3);
        assert!(
            said.iter().any(|m| m == "You can't do that while on ice."),
            "{said:?}"
        );
        give(engine, &client, &["tinderbox", "logs"]);
        let id = |n: &str| engine.cache.objs.get_by_debugname(n).unwrap().id;
        let (tinderbox, logs) = (id("tinderbox"), id("logs"));
        client.if_button_t(BACKPACK, 0, tinderbox, BACKPACK, 1, logs);
        let said = messages_of(engine, &mut client, 3);
        assert!(
            said.iter()
                .any(|m| m == "You can't light a fire on ice. The ground is too wet."),
            "{said:?}"
        );
        assert!(engine.script_errors.take().is_empty());
    });
}

#[test]
fn isidor_will_not_teleport_a_sled() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "motwl_sled");
        give(engine, &client, &["trollromance_toboggon_waxed"]);
        let talk = talk_with(engine, &mut client, "motwl_isidor", &["Ectosum glissendo."]);
        assert!(talk.said("a phobia of sleds"), "{:?}", talk.texts);
        settle(engine, &mut client, 4);
        assert!(
            coord_of(engine, &client).2 > 9000,
            "still in the tower's basement"
        );
        assert!(engine.script_errors.take().is_empty());
    });
}
