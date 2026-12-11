//! The third batch of Lumbridge and Draynor Tasks (`tasks/scripts/task_lumbridge.rs2`): Grinding My
//! Gears (68), Tinkle the Ivories (70), Ring My Bell (74), Come In Here and Say That (87), Made to
//! Order (114) and Gods, Give Me Strength (355). All are free players' tasks.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::names::{BACKPACK, com};
use rs_test::runner;
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

fn login(engine: &mut Engine, name: &str, x: u16, level: u8, z: u16) -> HarnessClient {
    engine.harness_reset();
    let mut client = engine
        .harness_login_returning_at(name, x, z)
        .expect("login");
    for _ in 0..10 {
        engine.cycle();
    }
    engine.harness_telejump(client.pid, x, level, z);
    for _ in 0..3 {
        engine.cycle();
    }
    client.packets();
    client
}

fn tick_said(engine: &mut Engine, client: &mut HarnessClient, n: usize) -> Vec<String> {
    let mut said = Vec::new();
    for _ in 0..n {
        engine.cycle();
        said.extend(
            HarnessClient::game_messages(&client.packets())
                .into_iter()
                .map(|(_, t)| t),
        );
    }
    said
}

fn completed(said: &[String], task: &str) -> bool {
    rs_test::talk::completed(said, task)
}

fn obj_id(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .objs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no obj {name}"))
        .id
}

fn give(engine: &mut Engine, client: &HarnessClient, items: &[(&str, u16)]) {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let ids: Vec<_> = items.iter().map(|&(n, c)| (obj_id(engine, n), c)).collect();
    let backpack = engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap();
    for (slot, (id, count)) in ids.into_iter().enumerate() {
        backpack.set(slot as u16, id, count as u32);
    }
}

fn set_var(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let id = engine.cache.varps.get_by_debugname(name).unwrap().id;
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(id.g2(), VarValue::Int(value));
}

// Grinding My Gears (68): the Lumbridge mill's hopper controls (2718 at 3166,3305), the top floor.
fn operate_hopper(engine: &mut Engine, name: &str, grain: bool) -> Vec<String> {
    let mut client = login(engine, name, 3165, 2, 3307);
    if grain {
        give(engine, &client, &[("grain", 1)]);
        let id = obj_id(engine, "grain");
        client.op_loc_t(3166, 3307, TypeId::from_int(36881), BACKPACK, 0, id);
        tick_said(engine, &mut client, 6);
    }
    client.op_loc(1, 3166, 3305, TypeId::from_int(2718));
    tick_said(engine, &mut client, 8)
}

#[test]
fn operating_the_hopper_with_grain_completes_grinding_my_gears() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let said = operate_hopper(engine, "t3_mill", true);
        assert!(completed(&said, "Grinding My Gears"), "{said:?}");
    });
}

#[test]
fn operating_an_empty_hopper_completes_nothing() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let said = operate_hopper(engine, "t3_mill_empty", false);
        assert!(!completed(&said, "Grinding My Gears"), "{said:?}");
    });
}

// Tinkle the Ivories (70): the church organ (36978 at 3243,3214).
#[test]
fn playing_the_church_organ_completes_tinkle_the_ivories() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "t3_organ", 3244, 0, 3213);
        client.send(ClientProt::MapBuildComplete, &[]);
        client.op_loc(1, 3243, 3214, TypeId::new(36978));
        let mut said = Vec::new();
        for _ in 0..120 {
            client.send(ClientProt::NoTimeout, &[]);
            engine.cycle();
            let packets = client.packets();
            if rs_test::server::of(
                &packets,
                rs_protocol::network::game::server_prot::ServerProt::RebuildRegion,
            )
            .next()
            .is_some()
            {
                client.send(ClientProt::MapBuildComplete, &[]);
            }
            said.extend(
                HarnessClient::game_messages(&packets)
                    .into_iter()
                    .map(|(_, t)| t),
            );
        }
        assert!(completed(&said, "Tinkle the Ivories"), "{said:?}");
    });
}

// Ring My Bell (74): bell_36976, level 2 at 3243,3206.
#[test]
fn ringing_the_church_bell_completes_ring_my_bell() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "t3_bell", 3243, 2, 3207);
        client.op_loc(1, 3243, 3206, TypeId::from_int(36976));
        let said = tick_said(engine, &mut client, 10);
        assert!(completed(&said, "Ring My Bell"), "{said:?}");
    });
}

