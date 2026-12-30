//! Every row of 647's combat spell table names seqs and synths that exist, and
//! a spell with a splash sound in Lost City has a `sound_fail`.
//!
//! ```text
//! cargo test -p rs-pack --test magic_spells_647
//! ```

#![cfg(since_647)]

use std::collections::HashSet;
use std::fs;
use std::path::Path;

/// The rows content/291 gives a `sound_fail`. Its debuffs and the other spells
/// have none, and play their cast sound on a splash.
fn splashes(row: &str) -> bool {
    let element = ["wind", "water", "earth", "fire"].iter().any(|e| {
        ["strike", "bolt", "blast", "wave"]
            .iter()
            .any(|t| row == format!("magic_spell_{e}_{t}"))
    });
    element
        || row == "magic_spell_iban_blast"
        || row == "magic_spell_nezikchened"
        || ["saradomin_strike", "claws_of_guthix", "flames_of_zamorak"]
            .iter()
            .any(|g| row.starts_with(&format!("magic_spell_{g}")))
}

#[test]
fn every_spell_row_names_what_exists_and_has_its_splash_sound() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/647");
    let read = |p: &str| fs::read_to_string(root.join(p)).unwrap();
    let names = |pack: &str| -> HashSet<String> {
        read(pack)
            .lines()
            .filter_map(|l| l.split_once('=').map(|(_, n)| n.trim().to_string()))
            .collect()
    };
    let seqs = names("pack/seq.pack");
    let synths = names("pack/synth.pack");
    let table = read("scripts/skill_combat/configs/magic/magic_combat_spells.dbrow");

    let mut bad = Vec::new();
    let mut rows = Vec::new();
    let mut failing = HashSet::new();
    for line in table.lines().map(str::trim) {
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            rows.push(name.to_string());
            continue;
        }
        let Some((column, value)) = line.strip_prefix("data=").and_then(|l| l.split_once(','))
        else {
            continue;
        };
        let registry = match column {
            "anim" | "staffanim" => &seqs,
            "sound_success" | "sound_fail" | "sound_hit" => &synths,
            _ => continue,
        };
        let row = rows.last().expect("data before the first row");
        if column == "sound_fail" && value != "null" {
            failing.insert(row.clone());
        }
        if value != "null" && !registry.contains(value) {
            bad.push(format!("{row}: {column} {value} does not exist"));
        }
    }
    for row in &rows {
        if splashes(row) && !failing.contains(row) {
            bad.push(format!("{row}: no sound_fail"));
        }
    }
    assert!(rows.len() > 30, "only {} rows read", rows.len());
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
