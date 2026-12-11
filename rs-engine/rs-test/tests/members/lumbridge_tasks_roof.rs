//! Lumbridge Castle's roof: "Master of All I Survey" (64) by every way up from the ground floor,
//! and "Raise the Roof" (65) by the flag (flag_37335, l50_50 level 3 local 10,18).
//! Sources: 2011 wiki "Lumbridge Castle" revid 541240 (2011-05-08) and "Lumbridge Achievements"
//! revid 541288 (2011-05-21). The ways up are cache 786's map l50_50: the west stairs (36773,
//! 36774, local 4,7), the north-west stairs (36776, 36777, local 4,29) and the only loc onto level
//! 3, the ladder 36771 (level 2, local 7,23).

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_protocol::network::game::server_prot::ServerProt;
use rs_test::runner;
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

fn login(engine: &mut Engine, name: &str, x: u16, level: u8, z: u16) -> HarnessClient {
    engine.harness_reset();
    let mut client = engine
        .harness_login_returning_at(name, 3222, 3218)
        .expect("login");
    engine.harness_telejump(client.pid, x, level, z);
    for _ in 0..10 {
        engine.cycle();
    }
    client.packets();
    client
}

fn tick_said(engine: &mut Engine, client: &mut HarnessClient, n: usize) -> Vec<String> {
    let mut said = Vec::new();
    for _ in 0..n {
        engine.cycle();
        said.extend(
            HarnessClient::game_messages(&client.packets())
                .into_iter()
                .map(|(_, t)| t),
        );
    }
    said
}

fn completed(said: &[String], task: &str) -> bool {
    rs_test::talk::completed(said, task)
}

fn at(engine: &Engine, client: &HarnessClient) -> (u16, u8, u16) {
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    (c.x(), c.y(), c.z())
}

/// Ops each (op, x, z, loc) in turn from wherever the last one left the player (the player paths
/// to it, as a click does) and gives back everything said and where the player ends.
fn route(
    engine: &mut Engine,
    name: &str,
    start: (u16, u8, u16),
    steps: &[(u8, u16, u16, i32)],
) -> (Vec<String>, (u16, u8, u16)) {
    let mut client = login(engine, name, start.0, start.1, start.2);
    let mut said = Vec::new();
    for &(op, x, z, loc) in steps {
        client.op_loc(op, x, z, TypeId::from_int(loc));
        said.extend(tick_said(engine, &mut client, 40));
    }
    let end = at(engine, &client);
    (said, end)
}

const ROOF_LADDER: (u8, u16, u16, i32) = (1, 3207, 3223, 36771);

/// The west stairs from the ground floor's west hall, up two floors, along the bank floor to the
/// roof ladder.
#[test]
fn the_west_stairs_then_the_roof_ladder_complete_master_of_all_i_survey() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (said, end) = route(
            engine,
            "roof_west",
            (3208, 0, 3210),
            &[(1, 3204, 3207, 36773), (2, 3204, 3207, 36774), ROOF_LADDER],
        );
        assert_eq!(end.1, 3, "on the roof: {end:?} {said:?}");
        assert!(
            completed(&said, "Master of All I Survey"),
            "{end:?} {said:?}"
        );
    });
}

/// The north-west stairs, up two floors, then the roof ladder.
#[test]
fn the_north_west_stairs_then_the_roof_ladder_complete_master_of_all_i_survey() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (said, end) = route(
            engine,
            "roof_nw",
            (3209, 0, 3228),
            &[(1, 3204, 3229, 36776), (2, 3204, 3229, 36777), ROOF_LADDER],
        );
        assert_eq!(end.1, 3, "on the roof: {end:?} {said:?}");
        assert!(
            completed(&said, "Master of All I Survey"),
            "{end:?} {said:?}"
        );
    });
}

