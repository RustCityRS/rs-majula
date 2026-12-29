//! Herb patches: rake, compost, plant, disease and picking, on the Falador farm.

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
const RANARR: i32 = 32;

static TURN: Mutex<()> = Mutex::new(());

const FARMING: usize = 19;

/// (loc, a tile of it, the tile to stand on, the varp holding its varbit).
type Patch = (&'static str, (u16, u16), (u16, u16), &'static str);

const HERBS: Patch = (
    "farming_herb_patch_1",
    (3058, 3311),
    (3057, 3311),
    "farming_varp_14",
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

/// A player beside `at`, holding `objs` from slot 0, the patch there at `value`.
fn farmer(
    engine: &mut Engine,
    name: &str,
    level: u8,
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
    player.stats.base_levels[FARMING] = level;
    player.stats.levels[FARMING] = level;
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

fn case(body: impl FnOnce(&mut Engine) + Send + 'static) {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(move |engine| {
        let errors = counters::get(&COUNTERS.script_errors);
        body(engine);
        assert_eq!(counters::get(&COUNTERS.script_errors), errors);
    });
}

fn xp(engine: &Engine, client: &HarnessClient) -> i32 {
    engine.harness_player(client.pid).unwrap().stats.xp[FARMING]
}

/// Runs `ticks` ticks and returns what the game said.
fn run(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) -> Vec<String> {
    let mut said = Vec::new();
    for _ in 0..ticks {
        // A silent client is logged out after 100 ticks.
        client.send(ClientProt::NoTimeout, &[]);
        engine.tick();
        said.extend(
            HarnessClient::game_messages(&client.packets())
                .into_iter()
                .map(|(_, text)| text),
        );
    }
    said
}

fn op(engine: &mut Engine, client: &mut HarnessClient, op: u8, ticks: usize) -> Vec<String> {
    let id = loc(engine, HERBS.0);
    client.op_loc(op, HERBS.1.0, HERBS.1.1, id);
    run(engine, client, ticks)
}

fn use_on(engine: &mut Engine, client: &mut HarnessClient, item: &str) -> Vec<String> {
    let id = loc(engine, HERBS.0);
    let item = obj(engine, item);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let items = &engine.harness_player(client.pid).unwrap().invs[&inv];
    let slot = (0..28)
        .find(|&slot| items.get(slot).is_some_and(|i| i.obj == item))
        .expect("the item is held");
    client.op_loc_t(HERBS.1.0, HERBS.1.1, id, BACKPACK, slot, item);
    run(engine, client, 12)
}

/// Twenty-minute herb cycles go by, and the patch is looked at again.
fn grow(engine: &mut Engine, client: &mut HarnessClient, cycles: i32) -> Vec<String> {
    let now = var(engine, client, "farming_growth_cycle");
    set_var(engine, client, "farming_growth_cycle", now - 4 * cycles);
    op(engine, client, 2, 6)
}

fn said(messages: &[String], line: &str) -> bool {
    messages.iter().any(|m| m == line)
}

#[test]
fn a_herb_patch_is_raked_treated_planted_and_picked_empty() {
    case(|engine| {
        let mut client = farmer(
            engine,
            "herbgrower",
            50,
            HERBS,
            0,
            &[
                ("rake", 1),
                ("bucket_supercompost", 1),
                ("ranarr_seed", 1),
                ("dibber", 1),
                ("spade", 1),
            ],
        );
        op(engine, &mut client, 1, 30);
        assert_eq!(patch(engine, &client, HERBS), WEEDED);
        assert_eq!(held(engine, &client, "weeds"), 3);
        assert_eq!(xp(engine, &client), 120);
        let messages = op(engine, &mut client, 2, 6);
        assert!(said(
            &messages,
            "This is a herb patch. The soil has not been treated. The patch is empty and weeded."
        ));
        let messages = use_on(engine, &mut client, "bucket_supercompost");
        assert!(said(
            &messages,
            "You treat the herb patch with supercompost."
        ));
        assert_eq!(held(engine, &client, "bucket_empty"), 1);
        assert_eq!(xp(engine, &client), 380);
        let messages = use_on(engine, &mut client, "ranarr_seed");
        assert!(said(
            &messages,
            "You plant a ranarr seed in the herb patch."
        ));
        assert_eq!(patch(engine, &client, HERBS), RANARR);
        assert_eq!(held(engine, &client, "ranarr_seed"), 0);
        assert_eq!(xp(engine, &client), 650);
        // Raking and picking leave a young plant alone.
        set_var(engine, &client, HERBS.3, RANARR + 1);
        use_on(engine, &mut client, "rake");
        op(engine, &mut client, 1, 8);
        assert_eq!(patch(engine, &client, HERBS), RANARR + 1);
        // The last stage cannot be diseased.
        set_var(engine, &client, HERBS.3, RANARR + 3);
        grow(engine, &mut client, 1);
        assert_eq!(patch(engine, &client, HERBS), RANARR + 4);
        let messages = op(engine, &mut client, 1, 90);
        assert!(said(&messages, "You begin to harvest the herb patch."));
        assert!(said(&messages, "The herb patch is now empty."));
        let herbs = held(engine, &client, "unidentified_ranarr");
        assert!(herbs >= 5, "picked {herbs}");
        assert_eq!(xp(engine, &client), 650 + 305 * herbs);
        assert_eq!(patch(engine, &client, HERBS), WEEDED);
    });
}

