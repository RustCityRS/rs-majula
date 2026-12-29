//! Living Rock Caverns mining (2011 wiki, "Living Rock Caverns", rev 540891;
//! "Concentrated coal deposit", rev 526312; "Concentrated gold deposit", rev
//! 526315): the rope down from the Dwarven Mine and back, the concentrated
//! rocks that stand collapsed in the map until they are replenished, and the
//! pulley lift's deposit box.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::runner;
use rs_test::world;
use rs_ver::TypeId;
use std::sync::Mutex;

const MINING: usize = 14;
/// 2011's xp counter (varp 1801), in tenths of xp.
const XP_COUNTER: u16 = 1801;
const DEPOSIT_WINDOW: u16 = 11;

const fn at(mx: u16, mz: u16, x: u16, z: u16) -> (u16, u16) {
    (mx * 64 + x, mz * 64 + z)
}

const COAL: [(u16, u16); 8] = [
    at(56, 79, 31, 34),
    at(56, 79, 41, 51),
    at(56, 80, 63, 22),
    at(57, 79, 16, 34),
    at(57, 79, 26, 42),
    at(57, 79, 39, 51),
    at(57, 80, 42, 5),
    at(57, 80, 42, 26),
];
const GOLD: [(u16, u16); 4] = [
    at(56, 79, 53, 38),
    at(56, 80, 45, 28),
    at(57, 79, 19, 19),
    at(57, 80, 29, 40),
];

static TURN: Mutex<()> = Mutex::new(());

fn loc_id(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .locs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no loc {name}"))
        .id
}

fn obj_id(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .objs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no obj {name}"))
        .id
}

fn here(engine: &Engine, (x, z): (u16, u16), id: TypeId) -> bool {
    engine
        .zones
        .zone(x, 0, z)
        .and_then(|zone| zone.get_loc(x, z, id))
        .is_some()
}

/// Ticks `n` times with the client's keep-alive, collecting the messages.
fn ticks(engine: &mut Engine, client: &mut HarnessClient, n: usize, said: &mut Vec<String>) {
    for tick in 0..n {
        // Every few ticks: many calls here are shorter than 20.
        if tick % 5 == 0 {
            client.send(ClientProt::NoTimeout, &[]);
        }
        // Waits for a rock outlast the no-input logout.
        let clock = engine.clock;
        if let Some(player) = engine.harness_player_mut(client.pid) {
            player.last_active = clock;
        }
        engine.tick();
        said.extend(
            HarnessClient::game_messages(&client.packets())
                .into_iter()
                .map(|(_, t)| t),
        );
    }
}

/// The open tiles round a loc of at most 4x4 whose south-west tile is (x, z).
fn around((x, z): (u16, u16)) -> impl Iterator<Item = (u16, u16)> {
    (-1i32..=4)
        .flat_map(move |dx| (-1i32..=4).map(move |dz| (dx, dz)))
        .map(move |(dx, dz)| ((x as i32 + dx) as u16, (z as i32 + dz) as u16))
        .filter(|&(x, z)| !rsmod::is_flagged(x, z, 0, 0x100 | 0x200000))
}

/// Waits (bounded) for one of the rocks to be replenished.
fn live_rock(
    engine: &mut Engine,
    client: &mut HarnessClient,
    rocks: &[(u16, u16)],
    live: TypeId,
) -> (u16, u16) {
    for _ in 0..200 {
        if let Some(&rock) = rocks.iter().find(|&&r| here(engine, r, live)) {
            return rock;
        }
        ticks(engine, client, 10, &mut Vec::new());
    }
    panic!("no concentrated rock was replenished in 2000 ticks");
}

/// Stands beside `rock` where a click on it starts the swing.
fn stand_at(
    engine: &mut Engine,
    client: &mut HarnessClient,
    rock: (u16, u16),
    live: TypeId,
) -> (u16, u16) {
    // The caverns' living rock creatures would stop the mining.
    world::calm(engine, rock.0, rock.1, 30);
    for tile in around(rock) {
        engine.harness_telejump(client.pid, tile.0, 0, tile.1);
        ticks(engine, client, 2, &mut Vec::new());
        client.op_loc(1, rock.0, rock.1, live);
        let mut said = Vec::new();
        ticks(engine, client, 4, &mut said);
        let stayed = engine.harness_player(client.pid).unwrap().pathing.coord;
        // Off and on again, which stops the mining.
        engine.harness_telejump(client.pid, tile.0, 0, tile.1);
        ticks(engine, client, 1, &mut Vec::new());
        if said.iter().any(|m| m == "You swing your pick at the rock.") {
            return (stayed.x(), stayed.z());
        }
    }
    panic!("no tile beside the rock at {rock:?} starts the swing");
}

