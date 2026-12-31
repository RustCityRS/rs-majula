//! No npc shows the examine text of a loc.
//!
//! Examine texts were once copied by numeric id from other revisions, where the id is something
//! else: jail guards showed the texts of trees, miners those of fishing spots. A text that a loc
//! also has, under no loc of the npc's own name, is such a copy unless the pair is generic
//! (`SHARED_NAMES`) or listed in `KNOWN`. `KNOWN` only shrinks: a row that no longer applies
//! fails.
//!
//! ```text
//! cargo test -p rs-pack --test npc_examines_647
//! ```

#![cfg(all(since_647, before_742))]

#[path = "support/npcs_placed_647.rs"]
#[allow(dead_code)]
mod npcs_placed;

use npcs_placed::sections;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// Npcs that are scenery: the loc of the same thing may carry another name.
const SHARED_NAMES: [&str; 2] = ["fishing spot", "barricade"];

/// Not copies by id: the Fire Warrior's is Lost City's own, and the ghost shares one word with a
/// tomb.
const KNOWN: [&str; 2] = ["ikov_firewarrior", "zamorakghost"];

fn value<'a>(keys: &'a [(String, String)], key: &str) -> Option<&'a str> {
    keys.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
}

/// A name in lower case without its colour tags.
fn plain(name: &str) -> String {
    let mut out = String::new();
    let mut tag = false;
    for c in name.chars() {
        match c {
            '<' => tag = true,
            '>' => tag = false,
            _ if !tag => out.extend(c.to_lowercase()),
            _ => {}
        }
    }
    out
}

#[test]
fn no_npc_has_the_examine_text_of_a_loc() {
    let scripts = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/647/scripts");
    let mut locs: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (_, loc) in sections(&scripts, "loc") {
        if let Some(desc) = value(&loc, "desc") {
            let name = plain(value(&loc, "name").unwrap_or_default());
            locs.entry(desc.to_string()).or_default().insert(name);
        }
    }
    let mut copied = BTreeSet::new();
    for (debugname, npc) in sections(&scripts, "npc") {
        let (Some(name), Some(desc)) = (value(&npc, "name"), value(&npc, "desc")) else {
            continue;
        };
        let name = plain(name);
        if SHARED_NAMES.contains(&name.as_str()) {
            continue;
        }
        if locs.get(desc).is_some_and(|names| !names.contains(&name)) {
            copied.insert(debugname);
        }
    }
    let known: BTreeSet<String> = KNOWN.iter().map(|k| k.to_string()).collect();
    let new: Vec<_> = copied.difference(&known).collect();
    let stale: Vec<_> = known.difference(&copied).collect();
    assert!(new.is_empty(), "npcs with a loc's examine text: {new:?}");
    assert!(stale.is_empty(), "remove from KNOWN: {stale:?}");
}
