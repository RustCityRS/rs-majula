//! Flower patches, the protection flowers give the allotments beside them, and
//! the scarecrow, on 2011's Falador farm.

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
const POTATO: i32 = 6;
const WATERED: i32 = 64;
const SCARECROW: i32 = 36;
const DISEASED: i32 = 128;
const DEAD: i32 = 192;
const MARIGOLD: i32 = 12;
const ROSEMARY: i32 = 17;
const SWEETCORN: i32 = 34;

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

/// The five-minute cycle of date_minutes now; near its end it waits for the next one, so none
/// ends inside a step.
fn cycle_now() -> i32 {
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

/// The patch's value: the low byte of its varp (its varbit, bits 0-7).
fn patch(engine: &Engine, client: &HarnessClient, at: Patch) -> i32 {
    var(engine, client, at.3) & 0xff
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
    // The login's own look may carry the loaded world's older date: start the
    // growth clock at this five-minute cycle, so nothing grows until a test says.
    set_var(engine, &client, "farming_growth_cycle", cycle_now());
    if !at.3.is_empty() {
        set_var(engine, &client, at.3, value);
    }
    client.packets();
    client
}

/// Ten-minute growth cycles go by, and the patch is looked at again.
fn grow(engine: &mut Engine, client: &mut HarnessClient, at: Patch, cycles: i32) {
    let now = cycle_now();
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

/// Five-minute cycles go by, and the flower patch is looked at again.
fn tick_flowers(engine: &mut Engine, client: &mut HarnessClient, cycles: i32) {
    let now = cycle_now();
    set_var(engine, client, "farming_growth_cycle", now - cycles);
    op(engine, client, 2, FLOWERS, 6);
}

/// Uses the item in `from` slot on the item in `to` slot.
fn combine(engine: &mut Engine, client: &mut HarnessClient, from: (u16, &str), to: (u16, &str)) {
    let (a, b) = (obj(engine, from.1), obj(engine, to.1));
    client.if_button_t(BACKPACK, from.0, a, BACKPACK, to.0, b);
    run(engine, client, 4);
}

/// Whether a crop at `crop` catches disease within 150 cycles beside the
/// flower patch at `flowers`.
fn catches_disease(engine: &mut Engine, name: &str, crop: i32, flowers: i32) -> bool {
    let mut client = farmer(engine, name, ALLOTMENT, crop, &[]);
    set_var(engine, &client, FLOWERS.3, flowers);
    for _ in 0..150 {
        set_var(engine, &client, ALLOTMENT.3, crop);
        grow(engine, &mut client, ALLOTMENT, 1);
        if patch(engine, &client, ALLOTMENT) == crop + 1 + DISEASED {
            return true;
        }
    }
    false
}

#[test]
fn a_limpwurt_seed_is_planted_grows_and_is_picked() {
    case(|engine| {
        let mut client = farmer(
            engine,
            "grower",
            FLOWERS,
            WEEDED,
            &[("limpwurt_seed", 2), ("dibber", 1)],
        );
        use_on(engine, &mut client, "limpwurt_seed", FLOWERS);
        assert_eq!(patch(engine, &client, FLOWERS), 28);
        assert_eq!(held(engine, &client, "limpwurt_seed"), 1);
        // Watered, so the last stage cannot be diseased.
        set_var(engine, &client, FLOWERS.3, 31 + WATERED);
        tick_flowers(engine, &mut client, 1);
        assert_eq!(patch(engine, &client, FLOWERS), 32);
        op(engine, &mut client, 1, FLOWERS, 8);
        assert_eq!(held(engine, &client, "limpwurt_root"), 3);
        assert_eq!(patch(engine, &client, FLOWERS), WEEDED);
    });
}

#[test]
fn a_white_lily_takes_four_twenty_minute_cycles() {
    case(|engine| {
        let mut client = farmer(engine, "lily", FLOWERS, 37, &[]);
        tick_flowers(engine, &mut client, 16);
        assert_eq!(patch(engine, &client, FLOWERS), 41);
        op(engine, &mut client, 1, FLOWERS, 8);
        assert_eq!(held(engine, &client, "atfal_lily_if"), 1);
        assert_eq!(patch(engine, &client, FLOWERS), WEEDED);
    });
}

#[test]
fn a_flower_can_disease_die_and_be_cured() {
    case(|engine| {
        let mut client = farmer(engine, "wilter", FLOWERS, 8, &[("plant_cure", 1)]);
        let mut sick = false;
        for _ in 0..500 {
            set_var(engine, &client, FLOWERS.3, 8);
            tick_flowers(engine, &mut client, 1);
            if patch(engine, &client, FLOWERS) == 9 + DISEASED {
                sick = true;
                break;
            }
            assert_eq!(patch(engine, &client, FLOWERS), 9);
        }
        assert!(sick, "no flower diseased in 500 cycles");
        tick_flowers(engine, &mut client, 1);
        assert_eq!(patch(engine, &client, FLOWERS), 9 + DEAD);
        set_var(engine, &client, FLOWERS.3, 9 + DISEASED);
        use_on(engine, &mut client, "plant_cure", FLOWERS);
        assert_eq!(patch(engine, &client, FLOWERS), 9);
    });
}

#[test]
fn a_flower_patch_takes_compost_once() {
    case(|engine| {
        let mut client = farmer(
            engine,
            "mulcher",
            FLOWERS,
            WEEDED,
            &[("bucket_supercompost", 1), ("bucket_compost", 1)],
        );
        use_on(engine, &mut client, "bucket_supercompost", FLOWERS);
        use_on(engine, &mut client, "bucket_compost", FLOWERS);
        assert_eq!(held(engine, &client, "bucket_empty"), 1);
        assert_eq!(held(engine, &client, "bucket_compost"), 1);
    });
}

#[test]
fn marigolds_and_scarecrows_protect_their_own_crops() {
    case(|engine| {
        assert!(!catches_disease(engine, "potatoes", POTATO, MARIGOLD));
        assert!(!catches_disease(engine, "corn", SWEETCORN, SCARECROW));
        // Weeds round a scarecrow change nothing.
        assert!(!catches_disease(engine, "weedy", SWEETCORN, SCARECROW - 3));
        assert!(!catches_disease(engine, "lilies", POTATO, 41));
        assert!(catches_disease(engine, "unguarded", POTATO, ROSEMARY));
        assert!(catches_disease(engine, "bare", SWEETCORN, MARIGOLD));
    });
}

#[test]
fn a_scarecrow_is_made_from_a_hay_sack() {
    case(|engine| {
        let mut client = farmer(
            engine,
            "strawman",
            FLOWERS,
            WEEDED,
            &[("bronze_spear", 1), ("scarecrow_torso", 1), ("watermelon", 1)],
        );
        combine(engine, &mut client, (0, "bronze_spear"), (1, "scarecrow_torso"));
        assert_eq!(held(engine, &client, "scarecrow_torso_spear"), 1);
        assert_eq!(held(engine, &client, "bronze_spear"), 0);
        let spear = (0..28)
            .find(|&slot| {
                let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
                let id = obj(engine, "scarecrow_torso_spear");
                engine.harness_player(client.pid).unwrap().invs[&inv]
                    .get(slot)
                    .is_some_and(|i| i.obj == id)
            })
            .unwrap();
        combine(
            engine,
            &mut client,
            (2, "watermelon"),
            (spear, "scarecrow_torso_spear"),
        );
        assert_eq!(held(engine, &client, "scarecrow_complete"), 1);
    });
}

#[test]
fn a_haystack_fills_a_sack() {
    case(|engine| {
        // A hay bale south of Falador (l47_51.jm2, 0 6 32).
        let (x, z, id) = (3014, 3296, loc(engine, "hay_bale"));
        let stack: Patch = ("hay_bale", (x, z), (x, z - 1), "");
        let mut client = farmer(engine, "stuffer", stack, 0, &[("sack_empty", 1)]);
        let sack = obj(engine, "sack_empty");
        client.op_loc_t(x, z, id, BACKPACK, 0, sack);
        run(engine, &mut client, 20);
        assert_eq!(held(engine, &client, "scarecrow_torso"), 1);
        assert_eq!(held(engine, &client, "sack_empty"), 0);
    });
}

#[test]
fn a_scarecrow_is_placed_raked_round_and_taken_back() {
    case(|engine| {
        let mut client = farmer(
            engine,
            "placer",
            FLOWERS,
            WEEDED,
            &[("scarecrow_complete", 1), ("rake", 1), ("spade", 1)],
        );
        use_on(engine, &mut client, "scarecrow_complete", FLOWERS);
        assert_eq!(patch(engine, &client, FLOWERS), SCARECROW);
        assert_eq!(held(engine, &client, "scarecrow_complete"), 0);
        tick_flowers(engine, &mut client, 5);
        assert_eq!(patch(engine, &client, FLOWERS), SCARECROW - 3);
        for _ in 0..3 {
            use_on(engine, &mut client, "rake", FLOWERS);
        }
        assert_eq!(patch(engine, &client, FLOWERS), SCARECROW);
        use_on(engine, &mut client, "spade", FLOWERS);
        assert_eq!(patch(engine, &client, FLOWERS), WEEDED);
        assert_eq!(held(engine, &client, "scarecrow_complete"), 1);
    });
}
