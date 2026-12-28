//! The coal trucks (`areas/area_seers`): use coal on a truck, Remove-coal and Investigate
//! (RuneScape Knowledge Base "Mining: The Coal Trucks", 2009-08-30), the Seers' headband
//! capacities (2011 wiki, Coal Trucks; cache structs 1305-1308) and the elite headband's
//! 200 coal a day to the bank.

#![cfg(since_530)]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::names::BACKPACK;
use rs_test::runner;
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

/// The truck at (2574, 3487) in cache 786's map (maps/l40_54.jm2).
const TRUCK: (u16, u16) = (2574, 3487);

fn id(engine: &Engine, kind: &str, name: &str) -> TypeId {
    let id = match kind {
        "obj" => engine.cache.objs.get_by_debugname(name).map(|t| t.id),
        "loc" => engine.cache.locs.get_by_debugname(name).map(|t| t.id),
        "varp" => engine.cache.varps.get_by_debugname(name).map(|t| t.id),
        _ => unreachable!(),
    };
    id.unwrap_or_else(|| panic!("no {kind} {name}"))
}

fn var(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let v = id(engine, "varp", name);
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int()
}

fn set_var(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let v = id(engine, "varp", name);
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(value));
}

fn give(engine: &mut Engine, client: &HarnessClient, inv: &str, slot: u16, name: &str) {
    let o = id(engine, "obj", name);
    let inv = engine.cache.invs.get_by_debugname(inv).unwrap().id;
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot, o, 1);
}

fn total(engine: &Engine, client: &HarnessClient, inv: &str, name: &str) -> i32 {
    let o = id(engine, "obj", name);
    let inv = engine.cache.invs.get_by_debugname(inv).unwrap().id;
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .map_or(0, |i| i.total(o) as i32)
}

fn messages(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) -> Vec<String> {
    let mut out = Vec::new();
    for _ in 0..ticks {
        engine.tick();
        out.extend(
            HarnessClient::game_messages(&client.packets())
                .into_iter()
                .map(|(_, t)| t),
        );
    }
    out
}

fn beside_truck(engine: &mut Engine, client: &mut HarnessClient) {
    let (x, z) = TRUCK;
    let (sx, sz) = [
        (0i16, -1i16),
        (0, 1),
        (-1, 0),
        (1, 0),
        (0, -2),
        (0, 2),
        (-2, 0),
        (2, 0),
    ]
    .into_iter()
    .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
    .find(|&(x, z)| !rsmod::is_flagged(x, z, 0, 0x100 | 0x200000))
    .expect("a walkable tile beside the truck");
    engine.harness_telejump(client.pid, sx, 0, sz);
    messages(engine, client, 3);
}

fn login(engine: &mut Engine, name: &str) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    messages(engine, &mut client, 10);
    beside_truck(engine, &mut client);
    client
}

/// Uses the obj in that backpack slot on the truck.
fn use_on(engine: &mut Engine, client: &mut HarnessClient, name: &str, slot: u16) -> Vec<String> {
    let truck = id(engine, "loc", "coal_truck");
    let obj = id(engine, "obj", name);
    client.op_loc_t(TRUCK.0, TRUCK.1, truck, BACKPACK, slot, obj);
    messages(engine, client, 6)
}

fn op(engine: &mut Engine, client: &mut HarnessClient, op: u8) -> Vec<String> {
    let truck = id(engine, "loc", "coal_truck");
    client.op_loc(op, TRUCK.0, TRUCK.1, truck);
    messages(engine, client, 6)
}

fn has(messages: &[String], line: &str) {
    assert!(
        messages.iter().any(|m| m == line),
        "want {line:?}, got {messages:?}"
    );
}

