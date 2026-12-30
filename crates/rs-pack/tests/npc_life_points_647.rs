//! An npc that can be attacked has life points, or is a known gap.
//!
//! An npc without a `hitpoints=` line gets the engine's default of 1 and dies at the first point
//! of damage. In December 2026 half the monsters on the map did: Kurasks, Bloodvelds, Hill Giants,
//! Abyssal demons.
//!
//! For every npc that the map or a script puts in the world this looks for an Attack option, its
//! own or that of a form it takes (`multinpc`), and for the `hitpoints=` line of the npc that
//! stands there: the engine reads the life points of the npc that was placed, not of the form a
//! player sees. What has none must be in `npc_life_points_647.known.tsv` with a reason. The test
//! also fails when a listed npc has its life points, so the list only shrinks.
//!
//! Two `hitpoints=` lines are a fault too: two branches that each added one merge without a conflict.
//!
//! The line is needed, not proof that 2011 had this number.
//!
//! ```text
//! cargo test -p rs-pack --test npc_life_points_647
//! ```

#![cfg(all(since_647, before_742))]

#[path = "support/npcs_placed_647.rs"]
mod npcs_placed;

use npcs_placed::{Sections, placed, sections, words};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

const KNOWN: &str = "tests/npc_life_points_647.known.tsv";

fn value<'a>(npcs: &'a Sections, npc: &str, key: &str) -> Option<&'a str> {
    let (_, value) = npcs[npc].iter().find(|(k, _)| k == key)?;
    Some(value)
}

fn has_attack(npcs: &Sections, npc: &str) -> bool {
    npcs[npc]
        .iter()
        .any(|(k, v)| k.len() == 3 && k.starts_with("op") && v.eq_ignore_ascii_case("attack"))
}

/// The npc itself or a form it takes can be attacked.
fn attackable(npcs: &Sections, npc: &str) -> bool {
    has_attack(npcs, npc)
        || npcs[npc]
            .iter()
            .filter(|(k, _)| k.starts_with("multi"))
            .flat_map(|(_, v)| words(v))
            .any(|form| npcs.contains_key(form) && has_attack(npcs, form))
}

#[test]
fn attackable_npcs_in_the_world_have_life_points() {
    let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/647");
    let npcs = sections(&content.join("scripts"), "npc");
    let mut without = BTreeMap::new();
    let mut faults = Vec::new();
    let mut seen = 0;
    for npc in placed(&content, &npcs) {
        if !npcs.contains_key(&npc) || !attackable(&npcs, &npc) {
            continue;
        }
        seen += 1;
        let lines = npcs[&npc].iter().filter(|(k, _)| k == "hitpoints").count();
        if lines > 1 {
            faults.push(format!("{npc}: {lines} hitpoints= lines; keep one"));
        }
        let points = value(&npcs, &npc, "hitpoints").map(|v| v.parse::<u16>().unwrap());
        if points.is_none_or(|points| points == 0) {
            let name = value(&npcs, &npc, "name").unwrap_or("no name").to_string();
            let level = value(&npcs, &npc, "vislevel").unwrap_or("none").to_string();
            without.insert(npc, format!("{name}, level {level}"));
        }
    }
    assert!(seen > 1500, "only {seen} attackable npcs in the world read");

    for row in fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(KNOWN))
        .unwrap()
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let (npc, reason) = row.split_once('\t').unwrap_or_default();
        assert!(!reason.is_empty(), "{KNOWN}: want npc, reason: {row:?}");
        if without.remove(npc).is_none() {
            faults.push(format!(
                "{npc}: has its life points, or cannot be attacked in the world; remove its row \
                 from {KNOWN}"
            ));
        }
    }
    for (npc, what) in without {
        faults.push(format!(
            "{npc} ({what}): no life points, dies at one damage"
        ));
    }
    assert!(
        faults.is_empty(),
        "{} faults (hitpoints= is in life points, ten to an old hitpoint; the number needs a \
         source of 2011 or a marked stand-in):\n  {}",
        faults.len(),
        faults.join("\n  ")
    );
}
