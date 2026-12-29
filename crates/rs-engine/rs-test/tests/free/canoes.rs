//! Canoe stations on a free world.
//!
//! Canoe, 2011 wiki oldid 4310841 (23 May 2011), and the F2P recording
//! https://www.youtube.com/watch?v=FWQICFYoCtg (20 February 2011).

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_test::names::com;
use rs_test::runner;
use rs_util::Pid;
use rs_ver::TypeId;

const WOODCUTTING: usize = 8;

/// A station multiloc: its debugname, south-west tile and a tile to start from.
struct Station {
    loc: &'static str,
    at: (u16, u16),
    stand: (u16, u16),
}

const LUMBRIDGE: Station = Station {
    loc: "canoeing_canoestation_lumbridge",
    at: (3233, 3250),
    stand: (3232, 3252),
};

/// What the game said while waiting for `done`, at most `ticks` ticks.
fn until(
    engine: &mut Engine,
    client: &mut HarnessClient,
    ticks: u32,
    what: &str,
    done: &dyn Fn(&Engine, Pid, &[String]) -> bool,
) -> Vec<String> {
    let mut said = Vec::new();
    for _ in 0..ticks {
        engine.tick();
        said.extend(
            HarnessClient::game_messages(&client.packets())
                .into_iter()
                .map(|(_, t)| t),
        );
        if done(engine, client.pid, &said) {
            return said;
        }
    }
    panic!("{what}: the game said {said:?}");
}

fn varbit_station(engine: &Engine, pid: Pid) -> i32 {
    let varp = engine
        .cache
        .varps
        .get_by_debugname("canoeing_river_lum")
        .unwrap()
        .id;
    engine
        .harness_player(pid)
        .unwrap()
        .vars
        .get(varp.g2())
        .as_int()
}

fn start(engine: &mut Engine, name: &str, level: u8, station: &Station) -> HarnessClient {
    engine.harness_reset();
    let client = engine.harness_login_returning(name).expect("login");
    engine.tick();
    engine.harness_telejump(client.pid, station.stand.0, 0, station.stand.1);
    engine.tick();
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.stats.levels[WOODCUTTING] = level;
    player.stats.base_levels[WOODCUTTING] = level;
    client
}

fn click(engine: &Engine, client: &mut HarnessClient, station: &Station) {
    let id = engine.cache.locs.get_by_debugname(station.loc).unwrap().id;
    client.op_loc(1, station.at.0, station.at.1, TypeId::from_int(id as i32));
}

fn button(client: &mut HarnessClient, name: &str) {
    client.if_button(1, com(name), u16::MAX, TypeId::from_int(-1));
}

/// Chop down, shape `shape`, float and open the map; returns the xp gained.
fn launch(engine: &mut Engine, client: &mut HarnessClient, station: &Station, shape: &str) -> i32 {
    let xp = |engine: &Engine, pid: Pid| engine.harness_player(pid).unwrap().stats.xp[WOODCUTTING];
    let before = xp(engine, client.pid);
    click(engine, client, station);
    // The tree falls: varbit 10.
    until(engine, client, 60, "chop down", &|e, p, _| {
        varbit_station(e, p) & 0xff == 10
    });
    click(engine, client, station);
    for _ in 0..3 {
        engine.tick();
    }
    button(client, shape);
    until(engine, client, 120, "shape", &|e, p, _| {
        (1..=4).contains(&(varbit_station(e, p) & 0xff))
    });
    let gained = xp(engine, client.pid) - before;
    click(engine, client, station);
    until(engine, client, 20, "float", &|e, p, _| {
        (11..=14).contains(&(varbit_station(e, p) & 0xff))
    });
    click(engine, client, station);
    for _ in 0..3 {
        engine.tick();
    }
    gained
}

fn coord(engine: &Engine, pid: Pid) -> (u16, u16) {
    let c = engine.harness_player(pid).unwrap().pathing.coord;
    (c.x(), c.z())
}

#[test]
fn a_free_player_canoes_from_lumbridge_to_the_champions_guild() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        // Level 12, no hatchet: the station lends one.
        let mut client = start(engine, "canoelum", 12, &LUMBRIDGE);
        let gained = launch(engine, &mut client, &LUMBRIDGE, "canoe:can_log_button");
        assert_eq!(gained, 300, "30 woodcutting xp for a log");
        button(&mut client, "canoe_stations_map:canoeing_champions_button");
        let said = until(engine, &mut client, 40, "travel", &|_, _, said| {
            said.len() >= 2
        });
        assert_eq!(
            said,
            [
                "You arrive at the Champions' Guild.",
                "Your canoe sinks into the water after the hard journey.",
            ]
        );
        assert_eq!(coord(engine, client.pid), (3202, 3343));
    });
}

#[test]
fn a_log_reaches_one_station_and_a_waka_reaches_the_wilderness() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = start(engine, "canoefar", 12, &LUMBRIDGE);
        launch(engine, &mut client, &LUMBRIDGE, "canoe:can_log_button");
        // Two stations away: nothing happens.
        button(&mut client, "canoe_stations_map:canoeing_barbarian_button");
        for _ in 0..15 {
            engine.tick();
        }
        assert_eq!(coord(engine, client.pid), LUMBRIDGE.stand);

        let mut client = start(engine, "canoewaka", 57, &LUMBRIDGE);
        launch(engine, &mut client, &LUMBRIDGE, "canoe:can_waka_button");
        button(&mut client, "canoe_stations_map:canoeing_wilderness_button");
        until(engine, &mut client, 40, "to the Wilderness", &|e, p, _| {
            coord(e, p) == (3146, 3792)
        });
    });
}
