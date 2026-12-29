//! Hop patches, on the one north of Lumbridge: rake, compost, plant, grow,
//! water, cure, clear, harvest and pay Vasquen.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::counters::{self, COUNTERS};
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::names::BACKPACK;
use rs_test::{runner, server};
use rs_ver::TypeId;
use std::sync::Mutex;

/// The patch varbit's values (all.loc multiloc).
const WEEDED: i32 = 3;
const HAMMERSTONE: i32 = 4;
const KRANDORIAN_LATE: i32 = 33;
const BARLEY: i32 = 49;
const BARLEY_GROWN: i32 = 53;
const JUTE: i32 = 56;
const WATERED: i32 = 64;
const DISEASED: i32 = 128;
const DEAD: i32 = 192;
/// Patch 3's varbit is bits 16-23 of its varp.
const SHIFT: i32 = 16;

static TURN: Mutex<()> = Mutex::new(());

const FARMING: usize = 19;

/// (loc, a tile of it, the tile to stand on, the varp holding its varbit).
type Patch = (&'static str, (u16, u16), (u16, u16), &'static str);

const HOPS: Patch = (
    "farming_hops_patch_3",
    (3227, 3315),
    (3226, 3315),
    "farming_varp_5",
);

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

/// A player beside `at`, holding `objs` from slot 0, the patch there at `value`.
fn farmer(
    engine: &mut Engine,
    name: &str,
    at: Patch,
    value: i32,
    objs: &[(&str, u16)],
) -> HarnessClient {
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    engine.tick();
    engine.harness_telejump(client.pid, at.2.0, 0, at.2.1);
    engine.tick();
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
        set_var(engine, &client, at.3, value << SHIFT);
    }
    client.packets();
    client
}

