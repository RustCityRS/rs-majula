//! The special patches: Bittercap mushroom, belladonna, cactus and evil turnip.
//! The player ops each patch on 2011's map as the client does.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::counters::{self, COUNTERS};
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::names::BACKPACK;
use rs_test::{life, runner};
use rs_ver::TypeId;
use std::sync::Mutex;

/// The patch varbit's values (all.loc multiloc).
const WEEDED: i32 = 3;
const POTATO: i32 = 6;
const WATERED: i32 = 64;
const DISEASED: i32 = 128;
const DEAD: i32 = 192;

static TURN: Mutex<()> = Mutex::new(());

const FARMING: usize = 19;

/// (loc, a tile of it, the tile to stand on, the varp holding its varbit).
type Patch = (&'static str, (u16, u16), (u16, u16), &'static str);

const MUSHROOM: Patch = (
    "farming_mushroom_patch",
    (3451, 3472),
    (3450, 3472),
    "farming_varp_11",
);
const BELLADONNA: Patch = (
    "farming_belladonna_patch",
    (3086, 3354),
    (3085, 3354),
    "farming_varp_11",
);
const CACTUS: Patch = (
    "farming_cactus_patch",
    (3315, 3202),
    (3314, 3202),
    "farming_varp_11",
);
const TURNIP: Patch = (
    "lore_turnip",
    (3086, 3367),
    (3085, 3367),
    "lore_general_var_1",
);

/// Where the patch's varbit starts in its varp, and how wide it is (all.varpbit).
fn bits(at: Patch) -> (i32, i32) {
    match at.0 {
        "farming_mushroom_patch" => (8, 0x3f),
        "farming_belladonna_patch" => (16, 0x3f),
        "farming_cactus_patch" => (0, 0x3f),
        _ => (7, 0xf),
    }
}

fn patch(engine: &Engine, client: &HarnessClient, at: Patch) -> i32 {
    let (shift, mask) = bits(at);
    (var(engine, client, at.3) >> shift) & mask
}

fn set_patch(engine: &mut Engine, client: &HarnessClient, at: Patch, value: i32) {
    let (shift, mask) = bits(at);
    let rest = var(engine, client, at.3) & !(mask << shift);
    set_var(engine, client, at.3, rest | (value << shift));
}

fn obj(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .objs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no obj {name}"))
        .id
}

fn loc(engine: &Engine, name: &str) -> TypeId {
    *engine
        .cache
        .locs
        .debugnames
        .get(name)
        .unwrap_or_else(|| panic!("no loc {name}"))
}

fn varp(engine: &Engine, name: &str) -> TypeId {
    *engine
        .cache
        .varps
        .debugnames
        .get(name)
        .unwrap_or_else(|| panic!("no varp {name}"))
}

fn var(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let v = varp(engine, name);
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int()
}

fn set_var(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let v = varp(engine, name);
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(value));
}

/// The five-minute growth cycle it is now. The login script reads the clock of the world's
/// loading, which can lie a cycle or more back, so the tests' clock is set to this; near the
/// cycle's end it waits for the next one, so none ends inside a step.
fn growth_cycle() -> i32 {
    let now = || {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs()
    };
    let left = 300 - now() % 300;
    if left < 30 {
        std::thread::sleep(std::time::Duration::from_secs(left + 1));
    }
    (now() / 300) as i32
}

/// A player beside `at`, holding `objs` from slot 0, the patch there at `value`.
fn farmer(
    engine: &mut Engine,
    name: &str,
    at: Patch,
    value: i32,
    objs: &[(&str, u16)],
) -> HarnessClient {
    let cycle = growth_cycle();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    engine.tick();
    engine.harness_telejump(client.pid, at.2.0, 0, at.2.1);
    engine.tick();
    set_var(engine, &client, "farming_growth_cycle", cycle);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let ids: Vec<(TypeId, u16)> = objs.iter().map(|(n, c)| (obj(engine, n), *c)).collect();
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.stats.base_levels[FARMING] = 50;
    player.stats.levels[FARMING] = 50;
    for (slot, (id, count)) in ids.into_iter().enumerate() {
        player
            .invs
            .get_mut(&inv)
            .unwrap()
            .set(slot as u16, id, count.into());
    }
    if !at.3.is_empty() {
        set_var(engine, &client, at.3, value);
    }
    client.packets();
    client
}

