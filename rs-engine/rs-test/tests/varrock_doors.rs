//! Varrock's cache-786 doors that had no door category (play-test on #83: the
//! Blue Moon Inn bedroom door answered "Nothing interesting happens." and
//! shut Hector's chest in).
//!
//! `door_24375`/`door_24376` (open/closed) and `door_24378`/
//! `fai_varrock_door_open_taller` (open, taller, closed) are plain doors. The
//! generic `[oploc1,_door_closed]` and `[oploc1,_door_opened]` in
//! `doors/scripts/doors.rs2` run for a loc's `category`, and these four had
//! none, so op 1 fell through to the default message.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_test::runner;
use rs_ver::TypeId;
use std::fs;

/// The closed and open halves of each pair, as named in `pack/loc.pack`.
const PAIRS: [(&str, &str); 2] = [
    ("door_24376", "door_24375"),
    ("door_24378", "fai_varrock_door_open_taller"),
];

/// Every map square that holds a Varrock door of these types, which the
/// sweep of the Varrock squares l49-51_53-54 (and l50_52, south of the wall)
/// found; the squares themselves are scanned below.
const SQUARES: [(u16, u16); 7] = [
    (49, 53),
    (49, 54),
    (50, 52),
    (50, 53),
    (50, 54),
    (51, 53),
    (51, 54),
];

fn content(file: &str) -> String {
    let path = format!(
        "{}/../../{}/{file}",
        env!("CARGO_MANIFEST_DIR"),
        rs_pack::CONTENT_DIR
    );
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn loc_id(name: &str) -> u16 {
    content("pack/loc.pack")
        .lines()
        .find_map(|l| l.split_once('=').filter(|(_, n)| *n == name))
        .and_then(|(id, _)| id.parse().ok())
        .unwrap_or_else(|| panic!("647 has no loc {name}"))
}

/// A door placed on the Varrock squares: its level, tile and loc name.
struct Door {
    level: u8,
    x: u16,
    z: u16,
    name: &'static str,
}

fn varrock_doors() -> Vec<Door> {
    let mut doors = Vec::new();
    for (mx, mz) in SQUARES {
        let map = content(&format!("maps/l{mx}_{mz}.jm2"));
        for line in map.lines() {
            let Some((at, rest)) = line.split_once(": ") else {
                continue;
            };
            let name = rest.split(' ').next().unwrap_or("");
            let Some(name) = PAIRS
                .iter()
                .flat_map(|(closed, open)| [*closed, *open])
                .find(|n| *n == name)
            else {
                continue;
            };
            let mut it = at.split(' ').map(|v| v.parse::<u16>().expect("jm2 number"));
            let (level, x, z) = (it.next().unwrap(), it.next().unwrap(), it.next().unwrap());
            doors.push(Door {
                level: level as u8,
                x: mx * 64 + x,
                z: mz * 64 + z,
                name,
            });
        }
    }
    doors
}

fn loc_here(engine: &Engine, name: &str, level: u8, x: u16, z: u16) -> bool {
    engine
        .zones
        .zone(x, level, z)
        .and_then(|zone| zone.get_loc(x, z, TypeId::from(loc_id(name))))
        .is_some()
}

fn visitor(engine: &mut Engine, name: &str, level: u8, x: u16, z: u16) -> HarnessClient {
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    engine.cycle();
    engine.harness_telejump(client.pid, x, level, z);
    for _ in 0..4 {
        engine.cycle();
    }
    client.packets();
    client
}

fn said(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) -> Vec<String> {
    let mut said = Vec::new();
    for _ in 0..ticks {
        engine.cycle();
        said.extend(
            HarnessClient::game_messages(&client.packets())
                .into_iter()
                .map(|(_, t)| t),
        );
    }
    said
}

#[test]
fn every_varrock_door_of_these_types_answers_op1_by_swinging() {
    runner::on_loaded_engine(|engine| {
        let doors = varrock_doors();
        // The four door locs are placed 28 times in these squares (5 in
        // l49_53, 1 in l50_52, 21 in l50_53, 1 in l50_54).
        assert_eq!(doors.len(), 28);
        let mut failures = Vec::new();
        for d in &doors {
            let (closed, open) = PAIRS
                .iter()
                .find(|(c, o)| d.name == *c || d.name == *o)
                .unwrap();
            let other = if d.name == *closed { open } else { closed };
            let mut client = visitor(engine, "doorman", d.level, d.x, d.z);
            client.op_loc(1, d.x, d.z, TypeId::new(loc_id(d.name)));
            let said = said(engine, &mut client, 3);
            let swung = !loc_here(engine, d.name, d.level, d.x, d.z)
                && (d.x - 1..=d.x + 1)
                    .any(|x| (d.z - 1..=d.z + 1).any(|z| loc_here(engine, other, d.level, x, z)));
            if !swung {
                failures.push(format!(
                    "{} at {},{},{}: said {said:?}",
                    d.name, d.level, d.x, d.z
                ));
            }
        }
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    });
}

#[test]
fn the_blue_moon_inn_bedroom_door_lets_pirates_treasures_chest_be_reached() {
    runner::on_loaded_engine(|engine| {
        // door_24376 on the east edge of 3222,3395 (level 1); piratechest in
        // the south-west room at 3219,3396; the landing is east of the door.
        let (door, chest) = ((3222, 3395), (3219, 3396));
        assert!(loc_here(engine, "door_24376", 1, door.0, door.1));
        let mut client = visitor(engine, "pirate", 1, 3223, 3395);
        client.op_loc(1, chest.0, chest.1, TypeId::new(loc_id("piratechest")));
        let before = said(engine, &mut client, 3);
        assert!(
            before.iter().any(|m| m == "I can't reach that!"),
            "the shut door should block the chest: {before:?}"
        );
        client.op_loc(1, door.0, door.1, TypeId::new(loc_id("door_24376")));
        said(engine, &mut client, 3);
        assert!(
            (3221..=3224).any(|x| (3394..=3396).any(|z| loc_here(engine, "door_24375", 1, x, z))),
            "the door should be open"
        );
        client.op_loc(1, chest.0, chest.1, TypeId::new(loc_id("piratechest")));
        let after = said(engine, &mut client, 12);
        assert!(
            !after.iter().any(|m| m == "I can't reach that!"),
            "{after:?}"
        );
    });
}
