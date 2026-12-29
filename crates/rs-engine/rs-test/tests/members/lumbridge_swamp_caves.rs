//! The Lumbridge Swamp Caves at 647 (`areas/area_lumbridge/scripts/lumbridge_swamp_caves.rs2`,
//! which lists the sources): the rope at the dark hole, the two stepping stones, and the
//! insects that find anyone without a light.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_test::names::BACKPACK;
use rs_test::runner;
use rs_test::talk::converse;
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

/// The dark hole's south-west tile (maps/l49_49.jm2: `0 31 32: goblin_cave_entrance`).
const HOLE: (u16, u16) = (3167, 3168);
/// Where the test starts, west of the hole.
const SURFACE: (u16, u16) = (3165, 3169);
/// The rope hanging in the caves (l49_149.jm2: `0 33 36`).
const CLIMB: (u16, u16) = (3169, 9572);
const WEST_STONE: (u16, u16) = (3206, 9572);
const EAST_STONE: (u16, u16) = (3221, 9554);
/// The floor before Juna's tunnel.
const TUNNEL: (u16, u16) = (3226, 9542);
/// From the foot of the rope to the western stone's west side.
const WEST_WALK: [(u16, u16); 9] = [
    (3167, 9573),
    (3156, 9572),
    (3152, 9584),
    (3155, 9591),
    (3167, 9587),
    (3179, 9584),
    (3191, 9575),
    (3203, 9571),
    (3204, 9572),
];
/// From the western stone's east side to the eastern stone's north side.
const EAST_WALK: [(u16, u16); 3] = [(3220, 9568), (3220, 9558), (3221, 9556)];

fn obj(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .objs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no obj {name}"))
        .id
}

fn loc(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .locs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no loc {name}"))
        .id
}

fn give(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str) {
    let o = obj(engine, name);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot, o, 1);
}

fn held(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let o = obj(engine, name);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap()
        .total(o) as i32
}

/// The life points (varbit 7198, bits 1-15 of varp 1240).
fn life_points(engine: &Engine, client: &HarnessClient) -> i32 {
    let v = engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(1240)
        .as_int();
    (v >> 1) & 0x7FFF
}

fn coord(engine: &Engine, client: &HarnessClient) -> (u16, u16) {
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    (c.x(), c.z())
}

/// Runs `ticks` ticks and returns the game messages sent in them.
fn listen(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) -> Vec<String> {
    let mut said = Vec::new();
    for _ in 0..ticks {
        engine.tick();
        said.extend(
            HarnessClient::game_messages(&client.packets())
                .into_iter()
                .map(|(_, t)| t),
        );
    }
    said
}

fn arrive(engine: &mut Engine, client: &mut HarnessClient, to: (u16, u16), limit: usize) {
    for _ in 0..limit {
        if coord(engine, client) == to {
            listen(engine, client, 2);
            return;
        }
        listen(engine, client, 1);
    }
    panic!("never at {to:?}: at {:?}", coord(engine, client));
}

fn walk(engine: &mut Engine, client: &mut HarnessClient, way: &[(u16, u16)]) {
    for &to in way {
        client.move_gameclick(to.0, to.1);
        arrive(engine, client, to, 60);
    }
}

fn click(
    engine: &mut Engine,
    client: &mut HarnessClient,
    name: &str,
    at: (u16, u16),
    to: (u16, u16),
) {
    let l = loc(engine, name);
    client.op_loc(1, at.0, at.1, l);
    arrive(engine, client, to, 30);
    // The landing tile is set before the jump ends, and a click made while still
    // in the air is dropped.
    listen(engine, client, 3);
}

fn login(engine: &mut Engine, name: &str, at: (u16, u16)) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    listen(engine, &mut client, 10);
    engine.harness_telejump(client.pid, at.0, 0, at.1);
    listen(engine, &mut client, 3);
    client
}