/// A player beside `at`, holding `objs` from slot 0, the patch there at `value`.
fn farmer(
    engine: &mut Engine,
    name: &str,
    at: Patch,
    value: i32,
    objs: &[(&str, u16)],
) -> HarnessClient {
    let cycle = growth_cycle();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    engine.tick();
    engine.harness_telejump(client.pid, at.2.0, 0, at.2.1);
    engine.tick();
    set_var(engine, &client, "farming_growth_cycle", cycle);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let ids: Vec<(TypeId, u16)> = objs.iter().map(|(n, c)| (obj(engine, n), *c)).collect();
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.stats.base_levels[FARMING] = 50;
    player.stats.levels[FARMING] = 50;
    for (slot, (id, count)) in ids.into_iter().enumerate() {
        player
            .invs
            .get_mut(&inv)
            .unwrap()
            .set(slot as u16, id, count.into());
    }
    set_patch(engine, &client, at, value);
    client.packets();
    client
}

/// `cycles` five-minute cycles go by, and the patch is looked at again.
fn grow(engine: &mut Engine, client: &mut HarnessClient, at: Patch, cycles: i32) {
    let now = growth_cycle();
    set_var(engine, client, "farming_growth_cycle", now - cycles);
    op(engine, client, 2, at, 6);
}

fn xp(engine: &Engine, client: &HarnessClient) -> i32 {
    engine.harness_player(client.pid).unwrap().stats.xp[FARMING] as i32
}

fn held(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let id = obj(engine, name);
    let player = engine.harness_player(client.pid).unwrap();
    let items = player.invs.get(&inv).unwrap();
    (0..28)
        .filter_map(|slot| items.get(slot))
        .filter(|item| item.obj == id)
        .map(|item| item.num as i32)
        .sum()
}

/// Runs `ticks` ticks and returns the packets sent.
fn run(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) -> Vec<(u16, Vec<u8>)> {
    let mut sent = Vec::new();
    for _ in 0..ticks {
        // A silent client is logged out after 100 ticks.
        client.send(ClientProt::NoTimeout, &[]);
        engine.tick();
        sent.extend(client.packets());
    }
    sent
}

fn op(engine: &mut Engine, client: &mut HarnessClient, op: u8, at: Patch, ticks: usize) {
    let id = loc(engine, at.0);
    client.op_loc(op, at.1.0, at.1.1, id);
    run(engine, client, ticks);
}

fn use_on(engine: &mut Engine, client: &mut HarnessClient, item: &str, at: Patch) {
    let id = loc(engine, at.0);
    let item = obj(engine, item);
    client.op_loc_t(at.1.0, at.1.1, id, BACKPACK, 0, item);
    run(engine, client, 12);
}

fn case(body: impl FnOnce(&mut Engine) + Send + 'static) {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(move |engine| {
        let errors = counters::get(&COUNTERS.script_errors);
        body(engine);
        assert_eq!(counters::get(&COUNTERS.script_errors), errors);
    });
}

#[test]
fn a_mushroom_patch_is_raked_planted_and_picked_bare() {
    case(|engine| {
        let mut client = farmer(
            engine,
            "shroomer",
            MUSHROOM,
            0,
            &[("rake", 1), ("dibber", 1), ("mushroom_seed", 1)],
        );
        op(engine, &mut client, 1, MUSHROOM, 20);
        assert_eq!(patch(engine, &client, MUSHROOM), 3);
        assert_eq!(held(engine, &client, "weeds"), 3);
        let seed = obj(engine, "mushroom_seed");
        let id = loc(engine, MUSHROOM.0);
        let before = xp(engine, &client);
        client.op_loc_t(MUSHROOM.1.0, MUSHROOM.1.1, id, BACKPACK, 2, seed);
        run(engine, &mut client, 8);
        assert_eq!(patch(engine, &client, MUSHROOM), 4);
        assert_eq!(held(engine, &client, "mushroom_seed"), 0);
        assert_eq!(xp(engine, &client) - before, 615);

        let mut client = farmer(engine, "picker", MUSHROOM, 9, &[("spade", 1)]);
        grow(engine, &mut client, MUSHROOM, 8);
        assert_eq!(patch(engine, &client, MUSHROOM), 10);
        let before = xp(engine, &client);
        op(engine, &mut client, 1, MUSHROOM, 40);
        assert_eq!(held(engine, &client, "bittercap_mushroom"), 6);
        assert_eq!(patch(engine, &client, MUSHROOM), 3);
        assert_eq!(xp(engine, &client) - before, 6 * 577);
    });
}

