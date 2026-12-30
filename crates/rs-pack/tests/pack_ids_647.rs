//! Every id in `content/647/pack` names one thing, and every name has one id.
//!
//! Two branches that each take the next free id of a pack merge without a
//! conflict when their lines land apart, and the later line silently takes the
//! id from the earlier one.
//!
//! `interface.pack` lists an interface as `4=name` and its components as
//! `4:1=com_1`: a component's name only has to be unique in its interface.
//!
//! ```text
//! cargo test -p rs-pack --test pack_ids_647
//! ```

#![cfg(all(since_647, before_742))]

use std::collections::HashMap;
use std::fs;
use std::path::Path;

#[test]
fn pack_ids_and_names_are_unique() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/647/pack");
    let mut packs = 0;
    let mut repeats = Vec::new();
    for entry in fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "pack") {
            continue;
        }
        packs += 1;
        let file = path.file_name().unwrap().to_string_lossy().into_owned();
        let text = fs::read_to_string(&path).unwrap();
        let mut ids = HashMap::new();
        let mut names = HashMap::new();
        for line in text.lines() {
            let Some((id, name)) = line.split_once('=') else {
                continue;
            };
            if let Some(first) = ids.insert(id, name) {
                repeats.push(format!("{file}: id {id} is both {first} and {name}"));
            }
            // The interface a component belongs to; empty everywhere else.
            let parent = id.split_once(':').map_or("", |(parent, _)| parent);
            if let Some(first) = names.insert((parent, name), id) {
                repeats.push(format!("{file}: {name} has ids {first} and {id}"));
            }
        }
    }
    assert!(packs > 0, "no packs in {}", dir.display());
    repeats.sort();
    assert!(
        repeats.is_empty(),
        "{} repeats:\n{}",
        repeats.len(),
        repeats.join("\n")
    );
}