/// The roof ladder from the bank's customer side (south of the booths) and from each open tile of
/// the rampart walk north of it: the ladder sits in the bank's north wall (l50_50 level 2: wall at
/// local 7,23 rotation 3) and is climbed from the north (forceapproach east, rotation 3). The
/// bankers' side (z 3222) is not a player's tile. The delta is from the player's tile, so the
/// climb lands on the roof whichever way the player came.
#[test]
fn the_roof_ladder_from_any_side_completes_master_of_all_i_survey() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let sides: Vec<(u16, u16)> = [
            (3207, 3219),
            (3205, 3220),
            (3207, 3224),
            (3206, 3225),
            (3209, 3224),
            (3207, 3226),
        ]
        .into_iter()
        .filter(|&(x, z)| !rsmod::is_flagged(x, z, 2, 0x100 | 0x200000))
        .collect();
        assert!(!sides.is_empty());
        for (i, (x, z)) in sides.into_iter().enumerate() {
            let (said, end) = route(engine, &format!("roof_side{i}"), (x, 2, z), &[ROOF_LADDER]);
            assert!(
                completed(&said, "Master of All I Survey"),
                "from {x},{z}: {end:?} {said:?}"
            );
        }
    });
}

/// Only the roof counts: the bank floor (level 2) does not.
#[test]
fn the_stairs_to_the_bank_floor_do_not_complete_master_of_all_i_survey() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (said, end) = route(
            engine,
            "roof_not",
            (3208, 0, 3210),
            &[(1, 3204, 3207, 36773), (2, 3204, 3207, 36774)],
        );
        assert_eq!(end.1, 2, "{end:?} {said:?}");
        assert!(!completed(&said, "Master of All I Survey"), "{said:?}");
    });
}

/// "Raise the Roof" (65): up the ladder, then Raise on the flag; the player calls out "All Hail
/// the Duke!" (revid 541240).
#[test]
fn raising_the_flag_on_the_castle_roof_completes_raise_the_roof() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (said, end) = route(
            engine,
            "roof_flag",
            (3207, 2, 3218),
            &[ROOF_LADDER, (1, 3210, 3218, 37335)],
        );
        assert!(completed(&said, "Raise the Roof"), "{end:?} {said:?}");
    });
}

/// The say comes 11 ticks after the winding starts, with the task's message (recordings of
/// 2011-05-08 and 2011-06-29, cited in lumbridge_flag.rs2).
#[test]
fn raising_the_flag_hails_the_duke_eleven_ticks_after_the_winding_starts() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "roof_hail", 3210, 3, 3217);
        client.op_loc(1, 3210, 3218, TypeId::from_int(37335));
        let (mut wound, mut task, mut hailed) = (None, None, None);
        for tick in 0..30 {
            engine.cycle();
            let packets = client.packets();
            // The flag's LOC_ANIM, within its zone's update: it ends in seq 9979, little-endian.
            if packets.iter().any(|(op, p)| {
                *op == ServerProt::UpdateZonePartialEnclosed as u16
                    && p.windows(2).any(|w| w == 9979u16.to_le_bytes())
            }) {
                wound = wound.or(Some(tick));
            }
            let said: Vec<String> = HarnessClient::game_messages(&packets)
                .into_iter()
                .map(|(_, t)| t)
                .collect();
            if completed(&said, "Raise the Roof") {
                task = Some(tick);
            }
            let hail = b"All Hail the Duke!";
            if packets
                .iter()
                .any(|(_, p)| p.windows(hail.len()).any(|w| w == hail))
            {
                hailed = hailed.or(Some(tick));
            }
        }
        let wound = wound.expect("the flag rises");
        assert_eq!(hailed, Some(wound + 11), "the say");
        assert_eq!(task, Some(wound + 11), "the task");
    });
}

/// Climbing to the roof alone does not raise the flag.
#[test]
fn the_roof_without_the_flag_does_not_complete_raise_the_roof() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (said, _) = route(engine, "roof_noflag", (3207, 2, 3218), &[ROOF_LADDER]);
        assert!(!completed(&said, "Raise the Roof"), "{said:?}");
    });
}