/// Ten-minute growth cycles go by, and the patch is looked at again.
fn grow(engine: &mut Engine, client: &mut HarnessClient, at: Patch, cycles: i32) {
    let now = var(engine, client, "farming_growth_cycle");
    set_var(engine, client, "farming_growth_cycle", now - 2 * cycles);
    op(engine, client, 2, at, 8);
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

fn patch(engine: &Engine, client: &HarnessClient, at: Patch) -> i32 {
    (var(engine, client, at.3) >> SHIFT) & 0xff
}

fn put(engine: &mut Engine, client: &HarnessClient, value: i32) {
    set_var(engine, client, HOPS.3, value << SHIFT);
}

#[test]
fn a_hop_patch_is_raked() {
    case(|engine| {
        let mut client = farmer(engine, "hop_raker", HOPS, 0, &[("rake", 1)]);
        op(engine, &mut client, 1, HOPS, 20);
        assert_eq!(patch(engine, &client, HOPS), WEEDED);
        assert_eq!(held(engine, &client, "weeds"), 3);
    });
}

#[test]
fn a_rake_leaves_growing_hops_alone() {
    case(|engine| {
        let mut client = farmer(engine, "hop_keeper", HOPS, KRANDORIAN_LATE, &[("rake", 1)]);
        use_on(engine, &mut client, "rake", HOPS);
        assert_eq!(patch(engine, &client, HOPS), KRANDORIAN_LATE);
    });
}

#[test]
fn barley_is_composted_planted_grown_and_harvested() {
    case(|engine| {
        let mut client = farmer(
            engine,
            "brewer",
            HOPS,
            WEEDED,
            &[
                ("bucket_supercompost", 1),
                ("barley_seed", 4),
                ("dibber", 1),
                ("spade", 1),
            ],
        );
        use_on(engine, &mut client, "bucket_supercompost", HOPS);
        assert_eq!(held(engine, &client, "bucket_empty"), 1);
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        let seed = obj(engine, "barley_seed");
        let id = loc(engine, HOPS.0);
        client.op_loc_t(HOPS.1.0, HOPS.1.1, id, BACKPACK, 1, seed);
        run(engine, &mut client, 12);
        assert_eq!(patch(engine, &client, HOPS), BARLEY);
        assert_eq!(held(engine, &client, "barley_seed"), 0);
        grow(engine, &mut client, HOPS, 1);
        assert_eq!(patch(engine, &client, HOPS) % WATERED, BARLEY + 1);
        put(engine, &client, BARLEY_GROWN - 1);
        grow(engine, &mut client, HOPS, 1);
        assert_eq!(patch(engine, &client, HOPS), BARLEY_GROWN);
        op(engine, &mut client, 1, HOPS, 250);
        assert_eq!(patch(engine, &client, HOPS), WEEDED);
        assert!(held(engine, &client, "barley") >= 3);
        assert!(engine.harness_player(client.pid).unwrap().invs.get(&inv).is_some());
    });
}

#[test]
fn a_seed_over_the_level_stays_in_the_pack() {
    case(|engine| {
        let mut client = farmer(
            engine,
            "greenhorn",
            HOPS,
            WEEDED,
            &[("wildblood_hop_seed", 4), ("dibber", 1)],
        );
        let player = engine.harness_player_mut(client.pid).unwrap();
        player.stats.base_levels[FARMING] = 27;
        player.stats.levels[FARMING] = 27;
        use_on(engine, &mut client, "wildblood_hop_seed", HOPS);
        assert_eq!(patch(engine, &client, HOPS), WEEDED);
        assert_eq!(held(engine, &client, "wildblood_hop_seed"), 4);
    });
}

#[test]
fn jute_takes_three_seeds() {
    case(|engine| {
        let mut client = farmer(
            engine,
            "sacker",
            HOPS,
            WEEDED,
            &[("jute_seed", 3), ("dibber", 1)],
        );
        use_on(engine, &mut client, "jute_seed", HOPS);
        assert_eq!(patch(engine, &client, HOPS), JUTE);
        assert_eq!(held(engine, &client, "jute_seed"), 0);
    });
}

#[test]
fn hops_are_watered_and_grow() {
    case(|engine| {
        let mut client = farmer(
            engine,
            "hop_waterer",
            HOPS,
            HAMMERSTONE,
            &[("watering_can_8", 1)],
        );
        use_on(engine, &mut client, "watering_can_8", HOPS);
        assert_eq!(patch(engine, &client, HOPS), HAMMERSTONE + WATERED);
        assert_eq!(held(engine, &client, "watering_can_7"), 1);
        grow(engine, &mut client, HOPS, 1);
        assert_eq!(patch(engine, &client, HOPS), HAMMERSTONE + 1);
    });
}

#[test]
fn diseased_hops_are_cured_and_dead_hops_cleared() {
    case(|engine| {
        let mut client = farmer(
            engine,
            "hop_doctor",
            HOPS,
            HAMMERSTONE + 1 + DISEASED,
            &[("plant_cure", 1), ("spade", 1)],
        );
        use_on(engine, &mut client, "plant_cure", HOPS);
        assert_eq!(patch(engine, &client, HOPS), HAMMERSTONE + 1);
        put(engine, &client, HAMMERSTONE + 1 + DISEASED);
        grow(engine, &mut client, HOPS, 1);
        assert_eq!(patch(engine, &client, HOPS), HAMMERSTONE + 1 + DEAD);
        op(engine, &mut client, 1, HOPS, 12);
        assert_eq!(patch(engine, &client, HOPS), WEEDED);
    });
}

#[test]
fn vasquen_is_paid_and_the_hops_stay_healthy() {
    case(|engine| {
        let mut client = farmer(
            engine,
            "hop_payer",
            HOPS,
            BARLEY,
            &[("cert_bucket_compost", 5)],
        );
        let id = engine.cache.npcs.get_by_debugname("vasquen").unwrap().id;
        let nid = engine
            .npc_list
            .npcs
            .iter()
            .flatten()
            .find(|n| n.npc.uid.id() == id)
            .map(|n| n.npc.uid.nid())
            .expect("Vasquen is spawned");
        client.op_npc(3, nid);
        run(engine, &mut client, 20);
        assert_eq!(held(engine, &client, "cert_bucket_compost"), 2);
        for _ in 0..150 {
            put(engine, &client, BARLEY);
            grow(engine, &mut client, HOPS, 1);
            assert_eq!(patch(engine, &client, HOPS), BARLEY + 1);
        }
    });
}
