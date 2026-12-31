//! The quest point total counts every quest that 647 scripts complete.
//!
//! `[proc,count_questpoints]` (general/scripts/quests.rs2) adds up the total a
//! scroll and the quest list show. A quest it has no entry for is completed
//! without the total rising (The Feud and The Lost Tribe did). The numbers are
//! those of the 2011 cache's quest configs (cache 786, scripts/_unpack/all.quest).
//!
//! ```text
//! cargo test -p rs-pack --test quest_points_647
//! ```

#![cfg(since_647)]

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

/// Cache quests with quest points that are not built: no script completes them.
const NOT_BUILT: &[&str] = &[
    "a_first_resort",
    "apmeken_quest",
    "brain_quest",
    "clockwork_syringe",
    "desert_treasure",
    "dillo",
    "dream_mentor",
    "enakhras_lament",
    "epic_viking",
    "fairy_tale_part_3",
    "forgettable_tale_of_adrunkendwarf",
    "garden_of_tranquility",
    "glorious_memories",
    "kennithsconcerns",
    "king_of_the_dwarves",
    "kings_ransom",
    "lotg",
    "lovestory",
    "meeting_history",
    "mournings_ends_part1",
    "mournings_ends_part2",
    "myq3_main_quest",
    "myq4",
    "nomads_requiem",
    "one_small_favour",
    "quest_176",
    "quest_187",
    "rat_catchers",
    "recipe_for_disaster",
    "recipe_for_disaster_sub_2",
    "recipe_for_disaster_sub_4",
    "recipe_for_disaster_sub_5",
    "recipe_for_disaster_sub_6",
    "recipe_for_disaster_sub_7",
    "recipe_for_disaster_sub_8",
    "recruitment_drive",
    "roving_elves",
    "scabaras",
    "summers_end",
    "swansong1",
    "tomisc",
    "tower_of_life",
    "vkq2",
    "while_guthix_sleeps",
    "within_the_light",
];

/// Quests the total reads from another var than the cache config's.
const OTHER_VAR: &[(&str, &str)] = &[
    ("clock_tower", "cog_progress"),
    ("in_aid_of_the_myreque", "myreque_2_quest"),
    ("vampire_slayer", "vampire"),
];

fn files(dir: &Path, extension: &str, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("readable content dir").flatten() {
        let path = entry.path();
        if path.is_dir() {
            files(&path, extension, out);
        } else if path.extension().is_some_and(|e| e == extension) {
            out.push(path);
        }
    }
}

/// The word after `mark`, wherever `mark` stands in `line`.
fn words_after<'a>(line: &'a str, mark: &str) -> Vec<&'a str> {
    line.split(mark)
        .skip(1)
        .map(|rest| {
            rest.split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                .next()
                .unwrap_or("")
        })
        .collect()
}

#[test]
fn every_completed_quest_adds_its_cache_quest_points() {
    let scripts = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/647/scripts");
    let read =
        |path: &Path| String::from_utf8_lossy(&fs::read(path).expect("readable")).into_owned();

    let mut constants = HashMap::new();
    let mut found = Vec::new();
    files(&scripts, "constant", &mut found);
    for file in &found {
        for line in read(file).lines() {
            if let Some((name, value)) = line
                .trim()
                .strip_prefix('^')
                .and_then(|l| l.split_once('='))
            {
                let value = value.split("//").next().unwrap_or("").trim();
                constants.insert(name.trim().to_owned(), value.to_owned());
            }
        }
    }

    // count_questpoints: the vars of each `if`, and the constant its body adds.
    let quests = read(&scripts.join("general/scripts/quests.rs2"));
    let body = quests
        .split("[proc,count_questpoints]")
        .nth(1)
        .and_then(|rest| rest.split("[proc,").next())
        .expect("count_questpoints");
    let mut counted: HashMap<&str, &str> = HashMap::new();
    let mut added = HashSet::new();
    let mut vars = Vec::new();
    for line in body.lines().map(str::trim) {
        if line.starts_with("if (") || line.starts_with("} else if (") {
            vars = words_after(line, "%");
            vars.extend(words_after(line, "~get_"));
        } else if let Some(sum) = line.strip_prefix("$questpoints = add($questpoints, ") {
            // A constant, or a plain number (Unstable Foundations).
            let amount = sum.split(')').next().unwrap_or("");
            let points = match amount.strip_prefix('^') {
                Some(constant) => {
                    added.insert(constant);
                    constants.get(constant).map_or("", String::as_str)
                }
                None => amount,
            };
            for var in &vars {
                counted.insert(var, points);
            }
        }
    }

    // Every quest a script completes is in the total.
    let mut found = Vec::new();
    files(&scripts, "rs2", &mut found);
    let mut missing = Vec::new();
    for file in &found {
        if file.to_string_lossy().contains("_test") {
            continue;
        }
        for line in read(file).lines().map(str::trim) {
            if !line.starts_with("~send_quest_complete") {
                continue;
            }
            for constant in words_after(line, "^") {
                // Easter's miniquests give none.
                if constant.ends_with("questpoints")
                    && !added.contains(constant)
                    && constants.get(constant).is_none_or(|v| v != "0")
                {
                    missing.push(format!("{constant} ({})", file.display()));
                }
            }
        }
    }

    // And each cache quest is counted with the cache's number, or listed as not built.
    let cache = read(&scripts.join("_unpack/all.quest"));
    let mut seen = 0;
    let mut wrong = Vec::new();
    for block in cache.split("\n[").skip(1) {
        let name = block.split(']').next().unwrap_or("");
        let value = |key: &str| {
            block
                .lines()
                .find_map(|l| l.strip_prefix(key).and_then(|l| l.strip_prefix('=')))
        };
        let points = value("questpoints").unwrap_or("0").trim();
        // The cache gives these none; the server's own numbers count them.
        if points == "0" {
            continue;
        }
        seen += 1;
        let var = OTHER_VAR
            .iter()
            .find(|(quest, _)| *quest == name)
            .map(|(_, var)| *var)
            .or_else(|| {
                value("masterquestvarp")
                    .or_else(|| value("masterquestvarpbit"))
                    .and_then(|v| v.split(',').next())
            })
            .unwrap_or("");
        match counted.get(var) {
            Some(&ours) => {
                if ours != points {
                    wrong.push(format!("{name}: cache {points}, counted {ours}"));
                }
            }
            None if NOT_BUILT.contains(&name) => {}
            None => wrong.push(format!("{name}: {points} in the cache, not counted")),
        }
    }
    assert!(seen > 100, "only {seen} quests read from all.quest");
    assert!(
        missing.is_empty() && wrong.is_empty(),
        "completed but not counted: {missing:#?}\nagainst the cache: {wrong:#?}"
    );
}
