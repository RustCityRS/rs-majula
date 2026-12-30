//! 2011's two one-off trees, the Lumberjack clothing and the rowed firework.
//!
//! - The pine in the fairy realm and the dead tree of l45_153 are cache 786's own locs, each with
//!   a chop option, and give logs as a normal tree does.
//! - Lumberjack top, legs, hat and boots add 0.8, 0.6, 0.4 and 0.2% to Woodcutting xp, 2.5% for
//!   all four (2011 wiki, Lumberjack clothing, rev 541227, 2011-05-19).
//! - The rowed firework is lit with a tinderbox, can be picked up before it goes off, and goes off
//!   as a level up does (2011 wiki, Firework, 2011-05-20).

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_protocol::network::game::client::opobj1::OpObj1;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::names::BACKPACK;
use rs_test::runner;
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const WOODCUTTING: usize = 8;
const HAT: u16 = 0;
const WEAPON: u16 = 3;
const TORSO: u16 = 4;
const LEGS: u16 = 7;
const FEET: u16 = 10;

/// The first pine of l47_70 and the first dead tree of l45_153.
const PINE: (&str, u16, u16) = ("fairy2_pine_tree_large", 3023, 4519);
const DEAD: (&str, u16, u16) = ("di2_deadtree1", 2890, 9829);
/// Open ground south of Lumbridge castle's gate.
const OPEN: (u16, u16) = (3233, 3218);

const SET: [(u16, &str); 4] = [
    (HAT, "ramble_lumberjack_hat"),
    (TORSO, "ramble_lumberjack_top"),
    (LEGS, "ramble_lumberjack_legs"),
    (FEET, "ramble_lumberjack_boots"),
];

fn obj(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .objs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no obj {name}"))
        .id
}

fn loc(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .locs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no loc {name}"))
        .id
}

fn loc_at(engine: &Engine, name: &str, x: u16, z: u16) -> bool {
    let id = loc(engine, name);
    engine
        .zones
        .zone(x, 0, z)
        .and_then(|zone| zone.get_loc(x, z, id))
        .is_some()
}

fn login(engine: &mut Engine, name: &str, at: (u16, u16)) -> HarnessClient {
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    engine.tick();
    engine.harness_telejump(client.pid, at.0, 0, at.1);
    engine.tick();
    client.packets();
    client
}

fn put(engine: &mut Engine, client: &HarnessClient, inv: &str, slot: u16, name: &str) {
    let item = obj(engine, name);
    let inv = engine.cache.invs.get_by_debugname(inv).unwrap().id;
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.invs.get_mut(&inv).unwrap().set(slot, item, 1);
}

fn held(engine: &Engine, client: &HarnessClient, name: &str) -> u32 {
    let item = obj(engine, name);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let backpack = engine
        .harness_player(client.pid)
        .and_then(|p| p.invs.get(&inv))
        .expect("a backpack");
    (0..28)
        .filter_map(|slot| backpack.get(slot))
        .filter(|o| o.obj == item)
        .map(|o| o.num)
        .sum()
}

/// Chops `tree` with a bronze hatchet, wearing `worn`, until a log is got: the xp paid for it in
/// tenths, and whether `stump` then stands there.
fn chop(
    engine: &mut Engine,
    tree: (&str, u16, u16),
    stump: &str,
    worn: &[(u16, &str)],
) -> (i32, bool) {
    let (name, x, z) = tree;
    let beside = (1..=2u16)
        .flat_map(|d| [(x - d, z), (x, z - d), (x + d, z), (x, z + d)])
        .find(|&(bx, bz)| !rsmod::is_flagged(bx, bz, 0, 0x100 | 0x200000))
        .expect("a tile beside the tree");
    let mut client = login(engine, "chopper", beside);
    assert!(loc_at(engine, name, x, z), "{name} stands at {x},{z}");
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.stats.levels[WOODCUTTING] = 99;
    player.stats.base_levels[WOODCUTTING] = 99;
    put(engine, &client, "worn", WEAPON, "bronze_axe");
    for (slot, piece) in worn {
        put(engine, &client, "worn", *slot, piece);
    }
    put(engine, &client, "inv", 0, "bronze_axe");
    let before = engine.harness_player(client.pid).unwrap().stats.xp[WOODCUTTING];
    let id = loc(engine, name);
    client.op_loc(1, x, z, id);
    for _ in 0..90 {
        engine.tick();
        client.send(ClientProt::NoTimeout, &[]);
        client.packets();
        if held(engine, &client, "logs") > 0 {
            let xp = engine.harness_player(client.pid).unwrap().stats.xp[WOODCUTTING] - before;
            return (xp, loc_at(engine, stump, x, z));
        }
    }
    panic!("no log from {name}");
}

