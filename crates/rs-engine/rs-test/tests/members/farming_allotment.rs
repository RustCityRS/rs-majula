//! Compost, plant, grow, harvest and clear an allotment, on 2011's Falador farm
//! (`farming_veg_patch_1`). The player ops the patch as the client does.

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

static TURN: Mutex<()> = Mutex::new(());

const FARMING: usize = 19;

/// (loc, a tile of it, the tile to stand on, the varp holding its varbit).
const ALLOTMENT: (&str, (u16, u16), (u16, u16), &str) = (
    "farming_veg_patch_1",
    (3050, 3307),
    (3049, 3307),
    "farming_varp_3",
);
const FLOWERS: (&str, (u16, u16), (u16, u16), &str) = (
    "farming_flower_patch_1",
    (3054, 3307),
    (3053, 3307),
    "farming_varp_7",
);

type Patch = (&'static str, (u16, u16), (u16, u16), &'static str);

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

/// The patch's value: the low byte of its varp (its varbit, bits 0-7).
fn patch(engine: &Engine, client: &HarnessClient, at: Patch) -> i32 {
    var(engine, client, at.3) & 0xff
}

/// The five-minute growth cycle it is now. The login script reads the clock of the world's
/// loading, which can lie a cycle or more back, so a farmer's clock is set to this; near the
/// cycle's end it waits for the next one, so none ends inside a test.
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

/// A player beside `at` with `level` Farming, holding `objs` from slot 0, the
/// patch there raked.
fn farmer(
    engine: &mut Engine,
    name: &str,
    at: Patch,
    level: u16,
    objs: &[(&str, u16)],
) -> HarnessClient {
    let cycle = growth_cycle();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    engine.tick();
    engine.harness_telejump(client.pid, at.2.0, 0, at.2.1);
    engine.tick();
    let clock = varp(engine, "farming_growth_cycle");
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(clock.g2(), VarValue::Int(cycle));
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let patches = varp(engine, at.3);
    let ids: Vec<(TypeId, u16)> = objs.iter().map(|(n, c)| (obj(engine, n), *c)).collect();
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.stats.base_levels[FARMING] = level;
    player.stats.levels[FARMING] = level;
    player.vars.set(patches.g2(), VarValue::Int(WEEDED));
    for (slot, (id, count)) in ids.into_iter().enumerate() {
        player
            .invs
            .get_mut(&inv)
            .unwrap()
            .set(slot as u16, id, count.into());
    }
    client.packets();
    client
}

/// Ten-minute growth cycles go by, and the patch is looked at again. The gardener watches it (bit
/// 16 and up of farming_veg_compost, one a patch), so it never falls ill: farming_disease.rs has
/// that.
fn grow(engine: &mut Engine, client: &mut HarnessClient, at: Patch, cycles: i32) {
    let paid = varp(engine, "farming_veg_compost");
    let watched = var(engine, client, "farming_veg_compost") | 0xff << 16;
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(paid.g2(), VarValue::Int(watched));
    let clock = varp(engine, "farming_growth_cycle");
    let now = var(engine, client, "farming_growth_cycle");
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(clock.g2(), VarValue::Int(now - 2 * cycles));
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

fn xp(engine: &Engine, client: &HarnessClient) -> i32 {
    engine.harness_player(client.pid).unwrap().stats.xp[FARMING]
}

/// Runs `ticks` ticks and returns what the game said.
fn run(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) -> Vec<String> {
    let mut said = Vec::new();
    for tick in 0..ticks {
        // A long harvest outlasts the idle logout.
        if tick % 10 == 0 {
            client.send(ClientProt::NoTimeout, &[]);
        }
        let clock = engine.clock;
        if let Some(player) = engine.harness_player_mut(client.pid) {
            player.last_active = clock;
        }
        engine.tick();
        said.extend(
            HarnessClient::game_messages(&client.packets())
                .into_iter()
                .map(|(_, m)| m),
        );
    }
    said
}

fn op(
    engine: &mut Engine,
    client: &mut HarnessClient,
    op: u8,
    at: Patch,
    ticks: usize,
) -> Vec<String> {
    let id = loc(engine, at.0);
    client.op_loc(op, at.1.0, at.1.1, id);
    run(engine, client, ticks)
}

fn use_on(
    engine: &mut Engine,
    client: &mut HarnessClient,
    item: &str,
    slot: u16,
    at: Patch,
) -> Vec<String> {
    let id = loc(engine, at.0);
    let item = obj(engine, item);
    client.op_loc_t(at.1.0, at.1.1, id, BACKPACK, slot, item);
    run(engine, client, 12)
}

fn case(body: impl FnOnce(&mut Engine) + Send + 'static) {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(move |engine| {
        let errors = counters::get(&COUNTERS.script_errors);
        body(engine);
        assert_eq!(counters::get(&COUNTERS.script_errors), errors);
    });
}

