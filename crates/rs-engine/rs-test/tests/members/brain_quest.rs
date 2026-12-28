//! The Great Brain Robbery at 647 (rs-majula-spec 647/quests/brain_quest.toml): Brother Tranquility's
//! linear pitch and return menu, the statue and the broken stairs, the gas ward and the ending.

#![cfg(since_530)]

use rs_engine::Engine;
use rs_engine::counters::{self, COUNTERS};
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_pack::cache::varp::VarPlayerScope;
use rs_test::names::BACKPACK;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, talk_to};
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

fn varp_id(engine: &Engine, name: &str) -> rs_ver::TypeId {
    engine.cache.varps.get_by_debugname(name).expect(name).id
}

fn varp(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let id = varp_id(engine, name);
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(id.g2())
        .as_int()
}

fn set_varp(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let id = varp_id(engine, name);
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(id.g2(), VarValue::Int(value));
}

fn login(engine: &mut Engine, name: &str) -> HarnessClient {
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    for _ in 0..10 {
        engine.tick();
    }
    client.packets();
    client
}

fn jump(engine: &mut Engine, client: &mut HarnessClient, x: u16, level: u8, z: u16) {
    engine.harness_telejump(client.pid, x, level, z);
    for _ in 0..3 {
        engine.tick();
    }
    client.packets();
}

fn coord(engine: &Engine, client: &HarnessClient) -> (u16, u8, u16) {
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    (c.x(), c.y(), c.z())
}

fn talk(
    engine: &mut Engine,
    client: &mut HarnessClient,
    npc: &str,
    choices: &[&str],
) -> Conversation {
    let id = engine.cache.npcs.get_by_debugname(npc).expect(npc).id;
    let (nid, at) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == id)
        .map(|n| (n.npc.uid.nid(), n.npc.pathing.coord))
        .unwrap_or_else(|| panic!("{npc} is spawned"));
    jump(engine, client, at.x(), at.y(), at.z() - 1);
    talk_to(client, nid);
    converse(engine, client, choices, 400)
}

/// An op on a placed loc, then the chat and boxes it shows.
fn use_loc(
    engine: &mut Engine,
    client: &mut HarnessClient,
    op: u8,
    loc: &str,
    (x, z): (u16, u16),
) -> Conversation {
    let loc = engine.cache.locs.get_by_debugname(loc).expect(loc).id;
    client.op_loc(op, x, z, loc);
    converse(engine, client, &[], 20)
}

fn tells(talk: &Conversation, line: &str) {
    assert!(
        talk.messages.iter().any(|m| m == line),
        "{line:?}; chat {:?} (texts {:?})",
        talk.messages,
        talk.texts
    );
}

fn give(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str, count: u32) {
    let obj = engine.cache.objs.get_by_debugname(name).expect(name).id;
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot, obj, count);
}

fn held(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let obj = engine.cache.objs.get_by_debugname(name).expect(name).id;
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap()
        .total(obj) as i32
}

#[test]
fn brain_quest_pitch_starts_quest() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors_before = counters::get(&COUNTERS.script_errors);
        for name in ["brain_quest_var", "brain_extra_var", "brain_extra_var_2"] {
            let id = varp_id(engine, name);
            let scope = engine.cache.varps.get_by_id(id).expect(name).scope;
            assert!(scope == VarPlayerScope::Perm, "{name} is saved");
        }
        let mut client = login(engine, "brain_2011");
        set_varp(engine, &client, "brain_quest_var", 0);
        let talk = talk(engine, &mut client, "brain_tranquility", &[]);
        assert!(
            talk.said("Is there any part of your problem you can tell me?"),
            "{:?}",
            talk.texts
        );
        assert!(talk.unanswered.is_none(), "no menu: {:?}", talk.unanswered);
        assert_eq!(
            varp(engine, &client, "brain_quest_var"),
            10,
            "started: {:?}",
            talk.texts
        );
        assert_eq!(coord(engine, &client), (3785, 0, 2826), "Harmony landing");
        assert_eq!(
            counters::get(&COUNTERS.script_errors),
            errors_before,
            "script errors"
        );
    });
}