// Come In Here and Say That (87): atlum_railing_modelled (37668), top of the Wizards' Tower.
#[test]
fn taunting_through_the_demon_cage_completes_come_in_here_and_say_that() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "t3_cage", 3110, 2, 3160);
        client.op_loc(1, 3110, 3159, TypeId::from_int(37668));
        let said = tick_said(engine, &mut client, 10);
        assert!(completed(&said, "Come In Here and Say That"), "{said:?}");
    });
}

// Made to Order (114): a holy symbol cast at the Lumbridge furnace (45310 at 3226,3256).
const CRAFTING: usize = 12;

fn cast_symbol(
    engine: &mut Engine,
    name: &str,
    mould: &str,
    button: &str,
    move_to: Option<(u16, u16)>,
) -> Vec<String> {
    let mut client = login(engine, name, 3226, 0, 3255);
    give(engine, &client, &[("silver_bar", 1), (mould, 1)]);
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.stats.levels[CRAFTING] = 50;
    player.stats.base_levels[CRAFTING] = 50;
    player.stats.xp[CRAFTING] = 1_000_000;
    let bar = obj_id(engine, "silver_bar");
    client.op_loc_t(3226, 3256, TypeId::from_int(45310), BACKPACK, 0, bar);
    tick_said(engine, &mut client, 6);
    if let Some((x, z)) = move_to {
        engine.harness_telejump(client.pid, x, 0, z);
        tick_said(engine, &mut client, 2);
    }
    client.if_button(1, com(button), 0xFFFF, TypeId::NULL);
    tick_said(engine, &mut client, 10)
}

#[test]
fn casting_a_holy_symbol_at_the_lumbridge_furnace_completes_made_to_order() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let said = cast_symbol(
            engine,
            "t3_holy",
            "holy_symbol_mould",
            "crafting_silver_casting:com_16",
            None,
        );
        assert!(completed(&said, "Made to Order"), "{said:?}");
    });
}

#[test]
fn casting_a_holy_symbol_away_from_the_furnace_completes_nothing() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let said = cast_symbol(
            engine,
            "t3_holy_far",
            "holy_symbol_mould",
            "crafting_silver_casting:com_16",
            Some((3274, 3186)),
        );
        assert!(said.iter().any(|m| m.starts_with("You make")), "{said:?}");
        assert!(!completed(&said, "Made to Order"), "{said:?}");
    });
}

#[test]
fn casting_an_unholy_symbol_at_the_lumbridge_furnace_completes_nothing() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let said = cast_symbol(
            engine,
            "t3_unholy",
            "unholy_symbol_mould",
            "crafting_silver_casting:com_23",
            None,
        );
        assert!(said.iter().any(|m| m.starts_with("You make")), "{said:?}");
        assert!(!completed(&said, "Made to Order"), "{said:?}");
    });
}

// Gods, Give Me Strength (355): praying at the church altar (36972 at 3243,3206) with Mystic Might on
// (activated_prayers bit 23).
fn pray(engine: &mut Engine, name: &str, mystic: bool, altar: (u16, u16, i32)) -> Vec<String> {
    let mut client = login(engine, name, altar.0, 0, altar.1 + 1);
    if mystic {
        set_var(engine, &client, "activated_prayers", 1 << 23);
    }
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.stats.base_levels[5] = 20;
    player.stats.levels[5] = 3;
    client.op_loc(1, altar.0, altar.1, TypeId::from_int(altar.2));
    tick_said(engine, &mut client, 10)
}

#[test]
fn praying_at_the_church_altar_with_mystic_might_completes_gods_give_me_strength() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let said = pray(engine, "t3_pray", true, (3243, 3206, 36972));
        assert!(completed(&said, "Gods, Give Me Strength"), "{said:?}");
    });
}

#[test]
fn praying_at_the_church_altar_without_mystic_might_completes_nothing() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let said = pray(engine, "t3_pray_off", false, (3243, 3206, 36972));
        assert!(said.iter().any(|m| m.contains("recharge")), "{said:?}");
        assert!(!completed(&said, "Gods, Give Me Strength"), "{said:?}");
    });
}
