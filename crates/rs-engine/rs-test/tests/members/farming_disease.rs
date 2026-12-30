//! Watering, disease, plant cure, dead crops and paying a gardener, on 2011's
//! Falador farm. The player ops the patch and Elstan as the client does.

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
const POTATO: i32 = 6;
const WATERED: i32 = 64;
const DISEASED: i32 = 128;
const DEAD: i32 = 192;

static TURN: Mutex<()> = Mutex::new(());

const FARMING: usize = 19;

/// (loc, a tile of it, the tile to stand on, the varp holding its varbit).
type Patch = (&'static str, (u16, u16), (u16, u16), &'static str);

const ALLOTMENT: Patch = (
    "farming_veg_patch_1",
    (3050, 3307),
    (3049, 3307),
    "farming_varp_3",
);
const FLOWERS: Patch = (
    "farming_flower_patch_1",
    (3054, 3307),
    (3053, 3307),
    "farming_varp_7",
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

/// The patch's value: the low byte of its varp (its varbit, bits 0-7).
fn patch(engine: &Engine, client: &HarnessClient, at: Patch) -> i32 {
    var(engine, client, at.3) & 0xff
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

/// Ten-minute growth cycles go by, and the patch is looked at again.
fn grow(engine: &mut Engine, client: &mut HarnessClient, at: Patch, cycles: i32) {
    let now = growth_cycle();
    set_var(engine, client, "farming_growth_cycle", now - 2 * cycles);
    op(engine, client, 2, at, 6);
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

/// OPNPC`op` on Elstan; returns the interface texts shown.
fn pay_elstan(engine: &mut Engine, client: &mut HarnessClient, op: u8) -> Vec<String> {
    let id = engine.cache.npcs.get_by_debugname("elstan").unwrap().id;
    let nid = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == id)
        .map(|n| n.npc.uid.nid())
        .expect("Elstan is spawned");
    client.op_npc(op, nid);
    let sent = run(engine, client, 15);
    server::settexts(&sent)
        .into_iter()
        .map(|t| format!("{t:?}"))
        .collect()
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
fn a_watering_can_fills_at_a_sink() {
    case(|engine| {
        let sink: Patch = ("farm_sink", (3021, 3287), (3021, 3286), "");
        let mut client = farmer(engine, "filler", sink, 0, &[("watering_can_0", 1)]);
        use_on(engine, &mut client, "watering_can_0", sink);
        assert_eq!(held(engine, &client, "watering_can_8"), 1);
        assert_eq!(held(engine, &client, "watering_can_0"), 0);
    });
}

#[test]
fn a_watered_crop_grows_and_does_not_disease() {
    case(|engine| {
        let mut client = farmer(
            engine,
            "waterer",
            ALLOTMENT,
            POTATO,
            &[("watering_can_8", 1)],
        );
        use_on(engine, &mut client, "watering_can_8", ALLOTMENT);
        assert_eq!(patch(engine, &client, ALLOTMENT), POTATO + WATERED);
        assert_eq!(held(engine, &client, "watering_can_7"), 1);
        grow(engine, &mut client, ALLOTMENT, 1);
        assert_eq!(patch(engine, &client, ALLOTMENT), POTATO + 1);
        for _ in 0..60 {
            set_var(engine, &client, ALLOTMENT.3, POTATO + WATERED);
            grow(engine, &mut client, ALLOTMENT, 1);
            assert_eq!(patch(engine, &client, ALLOTMENT), POTATO + 1);
        }
    });
}

#[test]
fn flowers_can_be_watered() {
    case(|engine| {
        let mut client = farmer(engine, "florist", FLOWERS, 8, &[("watering_can_1", 1)]);
        use_on(engine, &mut client, "watering_can_1", FLOWERS);
        assert_eq!(patch(engine, &client, FLOWERS), 8 + WATERED);
        assert_eq!(held(engine, &client, "watering_can_0"), 1);
    });
}

#[test]
fn an_untreated_crop_can_disease_and_plant_cure_restores_it() {
    case(|engine| {
        let mut client = farmer(engine, "curer", ALLOTMENT, POTATO, &[("plant_cure", 1)]);
        let mut sick = false;
        for _ in 0..500 {
            set_var(engine, &client, ALLOTMENT.3, POTATO);
            grow(engine, &mut client, ALLOTMENT, 1);
            if patch(engine, &client, ALLOTMENT) == POTATO + 1 + DISEASED {
                sick = true;
                break;
            }
            assert_eq!(patch(engine, &client, ALLOTMENT), POTATO + 1);
        }
        assert!(sick, "no crop diseased in 500 cycles");
        use_on(engine, &mut client, "plant_cure", ALLOTMENT);
        assert_eq!(patch(engine, &client, ALLOTMENT), POTATO + 1);
        assert_eq!(held(engine, &client, "vial_empty"), 1);
    });
}

#[test]
fn an_untreated_disease_kills_and_a_spade_clears() {
    case(|engine| {
        let mut client = farmer(
            engine,
            "sexton",
            ALLOTMENT,
            POTATO + 1 + DISEASED,
            &[("spade", 1)],
        );
        grow(engine, &mut client, ALLOTMENT, 1);
        assert_eq!(patch(engine, &client, ALLOTMENT), POTATO + 1 + DEAD);
        grow(engine, &mut client, ALLOTMENT, 5);
        assert_eq!(patch(engine, &client, ALLOTMENT), POTATO + 1 + DEAD);
        op(engine, &mut client, 1, ALLOTMENT, 12);
        assert_eq!(patch(engine, &client, ALLOTMENT), WEEDED);
    });
}

#[test]
fn a_dead_flower_is_cleared() {
    case(|engine| {
        let mut client = farmer(engine, "mourner", FLOWERS, 9 + DEAD, &[("spade", 1)]);
        use_on(engine, &mut client, "spade", FLOWERS);
        assert_eq!(patch(engine, &client, FLOWERS), WEEDED);
    });
}

#[test]
fn elstan_is_paid_and_the_crop_stays_healthy() {
    case(|engine| {
        let mut client = farmer(
            engine,
            "payer",
            ALLOTMENT,
            POTATO,
            &[("cert_bucket_compost", 5)],
        );
        let said = pay_elstan(engine, &mut client, 3);
        assert_eq!(held(engine, &client, "cert_bucket_compost"), 3);
        // The chat box wraps the line over two components.
        let said = said.join(" ");
        assert!(said.contains("That'll do nicely, Sir."), "{said}");
        assert!(said.contains("it grows for you."), "{said}");
        // Already paid: nothing more is taken.
        pay_elstan(engine, &mut client, 3);
        assert_eq!(held(engine, &client, "cert_bucket_compost"), 3);
        // Elstan walks about: from beside him the way back can take longer than `grow` waits.
        engine.harness_telejump(client.pid, ALLOTMENT.2.0, 0, ALLOTMENT.2.1);
        run(engine, &mut client, 1);
        for _ in 0..150 {
            set_var(engine, &client, ALLOTMENT.3, POTATO);
            grow(engine, &mut client, ALLOTMENT, 1);
            assert_eq!(patch(engine, &client, ALLOTMENT), POTATO + 1);
        }
    });
}

#[test]
fn elstan_takes_nothing_for_an_empty_patch() {
    case(|engine| {
        let mut client = farmer(
            engine,
            "fallow",
            ALLOTMENT,
            WEEDED,
            &[("cert_bucket_compost", 2)],
        );
        pay_elstan(engine, &mut client, 3);
        assert_eq!(held(engine, &client, "cert_bucket_compost"), 2);
    });
}
