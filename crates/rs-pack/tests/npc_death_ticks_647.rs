//! A dying npc stays until its death anim has reached the last pose.
//!
//! The shared death script deleted every npc after 2 ticks, so a skeleton that needs 2.4 seconds
//! to fall was gone on its knees. `npc_death.enum` now says how many ticks each death seq takes.
//! This checks every row against its seq's frame times in the config, and that no npc's death seq
//! is without a row. Rows measured in a recording and differing from the rule are in `MEASURED`;
//! the recordings are named at the rows.
//!
//! ```text
//! cargo test -p rs-pack --test npc_death_ticks_647
//! ```

#![cfg(all(since_647, before_742))]

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::Path;

/// Death seqs whose npcs stayed for another time in a 2010-2011 recording.
const MEASURED: &[(&str, u32)] = &[
    ("giant_update_basic_death", 4),
    ("giant_update_ice_death", 5),
    ("seq_9288", 4),
    ("seq_9289", 4),
    ("seq_9290", 4),
    ("seq_9291", 4),
    ("seq_9435", 4),
];

type Sections = HashMap<String, Vec<(String, String)>>;

fn sections(path: &Path) -> Sections {
    let mut out = Sections::new();
    let mut name = String::new();
    let text = fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    for line in String::from_utf8_lossy(&text).lines().map(str::trim) {
        if let Some(head) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            name = head.to_string();
            out.entry(name.clone()).or_default();
        } else if !line.starts_with("//")
            && let (Some((key, value)), Some(keys)) = (line.split_once('='), out.get_mut(&name))
        {
            keys.push((key.to_string(), value.to_string()));
        }
    }
    out
}

/// The time until the last pose in whole ticks, rounded, at least 2. Frame times are in fiftieths
/// of a second, 30 to a tick; a frame held for 4 seconds or more is taken for the last pose.
fn ticks(seq: &[(String, String)]) -> u32 {
    let delays: Vec<u32> = seq
        .iter()
        .filter(|(key, _)| key.starts_with("delay"))
        .map(|(_, delay)| delay.parse().unwrap())
        .collect();
    let moving = delays.split_last().map_or(&[][..], |(_, rest)| rest);
    let time: u32 = moving.iter().take_while(|delay| **delay < 200).sum();
    ((time + 15) / 30).max(2)
}

#[test]
fn a_dying_npc_stays_until_its_last_pose() {
    let scripts = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/647/scripts");
    let seqs = sections(&scripts.join("_unpack/all.seq"));
    let npcs = sections(&scripts.join("_unpack/all.npc"));
    let table = sections(&scripts.join("skill_combat/configs/npc_death.enum"));
    let rows: BTreeMap<&str, u32> = table["npc_death_ticks"]
        .iter()
        .filter(|(key, _)| key == "val")
        .map(|(_, row)| {
            let (seq, ticks) = row.split_once(',').unwrap();
            (seq, ticks.parse().unwrap())
        })
        .collect();
    assert!(rows.len() > 250, "only {} rows read", rows.len());

    let mut faults = Vec::new();
    for (seq, row) in &rows {
        let Some(frames) = seqs.get(*seq) else {
            faults.push(format!("{seq}: no such seq"));
            continue;
        };
        let rule = ticks(frames);
        let want = MEASURED.iter().find(|(name, _)| name == seq).map(|m| m.1);
        if *row != want.unwrap_or(rule) {
            faults.push(format!(
                "{seq}: {row} ticks, but its last pose comes after {rule} and the measured time is {want:?}"
            ));
        }
    }
    for (npc, keys) in &npcs {
        let death = keys
            .iter()
            .filter(|(key, _)| key == "param")
            .find_map(|(_, value)| value.strip_prefix("death_anim,"));
        // A name that is no seq plays nothing: npc_anim_skeletons_647 lists those.
        if let Some(seq) = death
            && seqs.contains_key(seq)
            && !rows.contains_key(seq)
        {
            faults.push(format!(
                "{npc}: its death {seq} has no row in npc_death.enum"
            ));
        }
    }
    assert!(rows.contains_key("human_death"), "the default death anim");
    faults.sort();
    assert!(
        faults.is_empty(),
        "{} faults:\n  {}",
        faults.len(),
        faults.join("\n  ")
    );
}