#[test]
fn the_fairy_pine_and_the_dead_tree_give_logs_and_fall() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        assert_eq!(
            chop(engine, PINE, "fairy2_pine_tree_stump", &[]),
            (250, true)
        );
        assert_eq!(chop(engine, DEAD, "deadtree2_stump", &[]), (250, true));
    });
}

#[test]
fn lumberjack_clothing_adds_woodcutting_xp() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        // The whole set: 25.0 xp and 2.5% more, in tenths. The top alone: 0.8%.
        assert_eq!(chop(engine, DEAD, "deadtree2_stump", &SET).0, 256);
        assert_eq!(chop(engine, DEAD, "deadtree2_stump", &SET[1..2]).0, 252);
    });
}

/// Ticks `n` times.
fn wait(engine: &mut Engine, client: &mut HarnessClient, n: usize) {
    for _ in 0..n {
        engine.tick();
        client.packets();
    }
}

fn lying(engine: &Engine, name: &str) -> bool {
    let item = obj(engine, "rowed_firework");
    let mine = Some(rs_util::base37::to_userhash(name));
    engine
        .zones
        .zone(OPEN.0, 0, OPEN.1)
        .is_some_and(|zone| zone.get_obj(OPEN.0, OPEN.1, item, mine).is_some())
}

/// A player on the open tile with a firework in slot 0 and, if `tinderbox`, one in slot 1.
fn holder(engine: &mut Engine, name: &str, tinderbox: bool) -> HarnessClient {
    let client = login(engine, name, OPEN);
    put(engine, &client, "inv", 0, "rowed_firework");
    if tinderbox {
        put(engine, &client, "inv", 1, "tinderbox");
    }
    engine.tick();
    client
}

#[test]
fn a_rowed_firework_needs_a_tinderbox_and_goes_off_on_the_ground() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let firework = obj(engine, "rowed_firework");

        let mut client = holder(engine, "no_box", false);
        client.if_button(3, BACKPACK, 0, firework);
        wait(engine, &mut client, 2);
        assert_eq!(held(engine, &client, "rowed_firework"), 1, "kept");
        assert!(!lying(engine, "no_box"));

        let mut client = holder(engine, "lighter_a", true);
        client.if_button(3, BACKPACK, 0, firework);
        wait(engine, &mut client, 2);
        assert_eq!(held(engine, &client, "rowed_firework"), 0, "set down");
        assert!(lying(engine, "lighter_a"), "on the ground, lit");
        wait(engine, &mut client, 8);
        assert!(!lying(engine, "lighter_a"), "gone off");
        assert_eq!(held(engine, &client, "rowed_firework"), 0);
    });
}

#[test]
fn a_lit_rowed_firework_can_be_picked_up_and_lights_from_the_ground_too() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let firework = obj(engine, "rowed_firework");
        let mut client = holder(engine, "lighter_b", true);
        client.if_button(3, BACKPACK, 0, firework);
        wait(engine, &mut client, 1);
        client.op_obj(3, OPEN.0, OPEN.1, firework);
        wait(engine, &mut client, 10);
        assert_eq!(
            held(engine, &client, "rowed_firework"),
            1,
            "picked up in time"
        );

        put(engine, &client, "inv", 0, "rowed_firework");
        engine.tick();
        client.if_button(8, BACKPACK, 0, firework); // Drop
        wait(engine, &mut client, 2);
        assert!(lying(engine, "lighter_b"), "dropped");
        client.send_msg(&OpObj1 {
            x: OPEN.0,
            z: OPEN.1,
            obj: firework,
            ctrl: false,
        }); // Light, where it lies
        wait(engine, &mut client, 10);
        assert!(
            !lying(engine, "lighter_b"),
            "lit from the ground and gone off"
        );
        assert_eq!(held(engine, &client, "rowed_firework"), 0);
    });
}
