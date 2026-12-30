//! Every spell of the modern spellbook (interface `magic`) that the client
//! offers has a script behind it.
//!
//! A spell button is a component whose `onload` is `magic_init`. A click on
//! one with no trigger does nothing at all, which is how Wind Rush (sb49),
//! the level 1 spell of 2011, went unnoticed. A combat spell (op1
//! "Autocast") needs all of Autocast (`if_button`), "Cast" on an npc
//! (`apnpct`) and, where the target mask has players, on a player
//! (`applayert`).
//!
//! ```text
//! cargo test -p rs-pack --test magic_spell_triggers_647
//! ```

#![cfg(since_647)]

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

/// Spells with no script yet, each with why.
const UNBUILT: &[(&str, &str)] = &[
    (
        "teleport_to_your_house",
        "Construction houses are not built",
    ),
    ("com_56", "Magic Dart is not built"),
    ("wind_surge", "the surge spells are not built"),
    ("water_surge", "the surge spells are not built"),
    ("earth_surge", "the surge spells are not built"),
    ("fire_surge", "the surge spells are not built"),
    ("teleport_block", "Teleport Block is not built"),
];

fn content(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../content/647")
        .join(path)
}

/// `(trigger, component)` for every `[trigger,magic:component]` script.
fn triggers(dir: &Path, out: &mut HashSet<(String, String)>) {
    for entry in fs::read_dir(dir).expect("readable content dir").flatten() {
        let path = entry.path();
        if path.is_dir() {
            triggers(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs2") {
            for line in fs::read_to_string(&path).expect("script").lines() {
                let header = line.strip_prefix('[').and_then(|l| l.split_once(']'));
                if let Some((trigger, component)) =
                    header.and_then(|(h, _)| h.split_once(",magic:"))
                {
                    out.insert((trigger.to_string(), component.to_string()));
                }
            }
        }
    }
}

#[test]
fn every_spell_in_the_modern_spellbook_has_its_triggers() {
    let interface = fs::read_to_string(content("interfaces/magic.if3")).expect("magic.if3");
    let mut found = HashSet::new();
    triggers(&content("scripts"), &mut found);

    let mut spells = 0;
    let mut missing = Vec::new();
    let mut built = Vec::new();
    for section in interface.split("\n[") {
        let Some((name, body)) = section.split_once("]\n") else {
            continue;
        };
        let value = |key: &str| body.lines().find_map(|l| l.strip_prefix(key));
        if !value("onload=").is_some_and(|v| v.starts_with("magic_init(")) {
            continue;
        }
        spells += 1;
        let has = |trigger: &str| found.contains(&(trigger.to_string(), name.to_string()));
        if UNBUILT.iter().any(|(spell, _)| *spell == name) {
            if found.iter().any(|(_, component)| component == name) {
                built.push(name.to_string());
            }
            continue;
        }
        if !found.iter().any(|(_, component)| component == name) {
            missing.push(format!("{name}: no trigger"));
        } else if value("op1=") == Some("Autocast") {
            let mask = value("targetmask=").unwrap_or_default();
            let mut needed = vec!["if_button"];
            if mask.contains("npc") {
                needed.push("apnpct");
            }
            if mask.contains("player") {
                needed.push("applayert");
            }
            for trigger in needed.into_iter().filter(|t| !has(t)) {
                missing.push(format!("{name}: no [{trigger},magic:{name}]"));
            }
        }
    }
    assert!(spells > 60, "the spellbook was read: {spells} spells");
    assert!(missing.is_empty(), "spells that do nothing: {missing:#?}");
    assert!(built.is_empty(), "built now, take off UNBUILT: {built:?}");
}
