//! Cache-786 doors outside Varrock that had no door category, so op 1 fell
//! through to "Nothing interesting happens." (the generic
//! `[oploc1,_door_closed]` and `[oploc1,_door_opened]` in
//! `doors/scripts/doors.rs2` run for a loc's `category`).
//!
//! Found by a sweep of every loc placed in `maps/l*.jm2` whose config has op 1
//! "Open" and no handler. These are the plain single doors that have a
//! closed/open partner in the cache. Handelmort Mansion's inner doors
//! (`area_ardougne_door1_closed`) blocked Tribal Totem: "go through the west
//! door" (wiki, Tribal Totem, revid 559080, 2011-05-21).

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_test::runner;
use rs_ver::TypeId;
use std::fs;

/// The closed and open halves of each pair, as named in `pack/loc.pack`.
const PAIRS: [(&str, &str); 8] = [
    ("area_ardougne_door1_closed", "door_34808"),
    ("viking_fur_door", "viking_fur_door_open"),
    (
        "dwarf_keldagrim_door_interior_poor",
        "dwarf_keldagrim_door_interior_poor_open",
    ),
    (
        "dwarf_keldagrim_door_interior",
        "dwarf_keldagrim_door_interior_open",
    ),
    ("dwarf_keldagrim_door", "dwarf_keldagrim_door_open"),
    (
        "dwarf_keldagrim_door_poor",
        "dwarf_keldagrim_door_poor_open",
    ),
    (
        "dwarf_keldagrim_door_ornate",
        "dwarf_keldagrim_door_ornate_open",
    ),
    (
        "dwarf_keldagrim_door_palace",
        "dwarf_keldagrim_door_palace_open",
    ),
];

/// Handelmort Mansion's `area_ardougne_door1_closed` placements: the west
/// door of Tribal Totem (2639,3322), the door beside it, and the three on the
/// upper floor, one of which shuts the chest room (the chest is at
/// 2636,3324, level 1).
const HANDELMORT: [(u8, u16, u16); 5] = [
    (0, 2629, 3322),
    (0, 2639, 3322),
    (1, 2632, 3321),
    (1, 2634, 3319),
    (1, 2637, 3321),
];

fn content_dir() -> String {
    format!(
        "{}/../../{}",
        env!("CARGO_MANIFEST_DIR"),
        rs_pack::CONTENT_DIR
    )
}

fn loc_id(name: &str) -> u16 {
    let path = format!("{}/pack/loc.pack", content_dir());
    fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{path}: {e}"))
        .lines()
        .find_map(|l| l.split_once('=').filter(|(_, n)| *n == name))
        .and_then(|(id, _)| id.parse().ok())
        .unwrap_or_else(|| panic!("647 has no loc {name}"))
}

/// A door of these types placed in the world: its level, tile and loc name.
struct Door {
    level: u8,
    x: u16,
    z: u16,
    name: &'static str,
}

fn placed_doors() -> Vec<Door> {
    let dir = format!("{}/maps", content_dir());
    let mut files: Vec<_> = fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("{dir}: {e}"))
        .map(|e| e.expect("dir entry").path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with('l') && n.ends_with(".jm2"))
        })
        .collect();
    files.sort();
    let mut doors = Vec::new();
    for path in files {
        let stem = path.file_stem().and_then(|s| s.to_str()).expect("name");
        let (mx, mz) = stem[1..].split_once('_').expect("l<x>_<z>");
        let (mx, mz): (u16, u16) = (mx.parse().expect("x"), mz.parse().expect("z"));
        let map = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path:?}: {e}"));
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

/// Op 1 on the door at `level,x,z` swaps it for its other half beside it.
/// Returns what was said when it did not.
fn swings(engine: &mut Engine, name: &str, level: u8, x: u16, z: u16) -> Result<(), String> {
    let (closed, open) = PAIRS
        .iter()
        .find(|(c, o)| name == *c || name == *o)
        .expect("a door of these types");
    let other = if name == *closed { open } else { closed };
    let mut client = visitor(engine, "doorman", level, x, z);
    client.op_loc(1, x, z, TypeId::new(loc_id(name)));
    let said = said(engine, &mut client, 3);
    let swung = !loc_here(engine, name, level, x, z)
        && (x - 1..=x + 1).any(|x| (z - 1..=z + 1).any(|z| loc_here(engine, other, level, x, z)));
    if swung {
        Ok(())
    } else {
        Err(format!("{name} at {level},{x},{z}: said {said:?}"))
    }
}

#[test]
fn every_placed_door_of_these_types_answers_op1_by_swinging() {
    runner::on_loaded_engine(|engine| {
        let doors = placed_doors();
        // 33 + 2 area_ardougne_door1_closed/door_34808, 21 + 1 viking_fur_door,
        // and the Keldagrim doors (3, 5, 2, 11 + 3, 5, 16).
        assert_eq!(doors.len(), 102);
        let failures: Vec<String> = doors
            .iter()
            .filter_map(|d| swings(engine, d.name, d.level, d.x, d.z).err())
            .collect();
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    });
}

#[test]
fn handelmort_mansions_doors_open_for_tribal_totem() {
    runner::on_loaded_engine(|engine| {
        let mut failures = Vec::new();
        for (level, x, z) in HANDELMORT {
            assert!(
                loc_here(engine, "area_ardougne_door1_closed", level, x, z),
                "no Ardougne door at {level},{x},{z}"
            );
            if let Err(why) = swings(engine, "area_ardougne_door1_closed", level, x, z) {
                failures.push(why);
            }
        }
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    });
}