#[test]
fn a_diseased_mushroom_is_cured_or_dies_and_is_cleared() {
    case(|engine| {
        let mut client = farmer(engine, "curer", MUSHROOM, 16, &[("plant_cure", 1)]);
        use_on(engine, &mut client, "plant_cure", MUSHROOM);
        assert_eq!(patch(engine, &client, MUSHROOM), 5);
        assert_eq!(held(engine, &client, "vial_empty"), 1);

        let mut client = farmer(engine, "neglect", MUSHROOM, 16, &[("spade", 1)]);
        grow(engine, &mut client, MUSHROOM, 8);
        assert_eq!(patch(engine, &client, MUSHROOM), 21);
        op(engine, &mut client, 1, MUSHROOM, 10);
        assert_eq!(patch(engine, &client, MUSHROOM), 3);
    });
}

#[test]
fn a_cactus_is_checked_picked_and_grows_new_spines() {
    case(|engine| {
        let mut client = farmer(engine, "cactus", CACTUS, 14, &[]);
        grow(engine, &mut client, CACTUS, 16);
        assert_eq!(patch(engine, &client, CACTUS), 31);
        let before = xp(engine, &client);
        op(engine, &mut client, 1, CACTUS, 6);
        assert_eq!(patch(engine, &client, CACTUS), 18);
        assert_eq!(xp(engine, &client) - before, 3740);
        let before = xp(engine, &client);
        op(engine, &mut client, 1, CACTUS, 30);
        assert_eq!(patch(engine, &client, CACTUS), 15);
        assert_eq!(held(engine, &client, "cactus_spine"), 3);
        assert_eq!(xp(engine, &client) - before, 3 * 250);
        grow(engine, &mut client, CACTUS, 4);
        assert_eq!(patch(engine, &client, CACTUS), 16);
    });
}

#[test]
fn belladonna_poisons_bare_hands_and_is_picked_in_gloves() {
    case(|engine| {
        let mut client = farmer(engine, "nightshade", BELLADONNA, 7, &[]);
        grow(engine, &mut client, BELLADONNA, 16);
        assert_eq!(patch(engine, &client, BELLADONNA), 8);
        life::set(engine.harness_player_mut(client.pid).unwrap(), 500);
        let before = life::get(engine, client.pid);
        op(engine, &mut client, 1, BELLADONNA, 6);
        assert_eq!(before - life::get(engine, client.pid), 20);
        assert_eq!(patch(engine, &client, BELLADONNA), 8);
        assert_eq!(held(engine, &client, "nightshade"), 0);

        let worn = engine.cache.invs.get_by_debugname("worn").unwrap().id;
        let gloves = obj(engine, "leather_gloves");
        let player = engine.harness_player_mut(client.pid).unwrap();
        player.invs.get_mut(&worn).unwrap().set(9, gloves, 1);
        let before = xp(engine, &client);
        op(engine, &mut client, 1, BELLADONNA, 8);
        assert_eq!(held(engine, &client, "nightshade"), 1);
        assert_eq!(patch(engine, &client, BELLADONNA), 3);
        assert_eq!(xp(engine, &client) - before, 5120);
    });
}

#[test]
fn an_evil_turnip_is_planted_grows_and_is_picked() {
    case(|engine| {
        let mut client = farmer(
            engine,
            "turnip",
            TURNIP,
            3,
            &[("lore_evil_turnip_seed", 1), ("dibber", 1)],
        );
        use_on(engine, &mut client, "lore_evil_turnip_seed", TURNIP);
        assert_eq!(patch(engine, &client, TURNIP), 4);
        grow(engine, &mut client, TURNIP, 1);
        assert_eq!(patch(engine, &client, TURNIP), 5);
        op(engine, &mut client, 1, TURNIP, 8);
        assert_eq!(held(engine, &client, "lore_evil_turnip_3"), 1);
        assert_eq!(patch(engine, &client, TURNIP), 3);
    });
}