#[test]
fn brain_quest_return_visit_refusal() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors_before = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "brain_return");
        set_varp(engine, &client, "brain_quest_var", 0);
        set_varp(engine, &client, "brain_extra_var", 1);
        let talk = talk(
            engine,
            &mut client,
            "brain_tranquility",
            &["Oh, what a pity."],
        );
        assert!(talk.said("...polish my runestones."), "{:?}", talk.texts);
        assert_eq!(varp(engine, &client, "brain_quest_var"), 0);
        assert_eq!(
            counters::get(&COUNTERS.script_errors),
            errors_before,
            "script errors"
        );
    });
}

#[test]
fn brain_quest_statue_and_broken_stairs() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors_before = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "brain_cavern");
        set_varp(engine, &client, "brain_quest_var", 10);
        jump(engine, &mut client, 3795, 0, 2846);
        let statue = (3795, 2844);
        let pull = use_loc(engine, &mut client, 1, "brain_statue_saradomin", statue);
        tells(
            &pull,
            "You pull the statue, revealing the hole underneath...",
        );
        let down = use_loc(engine, &mut client, 1, "brain_statue_saradomin", statue);
        tells(&down, "You climb down into a dank, cramped cavern.");
        assert_eq!(coord(engine, &client), (3785, 0, 9254));

        jump(engine, &mut client, 3828, 1, 9254);
        let stairs = (3829, 9254);
        let bare = use_loc(
            engine,
            &mut client,
            1,
            "brain_underwater_stairs_multi",
            stairs,
        );
        tells(
            &bare,
            "You need a hammer, 10 nails and 4 normal planks to repair the broken stairs.",
        );
        give(engine, &client, 0, "hammer", 1);
        give(engine, &client, 1, "nails", 10);
        for slot in 2..6 {
            give(engine, &client, slot, "woodplank", 1);
        }
        let repair = use_loc(
            engine,
            &mut client,
            1,
            "brain_underwater_stairs_multi",
            stairs,
        );
        tells(&repair, "You repair the steps.");
        assert_eq!(
            (
                held(engine, &client, "nails"),
                held(engine, &client, "woodplank")
            ),
            (0, 0)
        );
        use_loc(
            engine,
            &mut client,
            2,
            "brain_underwater_stairs_multi",
            stairs,
        );
        assert_eq!(
            coord(engine, &client),
            (3828, 0, 9254),
            "down the repaired stairs"
        );
        assert_eq!(
            counters::get(&COUNTERS.script_errors),
            errors_before,
            "script errors"
        );
    });
}

#[test]
fn brain_quest_gas_ward_talk_keeps_the_statue_bits() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors_before = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "brain_ward");
        set_varp(engine, &client, "brain_quest_var", 50);
        set_varp(engine, &client, "brain_extra_var_2", 2 << 6);
        let talk = talk(
            engine,
            &mut client,
            "brain_island_tranquility",
            &["Not at the moment, thanks."],
        );
        assert!(talk.said("you are not a brain surgeon"), "{:?}", talk.texts);
        assert_eq!(varp(engine, &client, "brain_extra_var_2"), (2 << 6) | 1);
        assert_eq!(
            counters::get(&COUNTERS.script_errors),
            errors_before,
            "script errors"
        );
    });
}

#[test]
fn brain_quest_ending_shows_the_recorded_scroll() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors_before = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "brain_ending");
        set_varp(engine, &client, "brain_quest_var", 120);
        let talk = talk(engine, &mut client, "brain_island_tranquility", &[]);
        assert!(
            talk.said("Here is a lamp blessed by Saradomin."),
            "{:?}",
            talk.texts
        );
        assert!(talk.said("2000 Construction XP and"), "{:?}", talk.texts);
        assert_eq!(varp(engine, &client, "brain_quest_var"), 130);
        assert_eq!(held(engine, &client, "brain_blessed_lamp"), 1);
        assert_eq!(
            counters::get(&COUNTERS.script_errors),
            errors_before,
            "script errors"
        );
    });
}

