//! The fifth batch of Lumbridge and Draynor Tasks (`tasks/scripts/task_lumbridge.rs2`): Beware of
//! Pigzilla (77), "Visit Draynor Village market.". A free players' task.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::runner;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const MARKET: &str = "Beware of Pigzilla";

fn login(engine: &mut Engine, name: &str, x: u16, z: u16) -> HarnessClient {
    engine.harness_reset();
    let mut client = engine
        .harness_login_returning_at(name, x, z)
        .expect("login");
    for _ in 0..10 {
        engine.cycle();
    }
    client.packets();
    client
}

fn tick_said(engine: &mut Engine, client: &mut HarnessClient, n: usize) -> Vec<String> {
    let mut said = Vec::new();
    for tick in 0..n {
        if tick % 20 == 0 {
            client.send(ClientProt::NoTimeout, &[]);
        }
        engine.cycle();
        said.extend(
            HarnessClient::game_messages(&client.packets())
                .into_iter()
                .map(|(_, t)| t),
        );
    }
    said
}

fn at(engine: &Engine, client: &HarnessClient) -> (u16, u16) {
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    (c.x(), c.z())
}

/// Walks from `from` to `to`, a tile at a time, and gives what the game said.
fn walk(engine: &mut Engine, client: &mut HarnessClient, to: (u16, u16)) -> Vec<String> {
    client.move_gameclick(to.0, to.1);
    tick_said(engine, client, 12)
}

fn times(said: &[String]) -> usize {
    said.iter().filter(|m| m.contains(MARKET)).count()
}

/// From the bank's door, by the house wall, to the stalls: done among the stalls, and only once.
#[test]
fn walking_into_draynors_market_completes_beware_of_pigzilla() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "t5_market", 3093, 3248);
        let mut said = walk(engine, &mut client, (3087, 3248));
        assert_eq!(at(engine, &client), (3087, 3248), "short of the market");
        said.extend(tick_said(engine, &mut client, 5));
        assert_eq!(times(&said), 0, "{said:?}");
        let said = walk(engine, &mut client, (3084, 3249));
        assert_eq!(at(engine, &client), (3084, 3249), "by the wine stall");
        assert_eq!(times(&said), 1, "{said:?}");
        let mut said = walk(engine, &mut client, (3093, 3248));
        said.extend(walk(engine, &mut client, (3084, 3249)));
        assert_eq!(times(&said), 0, "{said:?}");
    });
}

/// The road south of the market's fence is not the market.
#[test]
fn passing_south_of_the_fence_completes_nothing() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "t5_south", 3086, 3241);
        let mut said = walk(engine, &mut client, (3080, 3243));
        assert_eq!(at(engine, &client), (3080, 3243), "south of the fence");
        said.extend(tick_said(engine, &mut client, 5));
        assert_eq!(times(&said), 0, "{said:?}");
        // Going round the fence's end and in still completes it.
        let said = walk(engine, &mut client, (3081, 3247));
        assert_eq!(at(engine, &client), (3081, 3247), "in the market");
        assert_eq!(times(&said), 1, "{said:?}");
    });
}
