//! An obj that can be worn and whose cache op says Wield or Wear has a script
//! for that op.
//!
//! `[opheld2,_]` equips anything whose op2 is clicked. An obj that carries the
//! op elsewhere needs a trigger of its own, or the click does nothing at all.
//! The lost-head events' handles and broken tools (op1) are meant to be refused,
//! whatever their cache op says: see [`REFUSED`].
//!
//! ```text
//! cargo test -p rs-pack --test wield_ops_647
//! ```

#![cfg(all(since_647, before_742))]

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

/// Not wieldable in 2011: "Broken pickaxe" (mirror revid 523373, 2011-03-07) "equipable = No";
/// "Pickaxe handle" (547137, 2011-05-22) "once removed, could not be re-equipped". The hatchets'
/// are the same event's counterparts.
const REFUSED: &[&str] = &[
    "macro_broken_adamant_hatchet",
    "macro_broken_adamant_pickaxe",
    "macro_broken_black_hatchet",
    "macro_broken_bronze_hatchet",
    "macro_broken_bronze_pickaxe",
    "macro_broken_dragon_hatchet",
    "macro_broken_iron_hatchet",
    "macro_broken_iron_pickaxe",
    "macro_broken_mithril_hatchet",
    "macro_broken_mithril_pickaxe",
    "macro_broken_rune_hatchet",
    "macro_broken_rune_pickaxe",
    "macro_broken_steel_hatchet",
    "macro_broken_steel_pickaxe",
    "macro_hatchethandle",
    "macro_hatchethandle_dragon",
    "macro_pickaxehandle",
];

fn files(dir: &Path, ext: &str, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            files(&path, ext, out);
        } else if path.extension().and_then(|e| e.to_str()) == Some(ext) {
            out.push(path);
        }
    }
}

fn lines(scripts: &Path, ext: &str) -> Vec<String> {
    let mut paths = Vec::new();
    files(scripts, ext, &mut paths);
    paths
        .iter()
        .flat_map(|path| {
            String::from_utf8_lossy(&fs::read(path).unwrap())
                .lines()
                .map(|l| l.trim().to_string())
                .collect::<Vec<_>>()
        })
        .collect()
}

#[test]
fn every_wield_and_wear_op_has_a_script_or_is_refused() {
    let scripts = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/647/scripts");

    // `[opheld<n>,<subject>]`, whatever follows on the line.
    let triggers: HashSet<String> = lines(&scripts, "rs2")
        .iter()
        .filter_map(|l| l.strip_prefix("[opheld")?.split_once(']'))
        .map(|(header, _)| header.to_string())
        .collect();
    assert!(triggers.contains("2,_"), "the op2 catch-all is gone");

    let mut objs: HashMap<String, HashMap<String, String>> = HashMap::new();
    let mut name = String::new();
    for line in lines(&scripts, "obj") {
        if let Some(header) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            name = header.to_string();
        } else if let Some((key, value)) = line.split_once('=') {
            objs.entry(name.clone())
                .or_default()
                .insert(key.to_string(), value.to_string());
        }
    }

    let mut missing = Vec::new();
    for (obj, keys) in &objs {
        if !keys.contains_key("wearpos") {
            continue;
        }
        let category = keys.get("category");
        for op in [1, 3, 4, 5] {
            let Some(word) = keys.get(&format!("iop{op}")) else {
                continue;
            };
            if word != "Wield" && word != "Wear" {
                continue;
            }
            let own = triggers.contains(&format!("{op},{obj}"));
            let by_category = category.is_some_and(|c| triggers.contains(&format!("{op},_{c}")));
            if !own && !by_category {
                missing.push(format!("{obj}: iop{op}={word}"));
            }
        }
    }
    missing.sort();
    assert!(objs.len() > 10_000, "only {} objs read", objs.len());
    let refused: Vec<String> = REFUSED.iter().map(|o| format!("{o}: iop1=Wield")).collect();
    assert_eq!(
        missing, refused,
        "without a script, against those 2011 refused"
    );
}
