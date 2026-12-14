//! Recipe for Disaster: Freeing the Mountain Dwarf. Progress `hundred_dwarf_quest`: 10 started,
//! 60 complete (cache all.quest entry 161); 20 to 50 are our own steps. Dialogue: RuneScape Wiki
//! transcript "Recipe for Disaster/Freeing the Mountain Dwarf"; stages: 2011 wiki oldid 4349550.

#![cfg(all(since_647, before_742))]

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

/// A player beside the old dwarf of the tunnel, the quest at `stage`.
fn by_the_dwarf(engine: &mut Engine, name: &str, stage: i32, dad: i32) -> (HarnessClient, u16) {
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    engine.cycle();
    let ids: Vec<TypeId> = ["an_old_dwarf", "hundred_dwarf_dad_rohak", "hundred_dwarf_dad_drunk"]
        .iter()
        .filter_map(|n| engine.cache.npcs.get_by_debugname(n).map(|t| t.id))
        .collect();
    let (nid, x, z) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| ids.contains(&n.npc.uid.id()))
        .map(|n| (n.npc.uid.nid(), n.npc.pathing.coord.x(), n.npc.pathing.coord.z()))
        .expect("the old dwarf");
    engine.harness_telejump(client.pid, x + 1, 0, z);
    set_var(engine, &client, "hundred_dwarf_quest", stage);
    set_var(engine, &client, "hundred_dwarf_multi_dad", dad);
    engine.cycle();
    client.packets();
    (client, nid)
}

#[test]
fn rohak_names_his_price_and_takes_the_gold() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors_before = counters::get(&COUNTERS.script_errors);
        let (mut client, nid) = by_the_dwarf(engine, "rfd1_price", 30, 1);
        give(engine, &client, 0, "coins", 100);
        talk_to(&mut client, nid);
        let talk = converse(engine, &mut client, &[], 80);
        assert!(talk.said("100 gold, no less!"), "{:?}", talk.texts);
        assert_eq!(var(engine, &client, "hundred_dwarf_quest"), 40);
        assert_eq!(total(engine, &client, "coins"), 0);
        assert_eq!(counters::get(&COUNTERS.script_errors), errors_before);
    });
}

#[test]
fn the_ingredients_bake_the_cake() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors_before = counters::get(&COUNTERS.script_errors);
        let (mut client, nid) = by_the_dwarf(engine, "rfd1_bake", 40, 1);
        give(engine, &client, 0, "egg", 1);
        give(engine, &client, 1, "pot_flour", 1);
        give(engine, &client, 2, "bucket_milk", 1);
        give(engine, &client, 3, "bowl_water", 1);
        talk_to(&mut client, nid);
        let talk = converse(engine, &mut client, &[], 80);
        assert!(talk.said("as good as my word"), "{:?}", talk.texts);
        assert_eq!(var(engine, &client, "hundred_dwarf_quest"), 50);
        for o in ["egg", "pot_flour", "bucket_milk", "bowl_water"] {
            assert_eq!(total(engine, &client, o), 0, "{o} is handed over");
        }
        assert_eq!(counters::get(&COUNTERS.script_errors), errors_before);
    });
}

#[test]
fn a_missing_ingredient_keeps_the_cake_unbaked() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = by_the_dwarf(engine, "rfd1_missing", 40, 1);
        give(engine, &client, 0, "egg", 1);
        talk_to(&mut client, nid);
        let talk = converse(engine, &mut client, &[], 80);
        assert!(talk.said("Have you forgotten the ingredients list"), "{:?}", talk.texts);
        assert_eq!(var(engine, &client, "hundred_dwarf_quest"), 40);
        assert_eq!(total(engine, &client, "egg"), 1);
    });
}

#[test]
fn rohak_refuses_the_recipe_before_the_ales() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = by_the_dwarf(engine, "rfd1_refuse", 20, 1);
        talk_to(&mut client, nid);
        let talk = converse(engine, &mut client, &[], 40);
        assert!(talk.said("I would never give away me special rock cake recipe"), "{:?}", talk.texts);
        assert_eq!(var(engine, &client, "hundred_dwarf_quest"), 20);
    });
}
