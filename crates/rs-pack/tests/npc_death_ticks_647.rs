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

/// An npc of each stance, and the death seq on that stance's skeleton (same frame group as the
/// ready seq) that these npcs did not use.
const OWN_DEATH: [(&str, &str); 23] = [
    ("champions_skeleton", "skeleton_update_champion_death"),
    ("champions_giant", "giant_champion_death"),
    ("fai_varrock_guard", "fai_varrock_guard_death"),
    ("scab_scarab_boss", "seq_7595"),
    ("toktz_ket_dill", "seq_9332"),
    ("sc_lore_beast_combat", "seq_10597"),
    ("tg08_attackable_turkey", "seq_11001"),
    ("chosen_bandos_avatar", "seq_11254"),
    ("chosen_graardorian_statue", "seq_11410"),
    ("champions_mummy", "seq_12518"),
    ("rand_hobgoblin_shaman_1", "seq_12987"),
    ("rand_boulder_beast_1_armoured", "seq_13005"),
    ("rand_heavy_guard_1", "seq_13062"),
    ("rand_iron_dragon_1", "seq_13159"),
    ("rand_furn_librarimancer_book_melee_1", "seq_13481"),
    ("rand_furn_rammernaught_1", "seq_13702"),
    ("rand_survival_boss_0", "seq_13715"),
    ("edimmu", "seq_13733"),
    ("yk_lagor_the_thunderous", "seq_14378"),
    ("rand_oclt_runed_behemoth_me1ma0ra1_01", "seq_14425"),
    ("conq_scout_dark_enemy", "seq_14590"),
    ("cyclossus", "seq_15085"),
    ("fw_fenris_wolf", "seq_15252"),
];

/// The stance of the Varrock guard is a human one that other npcs share; only he is checked.
const SHARED_STANCE: &str = "fai_varrock_guard";

#[test]
fn an_npc_with_its_own_death_uses_it() {
    let scripts = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/647/scripts");
    let npcs = sections(&scripts.join("_unpack/all.npc"));
    let value = |npc: &str, key: &str| {
        npcs[npc]
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    };

    let mut faults = Vec::new();
    for (example, death) in OWN_DEATH {
        let stance = value(example, "bas").unwrap_or_else(|| panic!("{example}: no bas"));
        let want = format!("death_anim,{death}");
        for (npc, keys) in &npcs {
            let fights = keys
                .iter()
                .any(|(k, v)| k.starts_with("op") && v.eq_ignore_ascii_case("attack"));
            let same = npc == example
                || (example != SHARED_STANCE && fights && value(npc, "bas") == Some(stance));
            if same && !keys.iter().any(|(k, v)| k == "param" && *v == want) {
                faults.push(format!("{npc}: does not die with {death}"));
            }
        }
    }
    faults.sort();
    assert!(
        faults.is_empty(),
        "{} faults:\n  {}",
        faults.len(),
        faults.join("\n  ")
    );
}
