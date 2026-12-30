//! A master gives only tasks that can be finished: some placed npc counts for every task in a
//! weight table. Tasks without one are listed below and must stay out of the tables.
//!
//! ```text
//! cargo test -p rs-pack --test slayer_task_monsters_647
//! ```

#![cfg(all(since_647, before_742))]

#[path = "support/npcs_placed_647.rs"]
mod npcs_placed;

use npcs_placed::{Sections, placed, sections, words};
use std::collections::{BTreeSet, HashSet};
use std::fs;
use std::path::Path;

/// Tasks of `enum_1563` that no placed npc counts for.
const UNCOVERED: &[(u32, &str)] = &[
    (3, "Rats: no master gives it in May 2011"),
    (61, "Wall beasts"),
    (67, "Mogres"),
    (74, "Mutated zygomites"),
    (86, "Terror dogs: cutscene only"),
    (87, "Molanisks"),
    (
        102,
        "Volcanic creatures: not in the May 2011 assignment table",
    ),
    (103, "Jungle strykewyrms: not placed"),
    (104, "Desert strykewyrms: not placed"),
    (105, "Ice strykewyrms: not placed"),
];

/// Tasks with a placed npc that no player can reach.
const UNREACHABLE: &[(u32, &str)] = &[(33, "Werewolves: God Wars Dungeon has no entrance")];

fn values<'a>(configs: &'a Sections, name: &str) -> impl Iterator<Item = (&'a str, &'a str)> {
    configs[name]
        .iter()
        .filter(|(key, _)| key == "val")
        .map(|(_, value)| value.split_once(',').unwrap())
}

/// The task ids of the `case` lines of every master's weight proc.
fn given(scripts: &Path) -> BTreeSet<u32> {
    let mut out = BTreeSet::new();
    for file in ["masters.rs2", "turael.rs2"] {
        let text = fs::read_to_string(scripts.join("skill_slayer/scripts").join(file)).unwrap();
        let mut in_weights = false;
        for line in text.lines().map(str::trim) {
            if line.starts_with('[') {
                in_weights = line.contains("_weight]") && !line.contains(",slayer_master_weight]");
            } else if let Some(cases) = line.strip_prefix("case ")
                && in_weights
            {
                let cases = cases.split(':').next().unwrap();
                out.extend(words(cases).filter_map(|w| w.parse::<u32>().ok()));
            }
        }
    }
    out
}

#[test]
fn every_task_a_master_gives_has_a_placed_monster() {
    let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/647");
    let scripts = content.join("scripts");
    let enums = sections(&scripts, "enum");
    let placed: HashSet<String> = placed(&content, &sections(&scripts, "npc"));

    let tasks: BTreeSet<u32> = values(&enums, "enum_1563")
        .map(|(id, _)| id.parse().unwrap())
        .collect();
    let mut twice = Vec::new();
    for name in ["slayer_npc_task", "slayer_npc_xp"] {
        let mut seen = HashSet::new();
        twice.extend(
            values(&enums, name)
                .filter(|(npc, _)| !seen.insert(*npc))
                .map(|(npc, _)| format!("{name}: {npc}")),
        );
    }
    assert!(twice.is_empty(), "rows written twice: {twice:?}");

    let mut covered: BTreeSet<u32> = values(&enums, "slayer_npc_task")
        .filter(|(npc, _)| placed.contains(*npc))
        .map(|(_, task)| task.parse().unwrap())
        .collect();
    // slayer_npc_death counts a fever spider for task 69, whatever its row says.
    if placed.contains("deal_fever_spiders1") {
        covered.insert(69);
    }

    let listed: BTreeSet<u32> = UNCOVERED.iter().map(|(id, _)| *id).collect();
    let uncovered: BTreeSet<u32> = tasks.difference(&covered).copied().collect();
    let given = given(&scripts);
    assert!(given.len() > 20, "weight tables not read: {given:?}");
    let stuck: Vec<u32> = given.difference(&covered).copied().collect();
    assert!(
        stuck.is_empty(),
        "given, but nothing placed counts: {stuck:?}"
    );
    assert_eq!(uncovered, listed, "tasks without a placed monster");
    let unreachable: Vec<u32> = UNREACHABLE
        .iter()
        .map(|(id, _)| *id)
        .filter(|id| given.contains(id))
        .collect();
    assert!(
        unreachable.is_empty(),
        "given, but out of reach: {unreachable:?}"
    );
}
