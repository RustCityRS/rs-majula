//! Rake a patch, let the weeds back, inspect it and fill a plant pot, on 2011's
//! Falador farm (square 47_51): the allotment `farming_veg_patch_1` and the
//! flower patch `farming_flower_patch_1`. The player ops the patch as the
//! client does (OPLOC1 rake, OPLOC2 inspect, OPLOCT an item on the patch).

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

/// A player beside `at`, holding `objs` from slot 0.
fn farmer(engine: &mut Engine, name: &str, at: Patch, objs: &[&str]) -> HarnessClient {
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
    for (slot, name) in objs.iter().enumerate() {
        let id = obj(engine, name);
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .invs
            .get_mut(&inv)
            .unwrap()
            .set(slot as u16, id, 1);
    }
    client.packets();
    client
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
    for _ in 0..ticks {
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

#[test]
fn raking_clears_a_patch_for_weeds_and_experience() {
    case(|engine| {
        for at in [ALLOTMENT, FLOWERS] {
            let mut client = farmer(engine, "raker", at, &["rake"]);
            let before = xp(engine, &client);
            op(engine, &mut client, 1, at, 30);
            assert_eq!(patch(engine, &client, at), 3, "{}", at.0);
            assert_eq!(held(engine, &client, "weeds"), 3);
            assert_eq!(xp(engine, &client) - before, 120, "4 xp a weed");
        }
    });
}

#[test]
fn an_item_rake_on_the_patch_rakes_it() {
    case(|engine| {
        let mut client = farmer(engine, "raker", ALLOTMENT, &["rake"]);
        use_on(engine, &mut client, "rake", 0, ALLOTMENT);
        run(engine, &mut client, 20);
        assert_eq!(patch(engine, &client, ALLOTMENT), 3);
    });
}

#[test]
fn no_rake_no_raking() {
    case(|engine| {
        let mut client = farmer(engine, "raker", ALLOTMENT, &[]);
        let before = xp(engine, &client);
        op(engine, &mut client, 1, ALLOTMENT, 12);
        assert_eq!(patch(engine, &client, ALLOTMENT), 0);
        assert_eq!(xp(engine, &client), before);
    });
}

#[test]
fn a_full_pack_still_weeds_the_patch() {
    case(|engine| {
        let mut objs = ["bronze_dagger"; 28];
        objs[0] = "rake";
        let mut client = farmer(engine, "raker", ALLOTMENT, &objs);
        let before = xp(engine, &client);
        op(engine, &mut client, 1, ALLOTMENT, 30);
        assert_eq!(patch(engine, &client, ALLOTMENT), 3);
        assert_eq!(held(engine, &client, "weeds"), 0);
        assert_eq!(xp(engine, &client) - before, 120);
    });
}

#[test]
fn the_weeds_grow_back_one_stage_every_five_minutes() {
    case(|engine| {
        let mut client = farmer(engine, "raker", ALLOTMENT, &["rake"]);
        op(engine, &mut client, 1, ALLOTMENT, 30);
        assert_eq!(patch(engine, &client, ALLOTMENT), 3);
        for (cycles, left) in [(2, 1), (5, 0)] {
            let clock = varp(engine, "farming_growth_cycle");
            let now = var(engine, &client, "farming_growth_cycle");
            engine
                .harness_player_mut(client.pid)
                .unwrap()
                .vars
                .set(clock.g2(), VarValue::Int(now - cycles));
            op(engine, &mut client, 2, ALLOTMENT, 6);
            assert_eq!(patch(engine, &client, ALLOTMENT), left);
        }
    });
}

/// The player's own timer brings them back too, with no op on the patch.
#[test]
fn the_weeds_grow_back_while_the_player_stands_by() {
    case(|engine| {
        let mut client = farmer(engine, "raker", ALLOTMENT, &["rake"]);
        op(engine, &mut client, 1, ALLOTMENT, 30);
        assert_eq!(patch(engine, &client, ALLOTMENT), 3);
        let clock = varp(engine, "farming_growth_cycle");
        let now = var(engine, &client, "farming_growth_cycle");
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .vars
            .set(clock.g2(), VarValue::Int(now - 5));
        for _ in 0..11 {
            client.send(ClientProt::NoTimeout, &[]);
            run(engine, &mut client, 10);
        }
        assert_eq!(patch(engine, &client, ALLOTMENT), 0);
    });
}

#[test]
fn inspecting_a_weeded_allotment() {
    case(|engine| {
        let mut client = farmer(engine, "raker", ALLOTMENT, &["rake"]);
        op(engine, &mut client, 1, ALLOTMENT, 30);
        let said = op(engine, &mut client, 2, ALLOTMENT, 6);
        assert_eq!(
            said,
            [
                "This is an allotment. The soil has not been treated. The patch is empty and weeded."
            ]
        );
    });
}

#[test]
fn a_plant_pot_fills_at_a_weeded_patch_with_a_trowel() {
    case(|engine| {
        let kit = ["plantpot_empty", "gardening_trowel", "rake"];
        let mut client = farmer(engine, "potter", ALLOTMENT, &kit);
        use_on(engine, &mut client, "plantpot_empty", 0, ALLOTMENT);
        assert_eq!(held(engine, &client, "plantpot_compost"), 0, "weeds");
        op(engine, &mut client, 1, ALLOTMENT, 30);
        use_on(engine, &mut client, "plantpot_empty", 0, ALLOTMENT);
        assert_eq!(held(engine, &client, "plantpot_compost"), 1);
        assert_eq!(held(engine, &client, "plantpot_empty"), 0);

        let mut client = farmer(engine, "potter", FLOWERS, &["plantpot_empty", "rake"]);
        op(engine, &mut client, 1, FLOWERS, 30);
        use_on(engine, &mut client, "plantpot_empty", 0, FLOWERS);
        assert_eq!(held(engine, &client, "plantpot_compost"), 0, "no trowel");
    });
}