#[test]
fn a_herb_patch_grows_on_the_twenty_minute_cycle() {
    case(|engine| {
        let mut client = farmer(engine, "herbclock", 50, HERBS, RANARR + 3, &[]);
        let now = var(engine, &client, "farming_growth_cycle");
        // Three five-minute cycles may or may not cross a twenty-minute one;
        // four always cross exactly one.
        set_var(engine, &client, "farming_growth_cycle", now - 4);
        op(engine, &mut client, 2, 6);
        assert_eq!(patch(engine, &client, HERBS), RANARR + 4);
        // A grown herb stands.
        grow(engine, &mut client, 10);
        assert_eq!(patch(engine, &client, HERBS), RANARR + 4);
    });
}

#[test]
fn a_diseased_herb_is_cured_or_dies_and_is_cleared() {
    case(|engine| {
        // Ranarr's second stage, diseased.
        let diseased = 128 + 3 * 4 + 1;
        let mut client = farmer(
            engine,
            "herbdoctor",
            50,
            HERBS,
            diseased,
            &[("plant_cure", 1), ("spade", 1)],
        );
        use_on(engine, &mut client, "plant_cure");
        assert_eq!(patch(engine, &client, HERBS), RANARR + 2);
        assert_eq!(held(engine, &client, "vial_empty"), 1);
        set_var(engine, &client, HERBS.3, diseased);
        grow(engine, &mut client, 1);
        assert_eq!(patch(engine, &client, HERBS), 171);
        let messages = op(engine, &mut client, 1, 8);
        assert!(said(&messages, "You start digging the farming patch..."));
        assert!(said(
            &messages,
            "You have successfully cleared this patch for new crops."
        ));
        assert_eq!(patch(engine, &client, HERBS), WEEDED);
    });
}

#[test]
fn the_odd_herbs_use_their_own_blocks_and_gates() {
    case(|engine| {
        let mut client = farmer(
            engine,
            "herbodd",
            50,
            HERBS,
            WEEDED,
            &[
                ("wergali_seed", 1),
                ("lore_spirit_weed_seed", 1),
                ("village_rare_tuber", 1),
                ("avantoe_seed", 1),
                ("snapdragon_seed", 1),
                ("dibber", 1),
            ],
        );
        for (seed, value) in [
            ("wergali_seed", 60),
            ("lore_spirit_weed_seed", 204),
            ("avantoe_seed", 53),
        ] {
            set_var(engine, &client, HERBS.3, WEEDED);
            use_on(engine, &mut client, seed);
            assert_eq!(patch(engine, &client, HERBS), value, "{seed}");
        }
        // Snapdragon needs 62.
        set_var(engine, &client, HERBS.3, WEEDED);
        use_on(engine, &mut client, "snapdragon_seed");
        assert_eq!(patch(engine, &client, HERBS), WEEDED);
        // Goutweed needs Eadgar's Ruse.
        use_on(engine, &mut client, "village_rare_tuber");
        assert_eq!(patch(engine, &client, HERBS), WEEDED);
        set_var(engine, &client, "eadgar_quest", 110);
        use_on(engine, &mut client, "village_rare_tuber");
        assert_eq!(patch(engine, &client, HERBS), 192);
    });
}
