//! Recipe for Disaster: Another Cook's Quest (cache "Starting Out"), the Lumbridge Cook's
//! chapter. Progress `hundred_main_quest_var`: 0 not started, 1 started, 2 done (cache
//! all.quest entry 84). Cooking 10 to start (struct_598). Dialogue: RuneScape Wiki transcript
//! "Recipe for Disaster/Another Cook's Quest"; stages: 2011 wiki oldid 549470 (2011-05-21).

#![cfg(all(since_647, before_742))]

use rs_util::Nid;
use rs_engine::Engine;
use rs_engine::counters::{self, COUNTERS};
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::names::BACKPACK;
use rs_test::runner;
use rs_test::talk::{converse, talk_to};
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const QUEST_INTRO: u16 = 178;
const ACCEPT: i32 = (178 << 16) | 73;
const COOKING: usize = 7;

fn ty(engine: &Engine, kind: &str, name: &str) -> TypeId {
    let id = match kind {
        "obj" => engine.cache.objs.get_by_debugname(name).map(|t| t.id),
        "varp" => engine.cache.varps.get_by_debugname(name).map(|t| t.id),
        "inv" => engine.cache.invs.get_by_debugname(name).map(|t| t.id),
        _ => unreachable!(),
    };
    id.unwrap_or_else(|| panic!("no {kind} {name}"))
}

/// A varp, or a varpbit when `name` is one (hundred_main_quest_var is a varpbit).
fn set_var(engine: &mut Engine, client: &HarnessClient, name: &str, v: i32) {
    if let Some(bit) = engine.cache.varpbits.get_by_debugname(name) {
        let (basevar, start) = (bit.basevar, u32::from(bit.start_bit));
        let width = u32::from(bit.end_bit - bit.start_bit) + 1;
        let mask = (((1u64 << width) - 1) as u32) << start;
        let player = engine.harness_player_mut(client.pid).unwrap();
        let old = player.vars.get(basevar).as_int() as u32;
        player.vars.set(
            basevar,
            VarValue::Int(((old & !mask) | ((v as u32) << start)) as i32),
        );
        return;
    }
    let id = ty(engine, "varp", name);
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(id.g2(), VarValue::Int(v));
}

fn var(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    if let Some(bit) = engine.cache.varpbits.get_by_debugname(name) {
        let value = engine
            .harness_player(client.pid)
            .unwrap()
            .vars
            .get(bit.basevar)
            .as_int() as u32;
        let width = u32::from(bit.end_bit - bit.start_bit) + 1;
        return ((value >> bit.start_bit) & ((1u64 << width) - 1) as u32) as i32;
    }
    let id = ty(engine, "varp", name);
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(id.g2())
        .as_int()
}

fn give(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str, count: u32) {
    let o = ty(engine, "obj", name);
    let inv = ty(engine, "inv", "inv");
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot, o, count);
}

fn total(engine: &Engine, client: &HarnessClient, name: &str) -> u32 {
    let o = ty(engine, "obj", name);
    let inv = ty(engine, "inv", "inv");
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap()
        .total(o)
}

/// A player beside Lumbridge's cook, Cook's Assistant done, the quest at `stage`.
fn by_the_cook(engine: &mut Engine, name: &str, stage: i32, cooking: u16) -> (HarnessClient, Nid) {
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    engine.tick();
    let cook = engine
        .cache
        .npcs
        .get_by_debugname("cook")
        .expect("npc cook")
        .id;
    let (nid, x, z) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == cook)
        .map(|n| {
            (
                n.npc.uid.nid(),
                n.npc.pathing.coord.x(),
                n.npc.pathing.coord.z(),
            )
        })
        .expect("Lumbridge's cook");
    engine.harness_telejump(client.pid, x + 1, 0, z);
    set_var(engine, &client, "cookquest", 2);
    set_var(engine, &client, "hundred_main_quest_var", stage);
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.stats.levels[COOKING] = cooking;
    player.stats.base_levels[COOKING] = cooking;
    engine.tick();
    client.packets();
    (client, nid)
}