#[test]
fn a_rope_and_a_lantern_take_a_player_to_junas_tunnel_and_back() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "swamp_walker", SURFACE);
        give(engine, &client, 0, "rope");
        give(engine, &client, 1, "oil_lantern_lit");
        let hole = loc(engine, "goblin_cave_entrance");

        client.op_loc_t(HOLE.0, HOLE.1, hole, BACKPACK, 0, obj(engine, "rope"));
        let tie = converse(engine, &mut client, &["Yes."], 100);
        assert!(
            tie.unanswered.is_none(),
            "{:?}, ropes held {}, texts {:?}, messages {:?}",
            tie.unanswered,
            held(engine, &client, "rope"),
            tie.texts,
            tie.messages
        );
        assert!(
            tie.said("You tie the rope to the top of the hole and throw it down."),
            "{:?}",
            tie.texts
        );
        assert_eq!(
            held(engine, &client, "rope"),
            0,
            "the rope stays at the hole"
        );

        click(
            engine,
            &mut client,
            "goblin_cave_entrance",
            HOLE,
            (3167, 9573),
        );
        let life = life_points(engine, &client);
        walk(engine, &mut client, &WEST_WALK);
        click(
            engine,
            &mut client,
            "swamp_cave_steppingstone_a",
            WEST_STONE,
            (3208, 9572),
        );
        walk(engine, &mut client, &EAST_WALK);
        click(
            engine,
            &mut client,
            "swamp_cave_steppingstone_b",
            EAST_STONE,
            (3221, 9552),
        );
        walk(engine, &mut client, &[TUNNEL]);

        walk(engine, &mut client, &[(3221, 9552)]);
        click(
            engine,
            &mut client,
            "swamp_cave_steppingstone_b",
            EAST_STONE,
            (3221, 9556),
        );
        walk(
            engine,
            &mut client,
            &[(3220, 9558), (3220, 9568), (3208, 9572)],
        );
        click(
            engine,
            &mut client,
            "swamp_cave_steppingstone_a",
            WEST_STONE,
            (3204, 9572),
        );
        let mut back = WEST_WALK;
        back.reverse();
        walk(engine, &mut client, &back);
        click(
            engine,
            &mut client,
            "swamp_cave_climbing_rope",
            CLIMB,
            (3168, 3172),
        );
        assert_eq!(
            life_points(engine, &client),
            life,
            "a lit lantern keeps the insects away"
        );

        // The rope is still there: no second one is needed.
        click(
            engine,
            &mut client,
            "goblin_cave_entrance",
            HOLE,
            (3167, 9573),
        );
    });
}

#[test]
fn the_hole_needs_a_rope() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "swamp_no_rope", SURFACE);
        let l = loc(engine, "goblin_cave_entrance");
        client.op_loc(1, HOLE.0, HOLE.1, l);
        let t = converse(engine, &mut client, &[], 100);
        assert!(
            t.said("There is a sheer drop below the hole. You will need a rope."),
            "{:?}",
            t.texts
        );
        assert!(
            coord(engine, &client).1 < 9000,
            "still on the surface: {:?}",
            coord(engine, &client)
        );
    });
}

#[test]
fn insects_swarm_a_player_with_no_light_until_one_is_lit() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "swamp_in_the_dark", SURFACE);
        let life = life_points(engine, &client);
        assert!(life > 0, "life points: {life}");
        engine.harness_telejump(client.pid, 3167, 0, 9573);

        let said = listen(engine, &mut client, 6);
        assert!(
            said.iter()
                .any(|t| t == "You hear tiny insects skittering over the ground..."),
            "{said:?}"
        );
        assert_eq!(
            life_points(engine, &client),
            life,
            "nothing bites before the swarm arrives"
        );

        let said = listen(engine, &mut client, 12);
        assert!(
            said.iter()
                .any(|t| t == "Tiny biting insects swarm all over you!"),
            "{said:?}"
        );
        let bitten = life_points(engine, &client);
        assert!(bitten < life, "bitten: {bitten} of {life}");

        give(engine, &client, 0, "oil_lantern_lit");
        listen(engine, &mut client, 3);
        let lit = life_points(engine, &client);
        listen(engine, &mut client, 15);
        assert!(
            life_points(engine, &client) >= lit,
            "the light ends the swarm"
        );
    });
}
