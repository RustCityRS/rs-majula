//! 647's boats and carts: each route is taken through the spawned npcs, the locs on the map
//! and the gangplanks, there and back.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_pack::cache::varp::VarPlayerScope;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, talk_to};
use rs_test::world;
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

fn id(engine: &Engine, kind: &str, name: &str) -> TypeId {
    let map = match kind {
        "obj" => &engine.cache.objs.debugnames,
        "npc" => &engine.cache.npcs.debugnames,
        "loc" => &engine.cache.locs.debugnames,
        "varp" => &engine.cache.varps.debugnames,
        _ => unreachable!(),
    };
    *map.get(name).unwrap_or_else(|| panic!("no {kind} {name}"))
}

fn tick(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) {
    for _ in 0..ticks {
        engine.tick();
    }
    client.packets();
}

fn login(engine: &mut Engine, name: &str) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    tick(engine, &mut client, 10);
    client
}

fn no_errors(engine: &mut Engine) {
    let errors = engine.script_errors.take();
    assert!(errors.is_empty(), "no script errors: {errors:?}");
}

fn set_var(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let v = id(engine, "varp", name);
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(value));
}

fn give(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str, count: u32) {
    let o = id(engine, "obj", name);
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot, o, count);
}

fn held(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let o = id(engine, "obj", name);
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap()
        .total(o) as i32
}

fn at(engine: &Engine, client: &HarnessClient) -> (u16, u16, u8) {
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    (c.x(), c.z(), c.y())
}

/// Stands beside a spawned npc of that name.
fn meet(engine: &mut Engine, client: &mut HarnessClient, npc: &str) -> rs_util::Nid {
    let want = id(engine, "npc", npc);
    let nid = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == want)
        .unwrap_or_else(|| panic!("{npc} is spawned"))
        .npc
        .uid
        .nid();
    world::meet(engine, client.pid, nid);
    tick(engine, client, 2);
    nid
}

/// Runs the chat, then sits out a journey's delay and reads what it says on arrival.
fn follow(engine: &mut Engine, client: &mut HarnessClient, choices: &[&str]) -> Conversation {
    let mut talk = converse(engine, client, choices, 300);
    assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
    for _ in 0..20 {
        engine.tick();
    }
    let after = converse(engine, client, &[], 100);
    talk.texts.extend(after.texts);
    talk.messages.extend(after.messages);
    talk
}

fn talk(
    engine: &mut Engine,
    client: &mut HarnessClient,
    npc: &str,
    choices: &[&str],
) -> Conversation {
    let nid = meet(engine, client, npc);
    talk_to(client, nid);
    follow(engine, client, choices)
}

fn npc_op(engine: &mut Engine, client: &mut HarnessClient, npc: &str, op: u8) -> Conversation {
    let nid = meet(engine, client, npc);
    client.op_npc(op, nid);
    follow(engine, client, &["Yes please."])
}

/// Crosses the gangplank at that tile, which puts the player ashore on the ground floor.
fn disembark(engine: &mut Engine, client: &mut HarnessClient, loc: &str, x: u16, z: u16) {
    let loc = id(engine, "loc", loc);
    client.op_loc(1, x, z, loc);
    follow(engine, client, &[]);
    assert_eq!(at(engine, client).2, 0, "ashore from {:?}", at(engine, client));
}

fn near(engine: &Engine, client: &HarnessClient, x: u16, z: u16, level: u8) {
    let (px, pz, py) = at(engine, client);
    assert!(
        px.abs_diff(x) <= 4 && pz.abs_diff(z) <= 4 && py == level,
        "at {px},{pz},{py}, not near {x},{z},{level}"
    );
}

#[test]
fn entrana_both_ways() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        for monk in ["shipmonk", "shipmonk1_b", "shipmonk1_c"] {
            let mut client = login(engine, "entrana_pilgrim");
            npc_op(engine, &mut client, monk, 3);
            near(engine, &client, 2834, 3331, 1);
            disembark(engine, &mut client, "ship_from_entrana_off", 2834, 3333);
        }
        for monk in ["shipmonk2", "shipmonk2_b", "shipmonk2_c"] {
            let mut client = login(engine, "entrana_pilgrim");
            let t = talk(engine, &mut client, monk, &["Yes, I'm ready to go."]);
            assert!(t.said("Okay, let's board"), "{:?}", t.texts);
            near(engine, &client, 3048, 3231, 1);
            disembark(engine, &mut client, "ship_to_entrana_off", 3048, 3232);
            let mut client = login(engine, "entrana_pilgrim");
            npc_op(engine, &mut client, monk, 3);
            near(engine, &client, 3048, 3231, 1);
        }
        // Take-boat searches the player as the talk does.
        let mut client = login(engine, "entrana_armed");
        give(engine, &client, 0, "bronze_sword", 1);
        let t = npc_op(engine, &mut client, "shipmonk", 3);
        assert!(t.said("NO WEAPONS OR ARMOUR"), "{:?}", t.texts);
        assert!(at(engine, &client).0 > 3000, "still at Port Sarim");
        no_errors(engine);
    });
}

