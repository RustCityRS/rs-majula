//! Slayer experience is a number for each monster, not a tenth of its life points. The numbers,
//! in tenths, are in `slayer_xp_647.sources.tsv`, each with the May 2011 page it comes from, and
//! every monster a task counts has one or a reason there why it gives none.
//!
//! ```text
//! cargo test -p rs-pack --test slayer_xp_647
//! ```
#![cfg(all(since_647, before_742))]

use std::collections::HashMap;
use std::fs;
use std::path::Path;

/// `npc`, experience, status, page and note.
fn sources() -> Vec<Vec<&'static str>> {
    include_str!("slayer_xp_647.sources.tsv")
        .lines()
        .filter(|line| !line.starts_with('#') && !line.starts_with("npc\t"))
        .map(|line| line.split('\t').collect())
        .collect()
}

fn slayer_enum(name: &str) -> HashMap<String, u32> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../content/647/scripts/skill_slayer/configs/slayer.enum");
    let text = fs::read_to_string(path).expect("slayer.enum");
    text.lines()
        .skip_while(|line| *line != format!("[{name}]"))
        .skip(1)
        .take_while(|line| !line.starts_with('['))
        .filter_map(|line| line.strip_prefix("val=")?.split_once(','))
        .map(|(npc, value)| (npc.to_string(), value.parse().expect("a number")))
        .collect()
}

#[test]
fn slayer_experience_is_the_monster_s_own() {
    let xp = slayer_enum("slayer_npc_xp");
    let mut wrong = Vec::new();
    for row in sources() {
        let (npc, want) = (row[0], row[1].parse::<u32>().ok());
        if xp.get(npc).copied() != want {
            wrong.push(format!("{npc} should give {}", row[1]));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn every_task_monster_gives_experience_or_says_why_not() {
    let xp = slayer_enum("slayer_npc_xp");
    let none: Vec<&str> = sources()
        .iter()
        .filter(|row| row[1] == "none" && row.get(4).is_some_and(|why| !why.is_empty()))
        .map(|row| row[0])
        .collect();
    let mut silent: Vec<String> = slayer_enum("slayer_npc_task")
        .into_keys()
        .filter(|npc| xp.get(npc).is_none_or(|&value| value == 0) && !none.contains(&npc.as_str()))
        .collect();
    silent.sort();
    assert!(silent.is_empty(), "no experience: {}", silent.join(", "));
}