/// Clicks the floor at (x, z) until the player stands there on `level`.
fn walk(engine: &mut Engine, client: &mut HarnessClient, x: u16, level: u8, z: u16) {
    for _ in 0..8 {
        client.move_gameclick(x, z);
        for _ in 0..40 {
            engine.tick();
        }
        client.packets();
        if coord(engine, client) == (x, level, z) {
            return;
        }
    }
    assert_eq!(coord(engine, client), (x, level, z), "walked");
}

/// Harmony's landing is inside the windmill: out by its door, on foot to the beached ship, up its
/// ladder to the keg, and back to the monastery's front door.
#[test]
fn brain_quest_keg_walked_from_the_landing_blows_the_door() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors_before = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "brain_keg");
        set_varp(engine, &client, "brain_quest_var", 80);
        jump(engine, &mut client, 3785, 0, 2826);

        walk(engine, &mut client, 3786, 0, 2822);
        use_loc(
            engine,
            &mut client,
            1,
            "brain_mill_doubledoorl",
            (3786, 2822),
        );
        for _ in 0..5 {
            engine.tick();
        }
        assert_eq!(
            coord(engine, &client),
            (3786, 0, 2821),
            "out of the windmill"
        );

        walk(engine, &mut client, 3803, 0, 2873);
        use_loc(
            engine,
            &mut client,
            1,
            "brain_boat_loc_ladder_bottom",
            (3802, 2873),
        );
        for _ in 0..3 {
            engine.tick();
        }
        assert_eq!(
            coord(engine, &client),
            (3803, 1, 2873),
            "up the ship's ladder"
        );

        walk(engine, &mut client, 3800, 1, 2873);
        let deck = engine
            .cache
            .objs
            .get_by_debugname("brain_deck_gun_powder_barrel")
            .unwrap()
            .id;
        client.op_obj(3, 3799, 2873, deck);
        for _ in 0..8 {
            engine.tick();
        }
        client.packets();
        assert_eq!(
            held(engine, &client, "brain_inv_gun_powder_barrel"),
            1,
            "keg taken"
        );

        walk(engine, &mut client, 3803, 1, 2873);
        use_loc(
            engine,
            &mut client,
            1,
            "brain_boat_loc_ladder_top",
            (3802, 2873),
        );
        for _ in 0..3 {
            engine.tick();
        }
        assert_eq!(
            coord(engine, &client),
            (3803, 0, 2873),
            "down the ship's ladder"
        );

        walk(engine, &mut client, 3804, 0, 2844);
        let door = engine
            .cache
            .locs
            .get_by_debugname("brain_mon_entrance_door_multi")
            .unwrap()
            .id;
        let keg = engine
            .cache
            .objs
            .get_by_debugname("brain_inv_gun_powder_barrel")
            .unwrap()
            .id;
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        let pack = engine
            .harness_player(client.pid)
            .unwrap()
            .invs
            .get(&inv)
            .unwrap();
        let slot = (0..28u16)
            .find(|&s| pack.get(s).map(|i| i.obj) == Some(keg))
            .expect("keg in the backpack");
        client.op_loc_t(3805, 2844, door, BACKPACK, slot, keg);
        let wedge = converse(engine, &mut client, &[], 20);
        assert!(wedge.said("You wedge the barrel"), "{:?}", wedge.texts);
        assert_eq!(held(engine, &client, "brain_inv_gun_powder_barrel"), 0);
        assert_eq!(
            counters::get(&COUNTERS.script_errors),
            errors_before,
            "script errors"
        );
    });
}