#[test]
fn ardougne_and_brimhaven_both_ways() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        for op in [1, 3] {
            let mut client = login(engine, "brimhaven_sailor");
            give(engine, &client, 0, "coins", 100);
            if op == 1 {
                talk(engine, &mut client, "captain_barnaby", &["Yes please."]);
            } else {
                npc_op(engine, &mut client, "captain_barnaby", 3);
            }
            assert_eq!(held(engine, &client, "coins"), 70);
            near(engine, &client, 2775, 3234, 1);
            disembark(engine, &mut client, "ardougneshipplank_off", 2774, 3234);

            // The officer on Brimhaven's dock, not Musa Point's.
            let want = id(engine, "npc", "customs_officer");
            let nid = engine
                .npc_list
                .npcs
                .iter()
                .flatten()
                .find(|n| n.npc.uid.id() == want && n.npc.pathing.coord.x() < 2815)
                .expect("an officer at Brimhaven")
                .npc
                .uid
                .nid();
            world::meet(engine, client.pid, nid);
            tick(engine, &mut client, 2);
            set_var(engine, &client, "hunt", 4);
            talk_to(&mut client, nid);
            follow(engine, &mut client, &["Can I journey on this ship?", "Ok."]);
            assert_eq!(held(engine, &client, "coins"), 40);
            near(engine, &client, 2683, 3268, 1);
            disembark(engine, &mut client, "brimhavenshipplank_off", 2683, 3269);
        }
        no_errors(engine);
    });
}

#[test]
fn waterbirth_both_ways() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let varp = id(engine, "varp", "dagganoth_area_project");
        assert_eq!(
            engine.cache.varps.get_by_id(varp).unwrap().scope,
            VarPlayerScope::Perm
        );
        let mut client = login(engine, "waterbirth_visitor");
        give(engine, &client, 0, "coins", 1500);
        talk(engine, &mut client, "npc_2435", &[]);
        assert_eq!(held(engine, &client, "coins"), 1500, "asking is free");
        npc_op(engine, &mut client, "npc_2435", 3);
        assert_eq!(held(engine, &client, "coins"), 500);
        near(engine, &client, 2544, 3760, 0);
        npc_op(engine, &mut client, "viking_dagganoth_cave_ferryman_island", 3);
        near(engine, &client, 2620, 3683, 0);
        // 500 coins are not enough.
        npc_op(engine, &mut client, "npc_2435", 3);
        assert_eq!(held(engine, &client, "coins"), 500);
        near(engine, &client, 2620, 3683, 0);
        // Free after The Fremennik Trials.
        set_var(engine, &client, "viking", 10);
        npc_op(engine, &mut client, "npc_2435", 3);
        assert_eq!(held(engine, &client, "coins"), 500);
        near(engine, &client, 2544, 3760, 0);
        no_errors(engine);
    });
}

#[test]
fn miscellania_both_ways() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "fremennik");
        set_var(engine, &client, "viking", 10);
        talk(engine, &mut client, "viking_sailor", &["Let's go!"]);
        near(engine, &client, 2580, 3845, 0);
        talk(engine, &mut client, "misc_sailor", &["Let's go!"]);
        near(engine, &client, 2629, 3692, 0);
        npc_op(engine, &mut client, "viking_sailor", 3);
        near(engine, &client, 2580, 3845, 0);
        npc_op(engine, &mut client, "misc_sailor", 3);
        near(engine, &client, 2629, 3692, 0);
        no_errors(engine);
    });
}

#[test]
fn piscatoris_both_ways() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "angler");
        give(engine, &client, 0, "coins", 100);
        talk(engine, &mut client, "swan_boat_boatwoman", &[]);
        assert_eq!(held(engine, &client, "coins"), 50);
        near(engine, &client, 2356, 3640, 0);
        npc_op(engine, &mut client, "swan_boatwoman_2", 3);
        assert_eq!(held(engine, &client, "coins"), 50, "the way back is free");
        near(engine, &client, 2369, 3486, 0);
        no_errors(engine);
    });
}

#[test]
fn shilo_cart_both_ways() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let brimhaven = id(engine, "loc", "brimhavencart");
        let shilo = id(engine, "loc", "shilocart");
        for pay_fare in [false, true] {
            let mut client = login(engine, "cart_rider");
            set_var(engine, &client, "zombiequeen", 15);
            give(engine, &client, 0, "coins", 1000);
            meet(engine, &mut client, "brimhavencartdriver");
            client.op_loc(if pay_fare { 3 } else { 2 }, 2777, 3211, brimhaven);
            follow(
                engine,
                &mut client,
                &["Yes please, I'd like to go to Shilo Village."],
            );
            assert_eq!(held(engine, &client, "coins"), 950);
            near(engine, &client, 2834, 2951, 0);
            meet(engine, &mut client, "shilocartdriver");
            client.op_loc(if pay_fare { 3 } else { 2 }, 2831, 2952, shilo);
            follow(
                engine,
                &mut client,
                &["Yes please, I'd like to go to Brimhaven."],
            );
            assert_eq!(held(engine, &client, "coins"), 903);
            near(engine, &client, 2776, 3214, 0);
        }
        let mut client = login(engine, "cart_rider");
        set_var(engine, &client, "zombiequeen", 15);
        give(engine, &client, 0, "coins", 1000);
        npc_op(engine, &mut client, "brimhavencartdriver", 3);
        near(engine, &client, 2834, 2951, 0);
        npc_op(engine, &mut client, "shilocartdriver", 3);
        near(engine, &client, 2776, 3214, 0);
        no_errors(engine);
    });
}
