//! Recipe for Disaster: Freeing Pirate Pete (quest 164), the end of it: the
//! cooked fishcake used on Pirate Pete finishes the quest.
//!
//! Sources: rs-majula-spec 647/quests/recipe_for_disaster_sub_3.toml (the
//! quest's varpbit 1895, values 10 and 110, from cache quest 164's
//! masterquestvarpbit); the wiki's quest page and transcript give the rewards
//! (1000 xp each in Cooking, Crafting, Fishing and Smithing).

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::names::{BACKPACK, com};
use rs_test::runner;
use rs_test::server;
use rs_test::talk::converse;
use rs_ver::TypeId;

/// Pirate Pete's loc (`hundred_pirate_base`), map l29_83 tile 6,11.
const PETE: (u16, u16) = (1862, 5323);
const COOKING: usize = 7;
const CRAFTING: usize = 12;
const FISHING: usize = 10;
const SMITHING: usize = 13;

fn varpbit_named(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let bit = engine.cache.varpbits.get_by_debugname(name).unwrap();
    let value = engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(bit.basevar)
        .as_int() as u32;
    let width = u32::from(bit.end_bit - bit.start_bit) + 1;
    ((value >> bit.start_bit) & ((1u64 << width) - 1) as u32) as i32
}

fn set_varpbit(engine: &mut Engine, client: &HarnessClient, name: &str, value: u32) {
    let bit = engine.cache.varpbits.get_by_debugname(name).unwrap();
    let (basevar, start) = (bit.basevar, u32::from(bit.start_bit));
    let width = u32::from(bit.end_bit - bit.start_bit) + 1;
    let mask = (((1u64 << width) - 1) as u32) << start;
    let player = engine.harness_player_mut(client.pid).unwrap();
    let old = player.vars.get(basevar).as_int() as u32;
    player.vars.set(
        basevar,
        VarValue::Int(((old & !mask) | (value << start)) as i32),
    );
}

fn obj(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .objs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no obj {name}"))
        .id
}

fn login(engine: &mut Engine, name: &str, stage: u32) -> HarnessClient {
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    engine.cycle();
    set_varpbit(engine, &client, "hundred_pirate_quest_var", stage);
    engine.harness_telejump(client.pid, PETE.0 + 1, 0, PETE.1);
    engine.cycle();
    engine.cycle();
    client.packets();
    client
}

/// The cooked fishcake (slot 0) used on Pete, then the tick wait.
fn feed_pete(engine: &mut Engine, client: &mut HarnessClient) {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let cake = obj(engine, "hundred_pirate_fishcake");
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(0, cake, 1);
    let pete = engine
        .cache
        .locs
        .get_by_debugname("hundred_pirate_base")
        .unwrap()
        .id;
    client.op_loc_t(PETE.0, PETE.1, pete, BACKPACK, 0, cake);
    for _ in 0..10 {
        engine.cycle();
        client.packets();
    }
}

fn xp(engine: &Engine, client: &HarnessClient, stat: usize) -> i32 {
    engine.harness_player(client.pid).unwrap().stats.xp[stat] as i32
}

/// With the cook's recipe learnt (stage 60) the fishcake frees Pete: the
/// quest is complete (110).
#[test]
fn fishcake_on_pete_completes_the_quest() {
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "rfd_pete_done", 60);
        feed_pete(engine, &mut client);
        assert_eq!(
            varpbit_named(engine, &client, "hundred_pirate_quest_var"),
            110
        );
    });
}

/// The reward is 1000 xp each in Cooking, Crafting, Fishing and Smithing.
#[test]
fn completion_pays_a_thousand_xp_in_four_skills() {
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "rfd_pete_xp", 60);
        let before: Vec<i32> = [COOKING, CRAFTING, FISHING, SMITHING]
            .iter()
            .map(|&s| xp(engine, &client, s))
            .collect();
        feed_pete(engine, &mut client);
        for (i, s) in [COOKING, CRAFTING, FISHING, SMITHING].iter().enumerate() {
            // The engine counts xp in tenths.
            assert_eq!(xp(engine, &client, *s) - before[i], 10_000, "skill {s}");
        }
    });
}

/// A player who has not started the quest is not freed by the fishcake.
#[test]
fn fishcake_before_the_quest_does_nothing() {
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "rfd_pete_early", 0);
        feed_pete(engine, &mut client);
        assert_eq!(
            varpbit_named(engine, &client, "hundred_pirate_quest_var"),
            0
        );
    });
}

fn qp(engine: &Engine, client: &HarnessClient) -> i32 {
    let v = engine.cache.varps.get_by_debugname("qp").unwrap().id;
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int()
}

/// Inspecting Pete at the start (0) has Aris explain the fishcakes and starts
/// the quest (10).
#[test]
fn inspecting_pete_starts_the_quest() {
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "rfd_pete_start", 0);
        let pete = engine
            .cache
            .locs
            .get_by_debugname("hundred_pirate_base")
            .unwrap()
            .id;
        client.op_loc(1, PETE.0, PETE.1, pete);
        converse(engine, &mut client, &[], 80);
        assert_eq!(
            varpbit_named(engine, &client, "hundred_pirate_quest_var"),
            10
        );
    });
}

/// Finishing the quest pays its one quest point.
#[test]
fn completion_pays_one_quest_point() {
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "rfd_pete_qp", 60);
        let before = qp(engine, &client);
        feed_pete(engine, &mut client);
        assert_eq!(qp(engine, &client) - before, 1);
    });
}

/// The quest list's row 164 (View) opens the quest's journal, started and
/// complete.
#[test]
fn the_quest_list_row_opens_the_journal() {
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "rfd_pete_journal", 110);
        client.if_button(1, com("questlist_v4:quests"), 164, rs_ver::TypeId::NULL);
        let mut texts = Vec::new();
        for _ in 0..3 {
            engine.cycle();
            texts.extend(server::settexts(&client.packets()));
        }
        let all: String = texts.iter().map(|(_, t)| t.as_str()).collect::<Vec<_>>().join(" ");
        assert!(all.contains("Recipe for Disaster: Freeing Pirate Pete"), "{all:?}");
        assert!(all.contains("QUEST COMPLETE"), "{all:?}");
    });
}
