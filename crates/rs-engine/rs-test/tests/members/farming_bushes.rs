//! Bush patches on the Champions' Guild farm: rake, compost, plant, check
//! health, pick, regrow, prune, clear and pay the gardener.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::counters::{self, COUNTERS};
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::names::BACKPACK;
use rs_test::runner;
use rs_ver::TypeId;
use std::sync::Mutex;

/// The patch varbit's values (all.loc multiloc).
const WEEDED: i32 = 3;
const SEEDLING: i32 = 5;
const PICKED: i32 = 10;
const FULL: i32 = 14;
const UNCHECKED: i32 = 250;
const DISEASED: i32 = 70;
const DEAD: i32 = 134;

static TURN: Mutex<()> = Mutex::new(());

const FARMING: usize = 19;

/// (loc, a tile of it, the tile to stand on, the varp holding its varbit).
type Patch = (&'static str, (u16, u16), (u16, u16), &'static str);

const BUSH: Patch = (
    "farming_bush_patch_1",
    (3181, 3357),
    (3180, 3357),
    "farming_varp_8",
);
const GARDENER: (u16, u16) = (3181, 3359);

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

/// The five-minute cycle of date_minutes now.
fn cycle_now() -> i32 {
    let since = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap();
    (since.as_secs() / 300) as i32
}

/// The patch's value: the low byte of its varp (its varbit, bits 0-7).
fn patch(engine: &Engine, client: &HarnessClient, at: Patch) -> i32 {
    var(engine, client, at.3) & 0xff
}

/// A player beside the bush patch, holding `objs` from slot 0, the patch at `value`.
fn farmer(engine: &mut Engine, name: &str, value: i32, objs: &[(&str, u16)]) -> HarnessClient {
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    engine.tick();
    engine.harness_telejump(client.pid, BUSH.2.0, 0, BUSH.2.1);
    engine.tick();
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let ids: Vec<(TypeId, u16)> = objs.iter().map(|(n, c)| (obj(engine, n), *c)).collect();
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.stats.base_levels[FARMING] = 50;
    player.stats.levels[FARMING] = 50;
    player.stats.xp[FARMING] = 1_013_330;
    for (slot, (id, count)) in ids.into_iter().enumerate() {
        player
            .invs
            .get_mut(&inv)
            .unwrap()
            .set(slot as u16, id, count.into());
    }
    set_var(engine, &client, "farming_growth_cycle", cycle_now());
    set_var(engine, &client, BUSH.3, value);
    client.packets();
    client
}

/// Five-minute cycles go by, and the patch is looked at again.
fn grow(engine: &mut Engine, client: &mut HarnessClient, cycles: i32) {
    let now = var(engine, client, "farming_growth_cycle");
    set_var(engine, client, "farming_growth_cycle", now - cycles);
    op(engine, client, 2, BUSH, 6);
}

fn xp(engine: &Engine, client: &HarnessClient) -> i32 {
    engine.harness_player(client.pid).unwrap().stats.xp[FARMING]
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
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let items = &engine.harness_player(client.pid).unwrap().invs[&inv];
    let slot = (0..28)
        .find(|&slot| items.get(slot).is_some_and(|i| i.obj == item))
        .expect("the item is held");
    client.op_loc_t(at.1.0, at.1.1, id, BACKPACK, slot, item);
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
fn a_redberry_is_planted_grown_checked_and_picked() {
    case(|engine| {
        let mut c = farmer(
            engine,
            "bushgrow",
            0,
            &[("rake", 1), ("bucket_supercompost", 1), ("dibber", 1), ("redberry_bush_seed", 1)],
        );
        op(engine, &mut c, 1, BUSH, 20);
        assert_eq!(patch(engine, &c, BUSH), WEEDED);
        use_on(engine, &mut c, "bucket_supercompost", BUSH);
        assert_eq!(held(engine, &c, "bucket_empty"), 1);
        let before = xp(engine, &c);
        use_on(engine, &mut c, "redberry_bush_seed", BUSH);
        assert_eq!(patch(engine, &c, BUSH), SEEDLING);
        assert_eq!(held(engine, &c, "redberry_bush_seed"), 0);
        assert_eq!(xp(engine, &c) - before, 115);
        // Five twenty-minute cycles; a diseased roll repeats none here: paid for.
        set_var(engine, &c, "farming_bush_patches", 1 << 8);
        grow(engine, &mut c, 4 * 5);
        assert_eq!(patch(engine, &c, BUSH), UNCHECKED);
        let before = xp(engine, &c);
        op(engine, &mut c, 1, BUSH, 6);
        assert_eq!(patch(engine, &c, BUSH), FULL);
        assert_eq!(xp(engine, &c) - before, 640);
        let before = xp(engine, &c);
        op(engine, &mut c, 1, BUSH, 20);
        assert_eq!(patch(engine, &c, BUSH), PICKED);
        assert_eq!(held(engine, &c, "redberries"), 4);
        assert_eq!(xp(engine, &c) - before, 4 * 45);
        // STAND-IN timing: a berry each five-minute cycle.
        grow(engine, &mut c, 2);
        assert_eq!(patch(engine, &c, BUSH), PICKED + 2);
        grow(engine, &mut c, 20);
        assert_eq!(patch(engine, &c, BUSH), FULL);
    });
}

#[test]
fn a_diseased_bush_is_pruned_or_dies_and_is_cleared() {
    case(|engine| {
        let mut c = farmer(
            engine,
            "bushsick",
            DISEASED + 1,
            &[("secateurs", 1), ("spade", 1)],
        );
        use_on(engine, &mut c, "secateurs", BUSH);
        assert_eq!(patch(engine, &c, BUSH), SEEDLING + 2);
        set_var(engine, &c, BUSH.3, DISEASED + 1);
        grow(engine, &mut c, 4);
        assert_eq!(patch(engine, &c, BUSH), DEAD + 1);
        op(engine, &mut c, 1, BUSH, 8);
        assert_eq!(patch(engine, &c, BUSH), WEEDED);
        // A picked bush is dug up with the spade.
        set_var(engine, &c, BUSH.3, PICKED);
        use_on(engine, &mut c, "spade", BUSH);
        assert_eq!(patch(engine, &c, BUSH), WEEDED);
    });
}

#[test]
fn the_gardener_is_paid_in_sacks_of_cabbages() {
    case(|engine| {
        let mut c = farmer(
            engine,
            "bushpay",
            SEEDLING,
            &[
                ("sack_cabbage_10", 1),
                ("sack_cabbage_10", 1),
                ("sack_cabbage_10", 1),
                ("sack_cabbage_10", 1),
            ],
        );
        let id = engine
            .cache
            .npcs
            .get_by_debugname("farming_gardener_bush_1")
            .unwrap()
            .id;
        let nid = engine
            .npc_list
            .npcs
            .iter()
            .flatten()
            .find(|n| n.npc.uid.id() == id)
            .map(|n| n.npc.uid.nid())
            .expect("the bush gardener is spawned");
        engine.harness_telejump(c.pid, GARDENER.0, 0, GARDENER.1);
        engine.tick();
        c.op_npc(3, nid);
        run(engine, &mut c, 15);
        assert_eq!(held(engine, &c, "sack_cabbage_10"), 0);
        assert_eq!(var(engine, &c, "farming_bush_patches"), 1 << 8);
    });
}
