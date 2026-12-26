//! Map squares rebuilt to build 647 from the newest public sources before it.
//!
//! 647's own versions of these loc squares are encrypted in cache 786 and no
//! key for them is public, so each comes from the newest build before 647
//! whose key is public, plus what 647's own world map (cache 274/786, archive
//! 23, group 29, file 4) shows. They had been filled from later builds whose
//! locs exist only in donor configs, which 2011's client could not draw.
//!
//! - l42_58 (north-east of Rellekka): build 643's version 16 (OpenRS2 cache
//!   2075), which matches 647's world map exactly: the old pike fences.
//! - l33_76 (an instance copy of Draynor): build 643's version 8 (cache 2075),
//!   with its three willows on the ids build 645 gave the same willows in
//!   Draynor itself (l48_50, version 58). Cache 786 has no locs 5551-5553.
//! - l44_40 (the penguin quest's jungle island): one tree turned to the angle
//!   647's world map shows.
//!
//! Their terrain (m33_76, m42_58, m51_53) is 647's own, from cache 274; the
//! crc gate checks those, and every packed square, byte for byte.
//!
//! The engine keeps only locs with ops as zone entities; fences and jungle
//! trees are scenery, so these cases read the map files the cache is packed
//! from.

#![cfg(all(since_647, before_742))]

use std::collections::HashSet;
use std::fs;

fn content(path: &str) -> String {
    let path = format!(
        "{}/../../../{}/{path}",
        env!("CARGO_MANIFEST_DIR"),
        rs_pack::CONTENT_DIR
    );
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// A square's loc placements, as `level x z: name shape angle` lines.
fn placements(square: &str) -> Vec<String> {
    content(&format!("maps/{square}.jm2"))
        .lines()
        .filter(|l| l.contains(": "))
        .map(str::to_owned)
        .collect()
}

/// Every loc these squares place is one cache 786 defines: none comes from
/// `donor/configs/donor.loc`.
#[test]
fn the_rebuilt_squares_place_no_donor_locs() {
    let donor: HashSet<String> = content("scripts/donor/configs/donor.loc")
        .lines()
        .filter_map(|l| l.strip_prefix('[')?.strip_suffix(']'))
        .map(str::to_owned)
        .collect();
    for square in ["l33_76", "l42_58", "l44_40", "l48_50"] {
        let placed: Vec<String> = placements(square)
            .iter()
            .filter_map(|l| l.split_once(": ")?.1.split_whitespace().next())
            .filter(|name| donor.contains(*name))
            .map(str::to_owned)
            .collect();
        assert!(placed.is_empty(), "{square} places donor locs: {placed:?}");
    }
}

#[test]
fn the_rebuilt_squares_hold_647s_scenery() {
    let l42_58 = placements("l42_58");
    // Build 643's version 16 = 647's world map: the old pike fences
    // (2689,3715, 2689,3717, 2690,3722 and 2690,3726).
    for line in [
        "0 1 3: viking_pike_defence_bend 10 2",
        "0 1 5: viking_pike_defence 10 2",
        "0 2 10: viking_pike_defence 10 2",
        "0 2 14: viking_pike_defence_terminator_right 10 2",
    ] {
        assert!(l42_58.iter().any(|l| l == line), "l42_58: {line}");
    }
    // ... and nothing stands on 2744,3733 (the later map's loc 57355).
    let on_56_21: Vec<&String> = l42_58
        .iter()
        .filter(|l| l.starts_with("0 56 21: ") && l.contains(" 10 "))
        .collect();
    assert!(on_56_21.is_empty(), "l42_58 at 56,21: {on_56_21:?}");
    // 647's world map has this jungle tree (2862,2590) at angle 0.
    let line = "0 46 30: peng_rak_jungle_tree2 10 0";
    assert!(
        placements("l44_40").iter().any(|l| l == line),
        "l44_40: {line}"
    );
}