#[test]
fn coal_is_stored_investigated_and_removed() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "coal_store");
        has(
            &op(engine, &mut client, 2),
            "There is nothing in this coal truck.",
        );

        for slot in 0..3 {
            give(engine, &client, "inv", slot, "coal");
        }
        give(engine, &client, "inv", 3, "bronze_pickaxe");
        has(
            &use_on(engine, &mut client, "bronze_pickaxe", 3),
            "The coal truck isn't meant to transport that.",
        );
        has(
            &use_on(engine, &mut client, "coal", 0),
            "You put the coal in the truck.",
        );
        assert_eq!(var(engine, &client, "coal_truck"), 3);
        assert_eq!(total(engine, &client, "inv", "coal"), 0);

        let mut client = engine
            .harness_relog(client.pid, "coal_store")
            .expect("relog");
        messages(engine, &mut client, 10);
        beside_truck(engine, &mut client);
        assert_eq!(var(engine, &client, "coal_truck"), 3, "kept over a relog");

        // Two free slots for three coal.
        for slot in 0..26 {
            give(engine, &client, "inv", slot, "bronze_pickaxe");
        }
        has(
            &op(engine, &mut client, 1),
            "You remove some of the coal from the truck.",
        );
        assert_eq!(total(engine, &client, "inv", "coal"), 2);
        assert_eq!(var(engine, &client, "coal_truck"), 1);

        has(
            &op(engine, &mut client, 1),
            "You do not have enough inventory space!",
        );
        give(engine, &client, "inv", 0, "coal");
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        let coal = id(engine, "obj", "coal");
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .invs
            .get_mut(&inv)
            .unwrap()
            .remove(coal, 3);
        has(
            &op(engine, &mut client, 1),
            "You remove the coal from the truck.",
        );
        assert_eq!(var(engine, &client, "coal_truck"), 0);
        has(
            &op(engine, &mut client, 1),
            "There is no coal left in the truck.",
        );
    });
}

#[test]
fn the_seers_headband_raises_the_capacity() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "coal_caps");
        for (band, cap) in [
            (None, 120),
            (Some("atseer_seers_headband"), 140),
            (Some("atseer_seers_headband2"), 168),
            (Some("atseer_seers_headband3"), 196),
        ] {
            if let Some(band) = band {
                give(engine, &client, "worn", 0, band);
            }
            set_var(engine, &client, "coal_truck", cap - 1);
            for slot in 0..2 {
                give(engine, &client, "inv", slot, "coal");
            }
            has(
                &use_on(engine, &mut client, "coal", 0),
                "You put some of the coal in the truck.",
            );
            assert_eq!(var(engine, &client, "coal_truck"), cap);
            assert_eq!(total(engine, &client, "inv", "coal"), 1);
            // The second coal, in slot 1, is the one left over.
            has(
                &use_on(engine, &mut client, "coal", 1),
                "The coal truck is full.",
            );
        }
    });
}

#[test]
fn the_elite_headband_banks_200_coal_a_day() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "coal_elite");
        give(engine, &client, "worn", 0, "atseer_seers_headband4");
        let fill = |engine: &mut Engine, client: &HarnessClient| {
            for slot in 0..28 {
                give(engine, client, "inv", slot, "coal");
            }
        };
        for _ in 0..7 {
            fill(engine, &client);
            use_on(engine, &mut client, "coal", 0);
        }
        assert_eq!(total(engine, &client, "bank", "coal"), 196);
        assert_eq!(var(engine, &client, "coal_truck"), 0);

        fill(engine, &client);
        has(
            &use_on(engine, &mut client, "coal", 0),
            "You put some of the coal in the truck.",
        );
        assert_eq!(total(engine, &client, "bank", "coal"), 200);
        assert_eq!(var(engine, &client, "coal_truck"), 24);
        assert_eq!(total(engine, &client, "inv", "coal"), 0);

        // The next day the bank takes it again.
        set_var(engine, &client, "coal_truck_bank_day", 0);
        fill(engine, &client);
        use_on(engine, &mut client, "coal", 0);
        assert_eq!(total(engine, &client, "bank", "coal"), 228);
        assert_eq!(var(engine, &client, "coal_truck"), 24);
    });
}

/// Varp 74 was Pirate's Treasure's crate_rum before it was the coal truck's count.
#[test]
fn a_saved_crate_of_rum_moves_off_varp_74() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let client = login(engine, "coal_move");
        set_var(engine, &client, "coal_truck_moved", 0);
        set_var(engine, &client, "coal_truck", 2);
        set_var(engine, &client, "crate_rum", 0);
        let mut client = engine
            .harness_relog(client.pid, "coal_move")
            .expect("relog");
        messages(engine, &mut client, 10);
        assert_eq!(var(engine, &client, "crate_rum"), 2);
        assert_eq!(var(engine, &client, "coal_truck"), 0);
    });
}
