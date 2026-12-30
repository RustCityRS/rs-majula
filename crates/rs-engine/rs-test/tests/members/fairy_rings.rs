//! The fairy ring network (`fairyrings/scripts/fairy_rings.rs2`): the staff rule, the way to
//! Zanaris, the dial and its teleport, the travel log, dead and locked codes and the Fairy
//! Resistance HQ's four codes, from the 2011 wiki's Fairy ring page (rev 531673).

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_protocol::network::game::server_prot::ServerProt;
use rs_test::names::com;
use rs_test::runner;
use rs_ver::TypeId;

/// `queencure_multi`, whose bits 10-11 are `%fairyring_permission`.
const QUEENCURE_MULTI: u16 = 810;
/// `64_fairy_mushroom_ring`, the main ring.
const MAIN_RING: (i32, u16, u16) = (12128, 2412, 4434);
/// `3_fairy_mushroom_ring`, the ring of code AIR.
const AIR_RING: (i32, u16, u16) = (14061, 2700, 3247);
const NONE: u16 = 0xFFFF;

fn ticks(engine: &mut Engine, client: &mut HarnessClient, n: usize) -> Vec<String> {
    let mut said = Vec::new();
    for _ in 0..n {
        engine.tick();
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

fn obj(engine: &Engine, name: &str) -> TypeId {
    engine.cache.objs.get_by_debugname(name).unwrap().id
}

fn give(engine: &mut Engine, client: &HarnessClient, inv: &str, slot: u16, name: &str) {
    let inv = engine.cache.invs.get_by_debugname(inv).unwrap().id;
    let id = obj(engine, name);
    let player = engine.harness_player_mut(client.pid).unwrap();
    player
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot, id, 1);
}

fn player(engine: &mut Engine, name: &str) -> HarnessClient {
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    engine.tick();
    client.packets();
    let p = engine.harness_player_mut(client.pid).unwrap();
    p.vars.set(QUEENCURE_MULTI, VarValue::Int(1 << 10));
    client
}

/// Stands beside the ring and uses it.
fn use_ring(engine: &mut Engine, client: &mut HarnessClient, ring: (i32, u16, u16)) -> Vec<String> {
    let (loc, x, z) = ring;
    engine.harness_telejump(client.pid, x, 0, z - 1);
    engine.tick();
    client.packets();
    client.op_loc(1, x, z, TypeId::from_int(loc));
    ticks(engine, client, 8)
}

fn press(engine: &mut Engine, client: &mut HarnessClient, name: &str) {
    client.if_button(1, com(name), NONE, TypeId::NULL);
    engine.tick();
}

/// Opens the dial at the main ring, turns the wheels to the code (clicks
/// clockwise, from A-I-P) and confirms.
fn dial(engine: &mut Engine, client: &mut HarnessClient, code: (u8, u8, u8)) {
    use_ring(engine, client, MAIN_RING);
    assert!(
        engine.harness_player(client.pid).unwrap().is_interface_open(734),
        "the dial is open"
    );
    for (wheel, want) in [("left", code.0), ("middle", code.1), ("right", code.2)] {
        // Back to 0 first: the wheels keep the last code.
        let shift = match wheel {
            "left" => 0,
            "middle" => 3,
            _ => 6,
        };
        let now = (wheels(engine, client) >> shift) & 7;
        for _ in 0..(4 + i32::from(want) - now) % 4 {
            press(engine, client, &format!("interface_734:{wheel}_clockwise"));
        }
    }
    press(engine, client, "interface_734:confirm_now");
    ticks(engine, client, 8);
}

fn wheels(engine: &Engine, client: &HarnessClient) -> i32 {
    let p = engine.harness_player(client.pid).unwrap();
    match p.vars.get(816) {
        VarValue::Int(v) => *v,
        _ => 0,
    }
}

/// The wheel values of each code used here: A D C B, I L K J, P S R Q.
const AIR: (u8, u8, u8) = (0, 0, 2);
const DLR: (u8, u8, u8) = (1, 1, 2);
const DJQ: (u8, u8, u8) = (1, 3, 3);
const AJS: (u8, u8, u8) = (0, 3, 1);
const CIP: (u8, u8, u8) = (2, 0, 0);

const MAIN: (u16, u16) = (2412, 4434);
const NEAR_MAIN: (u16, u16) = (2408, 4434);

#[test]
fn the_staff_takes_a_ring_to_zanaris() {
    runner::on_loaded_engine(|engine| {
        let mut client = player(engine, "ringa");
        let said = use_ring(engine, &mut client, AIR_RING);
        assert_eq!(
            said,
            vec!["The fairy ring only works for those who wield fairy magic.".to_string()]
        );
        assert_eq!(at(engine, &client).1, AIR_RING.2 - 1);

        give(engine, &client, "worn", 3, "dramen_staff");
        use_ring(engine, &mut client, AIR_RING);
        assert_eq!(at(engine, &client), MAIN);
    });
}

#[test]
fn a_dialled_code_is_travelled_and_logged() {
    runner::on_loaded_engine(|engine| {
        let mut client = player(engine, "ringb");
        give(engine, &client, "worn", 3, "lunar_moonclan_liminal_staff");
        dial(engine, &mut client, AIR);
        assert_eq!(at(engine, &client), (AIR_RING.1, AIR_RING.2));
        let p = engine.harness_player(client.pid).unwrap();
        assert!(matches!(p.vars.get(2074), VarValue::Int(4)), "AIR is bit 2");

        // DJQ leads nowhere, and CIP needs the Fremennik Trials.
        for code in [DJQ, CIP] {
            dial(engine, &mut client, code);
            assert_eq!(at(engine, &client), NEAR_MAIN);
        }
        let p = engine.harness_player(client.pid).unwrap();
        assert!(matches!(p.vars.get(2074), VarValue::Int(4)));
    });
}

/// 2011 (YouTube oTPMnfr0y1g, 2011-06-14, 13 s and 24 s; UnBlX0LVujQ, 2011-07-01, 53 s and
/// 62 s): a player who opened the dial from beside the ring stands in its middle as soon as the
/// dial closes, vanishes there, and leaves four ticks after the dial closed.
#[test]
fn a_dialled_teleport_leaves_from_the_middle_of_the_ring() {
    runner::on_loaded_engine(|engine| {
        let mut client = player(engine, "ringd");
        give(engine, &client, "worn", 3, "dramen_staff");
        use_ring(engine, &mut client, MAIN_RING);
        assert_eq!(at(engine, &client), (MAIN.0, MAIN.1 - 1), "beside the ring");
        for _ in 0..2 {
            press(engine, &mut client, "interface_734:right_clockwise");
        }

        press(engine, &mut client, "interface_734:confirm_now");
        assert!(!engine.harness_player(client.pid).unwrap().is_interface_open(734));
        for tick in 0..4 {
            assert_eq!(at(engine, &client), MAIN, "in the ring, {tick} ticks after");
            engine.tick();
        }
        assert_eq!(at(engine, &client), (AIR_RING.1, AIR_RING.2));
    });
}

/// Whether a PLAYER_INFO body plays `seq`: its id once for each of the anim block's four channels.
fn plays(engine: &Engine, body: &[u8], seq: &str) -> bool {
    let id = engine.cache.seqs.get_by_debugname(seq).expect(seq).id;
    let block = (id.index() as u16).to_be_bytes().repeat(4);
    body.windows(block.len()).any(|w| w == block)
}

/// 2011 (YouTube oTPMnfr0y1g, 2011-06-14, 27.8 s and 36.2 s; UaT2VrLMxcI, 2010-11-17, 17.3 s;
/// UnBlX0LVujQ, 2011-07-01, 66.2 s): the ring is empty when the new map shows, then the player
/// fades in. The client reads nothing between the new map and its end of loading, so the hidden
/// first frame of the appear animation has to come in the same tick as the map: a tick later, a
/// client that loads faster than a tick shows the player standing there first.
#[test]
fn the_traveller_arrives_hidden() {
    runner::on_loaded_engine(|engine| {
        let mut client = player(engine, "ringe");
        give(engine, &client, "worn", 3, "dramen_staff");
        let (loc, x, z) = AIR_RING;
        engine.harness_telejump(client.pid, x, 0, z - 1);
        engine.tick();
        client.packets();
        client.op_loc(1, x, z, TypeId::from_int(loc));
        for _ in 0..10 {
            engine.tick();
            let packets = client.packets();
            if at(engine, &client) != MAIN {
                continue;
            }
            let place = |prot: u16| packets.iter().position(|(op, _)| *op == prot);
            let map = place(ServerProt::RebuildNormal as u16).expect("the new map");
            let info = place(ServerProt::PlayerInfo as u16).expect("the player info");
            assert!(map < info, "the map comes first");
            assert!(
                plays(engine, &packets[info].1, "human_fairy_appear"),
                "the appear animation comes with the map"
            );
            return;
        }
        panic!("never arrived");
    });
}

#[test]
fn four_codes_and_the_certificate_reach_the_resistance_hq() {
    runner::on_loaded_engine(|engine| {
        let mut client = player(engine, "ringc");
        give(engine, &client, "worn", 3, "dramen_staff");
        give(engine, &client, "inv", 0, "fairytale2_nuffs_certificate");
        for code in [AIR, DLR, DJQ] {
            dial(engine, &mut client, code);
        }
        dial(engine, &mut client, AJS);
        assert_eq!(at(engine, &client), (2254, 4426));
    });
}