fn miner(engine: &mut Engine, name: &str, level: u16) -> HarnessClient {
    engine.harness_reset();
    let client = engine.harness_login_returning(name).expect("login");
    engine.tick();
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let pickaxe = obj_id(engine, "bronze_pickaxe");
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.invs.get_mut(&inv).unwrap().set(0, pickaxe, 1);
    player.stats.levels[MINING] = level;
    player.stats.base_levels[MINING] = level;
    // The level's own xp, in tenths: with none, the first ore's xp would set the
    // level back and the next swing would be refused.
    player.stats.xp[MINING] = match level {
        77 => 14_755_820,
        80 => 19_860_690,
        99 => 130_344_320,
        _ => player.stats.xp[MINING],
    };
    client
}

fn count(engine: &Engine, client: &HarnessClient, ore: TypeId) -> u32 {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let player = engine.harness_player(client.pid).expect("the miner is gone");
    player.invs.get(&inv).unwrap().total(ore)
}

fn mines(rocks: &[(u16, u16)], name: &str, ore: &str, level: u16, exp: i32, said_ore: &str) {
    let _turn = runner::take_turn(&TURN);
    let rocks = rocks.to_vec();
    let (name, ore, said_ore) = (name.to_string(), ore.to_string(), said_ore.to_string());
    runner::on_loaded_engine(move |engine| {
        let live = loc_id(engine, &name);
        let ore_id = obj_id(engine, &ore);
        let mut client = miner(engine, &format!("lrc{level}"), 99);
        let rock = live_rock(engine, &mut client, &rocks, live);
        let tile = stand_at(engine, &mut client, rock, live);

        // One level short: no swing and no ore.
        let rock = live_rock(engine, &mut client, &[rock], live);
        let player = engine.harness_player_mut(client.pid).unwrap();
        player.stats.levels[MINING] = level - 1;
        player.stats.base_levels[MINING] = level - 1;
        let had = count(engine, &client, ore_id);
        engine.harness_telejump(client.pid, tile.0, 0, tile.1);
        client.op_loc(1, rock.0, rock.1, live);
        let mut said = Vec::new();
        ticks(engine, &mut client, 20, &mut said);
        assert!(
            !said.iter().any(|m| m == "You swing your pick at the rock."),
            "level {} swung; {said:?}",
            level - 1
        );
        assert_eq!(count(engine, &client, ore_id), had);

        // At the level: ore, its xp, and on to the next without another click.
        // The rock can collapse under the miner, so a few goes are allowed.
        let player = engine.harness_player_mut(client.pid).unwrap();
        player.stats.levels[MINING] = level;
        player.stats.base_levels[MINING] = level;
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        let mut kept_on = false;
        for _ in 0..5 {
            let rock = live_rock(engine, &mut client, &[rock], live);
            let player = engine.harness_player_mut(client.pid).unwrap();
            for slot in 1..28 {
                player.invs.get_mut(&inv).unwrap().remove(slot, u32::MAX);
            }
            let counter = player.vars.get(XP_COUNTER).as_int();
            engine.harness_telejump(client.pid, tile.0, 0, tile.1);
            world::calm(engine, rock.0, rock.1, 30);
            client.op_loc(1, rock.0, rock.1, live);
            let mut said = Vec::new();
            let mut first = 0;
            for _ in 0..300 {
                ticks(engine, &mut client, 1, &mut said);
                let n = count(engine, &client, ore_id);
                if first == 0 && n > 0 {
                    first = n;
                    let gained =
                        engine.harness_player(client.pid).unwrap().vars.get(XP_COUNTER).as_int()
                            - counter;
                    assert_eq!(gained, exp * n as i32, "{ore}'s xp for {n}");
                    let line = format!("You manage to mine some {said_ore}.");
                    let two = "You manage to mine two pieces of coal!";
                    assert!(
                        said.iter().any(|m| *m == line || m == two),
                        "the ore's line; {said:?}"
                    );
                }
                if first > 0 && n > first {
                    kept_on = true;
                    break;
                }
            }
            if kept_on {
                break;
            }
        }
        assert!(kept_on, "a second {ore} without another click");
    });
}

#[test]
fn concentrated_coal_needs_77_and_keeps_giving() {
    mines(&COAL, "mineral_deposit", "coal", 77, 500, "coal");
}

