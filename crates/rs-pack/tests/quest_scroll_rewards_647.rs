//! No 647 quest scroll lists the quest points twice.
//!
//! `~send_quest_complete` writes the quest's own points as the scroll's first
//! reward line (general/scripts/quests.rs2), so the reward list that
//! `~send_quest_complete2` takes must not name them again, and neither may a
//! line set by hand under the first. A play-test found "2 Quest Points" twice on
//! Ghosts Ahoy's scroll. A scroll may set its first line by hand to hold a reward
//! and the points together (Contact!'s "Keris, 1 Quest Point"): that line names
//! the points once.
//!
//! ```text
//! cargo test -p rs-pack --test quest_scroll_rewards_647
//! ```

#![cfg(since_647)]

use std::fs;
use std::path::{Path, PathBuf};

fn rs2_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("readable content dir").flatten() {
        let path = entry.path();
        if path.is_dir() {
            rs2_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs2" || e == "gs2") {
            out.push(path);
        }
    }
}

fn quest_point_mentions(text: &str) -> usize {
    let text = text.to_ascii_lowercase();
    text.matches("quest point").count()
        + text
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|word| *word == "qp")
            .count()
}

#[test]
fn quest_scrolls_name_the_quest_points_once() {
    let scripts = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/647/scripts");
    let mut files = Vec::new();
    rs2_files(&scripts, &mut files);
    let mut calls = 0;
    let mut doubled = Vec::new();
    let mut contact_first_line = false;
    for file in files {
        let text = fs::read_to_string(&file).expect("utf-8 script");
        for (n, line) in text.lines().enumerate() {
            let code = line.trim();
            if code.starts_with("//") {
                continue;
            }
            // The reward list is the call's last text; a hand-set line's text is its only one.
            let reward = if code.starts_with("~send_quest_complete2(") {
                calls += 1;
                code.rsplit('"').nth(1)
            } else if (2..=8)
                .any(|i| code.contains(&format!("questscroll_ver3:quest_reward{i}_ver3,")))
            {
                code.split('"').nth(1)
            } else {
                None
            };
            let listed_again = reward.is_some_and(|text| quest_point_mentions(text) > 0);
            // The first line replaces the one that holds the points.
            let repeated_on_first = code.contains("questscroll_ver3:quest_reward1_ver3,")
                && code
                    .split('"')
                    .nth(1)
                    .is_some_and(|text| quest_point_mentions(text) > 1);
            if listed_again || repeated_on_first {
                doubled.push(format!("{}:{}", file.display(), n + 1));
            }
            contact_first_line |= file.ends_with("contact_priest.rs2")
                && code
                    == r#"if_settext(questscroll_ver3:quest_reward1_ver3, "Keris, 1 Quest Point");"#;
        }
    }
    assert!(calls > 0, "no ~send_quest_complete2 call found");
    assert!(
        contact_first_line,
        "Contact!'s first line holds the keris and the point together"
    );
    assert!(
        doubled.is_empty(),
        "quest scrolls that list the quest points again:\n  {}",
        doubled.join("\n  ")
    );
}