/// (seed, Farming level, what is held).
type Kit = (&'static str, u16, &'static [(&'static str, u16)]);

const POTATOES: [(&str, u16); 2] = [("potato_seed", 3), ("dibber", 1)];

#[test]
fn planting_takes_three_seeds_and_a_dibber() {
    case(|engine| {
        let mut client = farmer(engine, "planter", ALLOTMENT, 1, &POTATOES);
        let before = xp(engine, &client);
        let said = use_on(engine, &mut client, "potato_seed", 0, ALLOTMENT);
        assert_eq!(said, ["You plant 3 potato seeds in the allotment."]);
        assert_eq!(patch(engine, &client, ALLOTMENT), 6);
        assert_eq!(held(engine, &client, "potato_seed"), 0);
        assert_eq!(xp(engine, &client) - before, 80);
    });
}

#[test]
fn no_planting_without_the_level_the_dibber_or_three_seeds() {
    case(|engine| {
        let kits: [Kit; 3] = [
            ("onion_seed", 4, &[("onion_seed", 3), ("dibber", 1)]),
            ("potato_seed", 1, &[("potato_seed", 3)]),
            ("potato_seed", 1, &[("potato_seed", 2), ("dibber", 1)]),
        ];
        for (seed, level, kit) in kits {
            let mut client = farmer(engine, "planter", ALLOTMENT, level, kit);
            use_on(engine, &mut client, seed, 0, ALLOTMENT);
            assert_eq!(patch(engine, &client, ALLOTMENT), WEEDED);
            assert_eq!(held(engine, &client, seed), i32::from(kit[0].1));
        }
        let mut client = farmer(engine, "planter", FLOWERS, 1, &POTATOES);
        use_on(engine, &mut client, "potato_seed", 0, FLOWERS);
        assert_eq!(patch(engine, &client, FLOWERS), WEEDED);
        assert_eq!(held(engine, &client, "potato_seed"), 3);
    });
}

#[test]
fn a_crop_grows_every_ten_minutes_also_while_logged_out() {
    case(|engine| {
        let mut client = farmer(engine, "planter", ALLOTMENT, 1, &POTATOES);
        use_on(engine, &mut client, "potato_seed", 0, ALLOTMENT);
        grow(engine, &mut client, ALLOTMENT, 2);
        assert_eq!(patch(engine, &client, ALLOTMENT), 8);
        let clock = varp(engine, "farming_growth_cycle");
        let now = var(engine, &client, "farming_growth_cycle");
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .vars
            .set(clock.g2(), VarValue::Int(now - 20));
        let mut client = engine
            .harness_relog(client.pid, "planter")
            .expect("relog");
        run(engine, &mut client, 3);
        assert_eq!(patch(engine, &client, ALLOTMENT), 10, "fully grown");
    });
}

#[test]
fn watermelons_take_seven_cycles() {
    case(|engine| {
        let kit = [("watermelon_seed", 3), ("dibber", 1)];
        let mut client = farmer(engine, "planter", ALLOTMENT, 47, &kit);
        use_on(engine, &mut client, "watermelon_seed", 0, ALLOTMENT);
        grow(engine, &mut client, ALLOTMENT, 6);
        assert_eq!(patch(engine, &client, ALLOTMENT), 58);
        grow(engine, &mut client, ALLOTMENT, 1);
        assert_eq!(patch(engine, &client, ALLOTMENT), 60);
    });
}

#[test]
fn compost_is_put_on_a_weeded_patch_once() {
    case(|engine| {
        for (compost, gained, line) in [
            ("bucket_compost", 180, "You treat the allotment with compost."),
            (
                "bucket_supercompost",
                260,
                "You treat the allotment with supercompost.",
            ),
        ] {
            let kit = [(compost, 1), (compost, 1)];
            let mut client = farmer(engine, "composter", ALLOTMENT, 1, &kit);
            let before = xp(engine, &client);
            let said = use_on(engine, &mut client, compost, 0, ALLOTMENT);
            assert_eq!(said, [line]);
            use_on(engine, &mut client, compost, 1, ALLOTMENT);
            assert_eq!(held(engine, &client, "bucket_empty"), 1);
            assert_eq!(held(engine, &client, compost), 1);
            assert_eq!(xp(engine, &client) - before, gained);
        }
    });
}

#[test]
fn harvesting_takes_at_least_three_and_empties_the_patch() {
    case(|engine| {
        let kit = [("potato_seed", 3), ("dibber", 1), ("spade", 1)];
        let mut client = farmer(engine, "picker", ALLOTMENT, 1, &kit);
        use_on(engine, &mut client, "potato_seed", 0, ALLOTMENT);
        grow(engine, &mut client, ALLOTMENT, 4);
        let before = xp(engine, &client);
        let said = op(engine, &mut client, 1, ALLOTMENT, 120);
        let picked = held(engine, &client, "potato");
        assert!(picked >= 3, "{picked}");
        assert_eq!(xp(engine, &client) - before, picked * 95);
        assert_eq!(patch(engine, &client, ALLOTMENT), WEEDED);
        assert_eq!(
            said,
            [
                "You begin to harvest the allotment.",
                "The allotment is now empty."
            ]
        );
    });
}

#[test]
fn harvesting_stops_at_a_full_pack() {
    case(|engine| {
        let mut kit = [("bronze_dagger", 1); 28];
        kit[0] = ("potato_seed", 3);
        kit[1] = ("dibber", 1);
        kit[2] = ("spade", 1);
        let mut client = farmer(engine, "picker", ALLOTMENT, 1, &kit);
        use_on(engine, &mut client, "potato_seed", 0, ALLOTMENT);
        grow(engine, &mut client, ALLOTMENT, 4);
        let said = op(engine, &mut client, 1, ALLOTMENT, 120);
        assert_eq!(held(engine, &client, "potato"), 1, "the seeds' slot");
        assert_eq!(patch(engine, &client, ALLOTMENT), 10);
        assert_eq!(
            said,
            [
                "You begin to harvest the allotment.",
                "You have run out of inventory space."
            ]
        );
    });
}

#[test]
fn a_spade_clears_a_planted_patch() {
    case(|engine| {
        let kit = [("potato_seed", 3), ("dibber", 1), ("spade", 1)];
        let mut client = farmer(engine, "clearer", ALLOTMENT, 1, &kit);
        use_on(engine, &mut client, "potato_seed", 0, ALLOTMENT);
        let said = use_on(engine, &mut client, "spade", 2, ALLOTMENT);
        assert_eq!(
            said,
            [
                "You start digging the farming patch...",
                "You have successfully cleared this patch for new crops."
            ]
        );
        assert_eq!(patch(engine, &client, ALLOTMENT), WEEDED);
    });
}

#[test]
fn inspecting_a_fully_grown_allotment() {
    case(|engine| {
        let mut client = farmer(engine, "planter", ALLOTMENT, 1, &POTATOES);
        use_on(engine, &mut client, "potato_seed", 0, ALLOTMENT);
        grow(engine, &mut client, ALLOTMENT, 4);
        let said = op(engine, &mut client, 2, ALLOTMENT, 6);
        assert_eq!(
            said,
            ["This is an allotment. The soil has not been treated. The patch is fully grown."]
        );
    });
}