#[test]
fn concentrated_gold_needs_80_and_keeps_giving() {
    mines(&GOLD, "mineral_deposit_45076", "gold_ore", 80, 650, "gold");
}

#[test]
fn a_replenished_rock_collapses_again() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let live = loc_id(engine, "mineral_deposit");
        let collapsed = loc_id(engine, "collapsed_mineral_deposit");
        let mut client = miner(engine, "lrcwatch", 99);
        engine.harness_telejump(client.pid, COAL[0].0, 0, COAL[0].1 - 2);
        let rock = live_rock(engine, &mut client, &COAL, live);
        for _ in 0..40 {
            if here(engine, rock, collapsed) {
                return;
            }
            ticks(engine, &mut client, 10, &mut Vec::new());
        }
        panic!("the rock at {rock:?} never collapsed");
    });
}

#[test]
fn one_free_slot_drops_the_second_coal() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let live = loc_id(engine, "mineral_deposit");
        let coal = obj_id(engine, "coal");
        let logs = obj_id(engine, "logs");
        let mut client = miner(engine, "lrcfull", 99);
        let rock = live_rock(engine, &mut client, &COAL, live);
        let tile = stand_at(engine, &mut client, rock, live);
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        for _ in 0..150 {
            let rock = live_rock(engine, &mut client, &[rock], live);
            let player = engine.harness_player_mut(client.pid).unwrap();
            for slot in 1..27 {
                player.invs.get_mut(&inv).unwrap().set(slot, logs, 1);
            }
            player.invs.get_mut(&inv).unwrap().remove(27, u32::MAX);
            engine.harness_telejump(client.pid, tile.0, 0, tile.1);
            client.op_loc(1, rock.0, rock.1, live);
            let mut said = Vec::new();
            for _ in 0..100 {
                ticks(engine, &mut client, 1, &mut said);
                if count(engine, &client, coal) > 0 {
                    break;
                }
            }
            if said.iter().any(|m| m == "You manage to mine two pieces of coal!") {
                let me = engine.harness_player(client.pid).unwrap().uid.username37();
                assert_eq!(count(engine, &client, coal), 1);
                assert!(
                    engine
                        .zones
                        .find_obj(tile.0, 0, tile.1, coal, Some(me))
                        .is_some(),
                    "the second coal on the ground"
                );
                return;
            }
        }
        panic!("no double coal in 150 goes");
    });
}

#[test]
fn the_ropes_go_down_and_back_up() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let down = loc_id(engine, "lrc_entrance_rope");
        let up = loc_id(engine, "lrc_exit_rope");
        let top = at(47, 153, 4, 39);
        let bottom = at(57, 80, 3, 3);
        // South of the exit rope: the rope's other neighbours are blocked floor.
        let below = at(57, 80, 3, 2);
        let mut client = miner(engine, "lrcrope", 1);
        for (rope, loc, to) in [(top, down, below), (bottom, up, at(47, 153, 6, 39))] {
            let mut landed = None;
            for tile in around((rope.0 - 1, rope.1 - 1))
                .filter(|&(x, z)| x.abs_diff(rope.0) + z.abs_diff(rope.1) <= 1)
            {
                engine.harness_telejump(client.pid, tile.0, 0, tile.1);
                ticks(engine, &mut client, 2, &mut Vec::new());
                client.op_loc(1, rope.0, rope.1, loc);
                ticks(engine, &mut client, 6, &mut Vec::new());
                let c = engine.harness_player(client.pid).unwrap().pathing.coord;
                if (c.x(), c.z()) == to {
                    landed = Some(to);
                    break;
                }
            }
            assert_eq!(landed, Some(to), "the rope at {rope:?}");
            assert!(
                !rsmod::is_flagged(to.0, to.1, 0, 0x100 | 0x200000),
                "the landing tile {to:?} is blocked"
            );
        }
    });
}

#[test]
fn the_pulley_lift_opens_the_deposit_box() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let lift = loc_id(engine, "lrc_pully_lift");
        let (x, z) = at(57, 79, 2, 57);
        let mut client = miner(engine, "lrclift", 1);
        for tile in around((x, z)) {
            engine.harness_telejump(client.pid, tile.0, 0, tile.1);
            ticks(engine, &mut client, 2, &mut Vec::new());
            client.op_loc(1, x, z, lift);
            ticks(engine, &mut client, 4, &mut Vec::new());
            let player = engine.harness_player(client.pid).unwrap();
            if player.is_interface_open(DEPOSIT_WINDOW) {
                return;
            }
        }
        panic!("the pulley lift opened no deposit box");
    });
}