#[test]
fn handing_over_all_four_ingredients_completes_the_quest() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors_before = counters::get(&COUNTERS.script_errors);
        let (mut client, nid) = by_the_cook(engine, "rfd_done", 1, 10);
        give(engine, &client, 0, "eye_of_newt", 1);
        give(engine, &client, 1, "greenmans_ale", 1);
        give(engine, &client, 2, "rotten_tomato", 1);
        give(engine, &client, 3, "hundred_fruit_blast", 1);
        talk_to(&mut client, nid);
        let talk = converse(engine, &mut client, &[], 80);
        assert!(
            talk.said("You absolutely MUST go through into the dining room"),
            "{:?}",
            talk.texts
        );
        assert_eq!(var(engine, &client, "hundred_main_quest_var"), 2);
        for o in [
            "eye_of_newt",
            "greenmans_ale",
            "rotten_tomato",
            "hundred_fruit_blast",
        ] {
            assert_eq!(total(engine, &client, o), 0, "{o} is handed over");
        }
        assert_eq!(counters::get(&COUNTERS.script_errors), errors_before);
    });
}

#[test]
fn a_missing_ingredient_keeps_the_quest_open() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = by_the_cook(engine, "rfd_missing", 1, 10);
        give(engine, &client, 0, "eye_of_newt", 1);
        talk_to(&mut client, nid);
        let talk = converse(engine, &mut client, &[], 80);
        assert!(
            talk.said("I'm afraid I only have an eye of newt with me"),
            "{:?}",
            talk.texts
        );
        assert_eq!(var(engine, &client, "hundred_main_quest_var"), 1);
        assert_eq!(total(engine, &client, "eye_of_newt"), 1);
    });
}

#[test]
fn ashes_on_the_fruit_blast_make_the_disgusting_one() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        for (name, blast, made) in [
            ("rfd_ash", "fruit_blast", 1),
            ("rfd_premade", "premade_fruit_blast", 0),
        ] {
            let (mut client, _) = by_the_cook(engine, name, 1, 10);
            give(engine, &client, 0, "ashes", 1);
            give(engine, &client, 1, blast, 1);
            let ashes = ty(engine, "obj", "ashes");
            let target = ty(engine, "obj", blast);
            client.if_button_t(BACKPACK, 0, ashes, BACKPACK, 1, target);
            for _ in 0..3 {
                engine.tick();
            }
            assert_eq!(total(engine, &client, "hundred_fruit_blast"), made, "{blast}");
            assert_eq!(total(engine, &client, "ashes"), 1 - made, "{blast}");
        }
    });
}

#[test]
fn the_cook_offers_the_quest_at_cooking_ten_and_the_window_starts_it() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors_before = counters::get(&COUNTERS.script_errors);
        let (mut client, nid) = by_the_cook(engine, "rfd_start10", 0, 10);
        talk_to(&mut client, nid);
        let talk = converse(
            engine,
            &mut client,
            &[
                "Do you have any other quests for me?",
                "Angry! It makes me angry!",
                "What seems to be the problem?",
            ],
            120,
        );
        assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
        assert!(
            engine
                .harness_player(client.pid)
                .unwrap()
                .is_interface_open(QUEST_INTRO),
            "the quest-start window opens; {:?}",
            talk.texts
        );
        assert_eq!(var(engine, &client, "hundred_main_quest_var"), 0);
        client.if_button(1, ACCEPT, 0xFFFF, TypeId::NULL);
        for _ in 0..3 {
            engine.tick();
        }
        let after = converse(engine, &mut client, &[], 60);
        assert_eq!(
            var(engine, &client, "hundred_main_quest_var"),
            1,
            "after Yes: {:?} {:?} {:?}",
            after.texts,
            after.messages,
            after.unanswered
        );
        assert_eq!(total(engine, &client, "coins"), 100);
        assert_eq!(counters::get(&COUNTERS.script_errors), errors_before);
    });
}

#[test]
fn cooking_nine_is_not_offered_the_quest() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = by_the_cook(engine, "rfd_start9", 0, 9);
        talk_to(&mut client, nid);
        let talk = converse(
            engine,
            &mut client,
            &["Do you have any other quests for me?"],
            20,
        );
        assert!(talk.unanswered.is_some(), "the option is not on the menu");
        assert_eq!(var(engine, &client, "hundred_main_quest_var"), 0);
    });
}
