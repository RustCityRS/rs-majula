//! A fixed hit under one hitpoint is a mistake until a reason says otherwise.
//!
//! At 647 life points are ten to a hitpoint. Scripts ported from 289 kept its amounts, so a rock
//! that took 3 hitpoints took 3 life points. This looks at every amount a script hands to a damage
//! command, or to a proc that takes a max hit, and fails for a small one: a number under 10, a roll that cannot reach 10, or a share of
//! the hitpoints *level* (`hitpoints) ... /`). Amounts worked out elsewhere (a variable, a proc's
//! result) are not seen.
//!
//! What is right all the same is listed in `small_damage_647.known.tsv` (file, amount, reason). The
//! test also fails for a listed amount that is gone, so the list only shrinks.
//!
//! ```text
//! cargo test -p rs-pack --test small_damage_647
//! ```

#![cfg(all(since_647, before_742))]

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

/// The damage commands and which argument is the amount.
const CALLS: [(&str, usize); 10] = [
    ("damage_self", 0),
    ("damage_self_hitmark", 0),
    ("queue", 2),
    (".queue", 2),
    ("player_damage", 1),
    ("player_damage_soaked", 1),
    ("npc_damage", 1),
    ("npc_default_damage", 0),
    ("strongqueue", 2),
    ("weakqueue", 2),
];

/// Procs that hand a max hit on to a damage command, and which argument it is. A literal under 20
/// (two hitpoints) is refused: 289's 12 is as wrong here as its 4.
const MAX_HITS: [(&str, usize); 6] = [
    ("dagannoth_rangeattack", 0),
    ("npc_zap_attack", 0),
    ("npc_spell_success", 1),
    ("npc_cast_spell_with_forced_max_hit", 2),
    ("soulbane_orb", 1),
    ("fris_king_hit", 1),
];

fn scripts(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            if name != "_test" && name != "_unpack" {
                scripts(&path, out);
            }
        } else if path.extension().is_some_and(|e| e == "rs2") {
            out.push(path);
        }
    }
}

/// The arguments of the call that opens at `open`, split at the outer commas.
fn arguments(text: &str, open: usize) -> Vec<String> {
    let (mut depth, mut args, mut from) = (0, Vec::new(), open + 1);
    for (i, c) in text[open..].char_indices() {
        let i = open + i;
        match c {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    args.push(text[from..i].trim().to_string());
                    break;
                }
            }
            ',' if depth == 1 => {
                args.push(text[from..i].trim().to_string());
                from = i + 1;
            }
            _ => {}
        }
    }
    args
}

/// The most a `random`, `randominc` or `~random_range` in the amount can give.
fn most_rolled(amount: &str) -> Option<i64> {
    for (roll, argument, less) in [
        ("~random_range(", 1, 0),
        ("randominc(", 0, 0),
        ("random(", 0, 1),
    ] {
        if let Some(at) = amount.find(roll) {
            let args = arguments(amount, at + roll.len() - 1);
            return args.get(argument)?.parse::<i64>().ok().map(|n| n - less);
        }
    }
    None
}

fn small(amount: &str) -> bool {
    if let Ok(n) = amount.parse::<i64>() {
        return (1..10).contains(&n);
    }
    if amount.starts_with("multiply(") || amount.ends_with("* 10)") {
        return false;
    }
    amount.contains("hitpoints)") && amount.contains('/')
        || most_rolled(amount).is_some_and(|n| n <= 10)
}

#[test]
fn no_new_small_fixed_damage() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/647/scripts");
    let mut files = Vec::new();
    scripts(&root, &mut files);

    let mut found = BTreeSet::new();
    for path in files {
        let text: String = fs::read_to_string(&path)
            .unwrap()
            .lines()
            .map(|l| l.find("//").map_or(l, |at| &l[..at]))
            .collect::<Vec<_>>()
            .join("\n");
        let file = path
            .strip_prefix(&root)
            .unwrap()
            .to_string_lossy()
            .into_owned();
        for (at, _) in text.match_indices('(') {
            let name_from = text[..at]
                .rfind(|c: char| !c.is_ascii_alphanumeric() && !"_.".contains(c))
                .map_or(0, |i| i + 1);
            let name = &text[name_from..at];
            let args = arguments(&text, at);
            if let Some(&(_, argument)) = MAX_HITS.iter().find(|(c, _)| *c == name) {
                if let Some(amount) = args.get(argument)
                    && (amount.parse::<i64>().is_ok_and(|n| (1..20).contains(&n)))
                {
                    found.insert((file.clone(), amount.clone()));
                }
                continue;
            }
            let Some(&(command, argument)) = CALLS.iter().find(|(c, _)| *c == name) else {
                continue;
            };
            // `queue(damage_player, delay, amount)`: only that queue carries damage.
            if command.ends_with("queue") && args.first().is_none_or(|a| a != "damage_player") {
                continue;
            }
            if let Some(amount) = args.get(argument)
                && !amount.starts_with("int ")
                && small(amount)
            {
                found.insert((file.clone(), amount.clone()));
            }
        }
    }

    let listed: BTreeSet<(String, String)> = include_str!("small_damage_647.known.tsv")
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| {
            let mut columns = l.split('\t');
            let (file, amount) = (columns.next().unwrap(), columns.next().unwrap_or(""));
            assert!(
                columns.next().is_some_and(|r| !r.is_empty()),
                "no reason: {l}"
            );
            (file.to_string(), amount.to_string())
        })
        .collect();

    let new: Vec<_> = found.difference(&listed).collect();
    let gone: Vec<_> = listed.difference(&found).collect();
    assert!(
        new.is_empty() && gone.is_empty(),
        "small damage not in small_damage_647.known.tsv (life points are ten to a hitpoint): \
         {new:#?}\nlisted but gone, take it off: {gone:#?}"
    );
}

/// What `stat(hitpoints)` must not be used for. At 647 damage and healing move the life points;
/// the hitpoints level stays where it is, so comparing it or taking from it never sees a wound.
/// `stat(hitpoints) * 10`, the maximum, is left alone, and so are the npcs' commands.
fn reads_the_level(line: &str) -> bool {
    if line.contains("stat_heal(hitpoints") || line.contains("stat_sub(hitpoints") {
        return true;
    }
    let compares = ["<", ">", " - ", "sub(", "if (", "while ("]
        .iter()
        .any(|sign| line.contains(sign));
    compares
        && line.match_indices("stat(hitpoints)").any(|(at, found)| {
            let npc = line[..at].ends_with(|c: char| c.is_ascii_alphanumeric() || c == '_');
            !npc && !line[at + found.len()..].starts_with(" * 10")
        })
}

/// The code of a line: no strings, no comment.
fn code(line: &str) -> String {
    let (mut out, mut quoted) = (String::new(), false);
    for (i, c) in line.char_indices() {
        if c == '"' {
            quoted = !quoted;
        } else if !quoted {
            if line[i..].starts_with("//") {
                break;
            }
            out.push(c);
        }
    }
    out.trim().to_string()
}

#[test]
fn nothing_reads_the_hitpoints_level_as_life_points() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/647/scripts");
    let mut files = Vec::new();
    scripts(&root, &mut files);

    let mut found = BTreeSet::new();
    for path in files {
        let file = path
            .strip_prefix(&root)
            .unwrap()
            .to_string_lossy()
            .into_owned();
        for line in fs::read_to_string(&path).unwrap().lines().map(code) {
            if reads_the_level(&line) {
                found.insert((file.clone(), line));
            }
        }
    }

    let listed: BTreeSet<(String, String)> = include_str!("hitpoints_level_647.known.tsv")
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| {
            let mut columns = l.split('\t');
            let (file, line) = (columns.next().unwrap(), columns.next().unwrap_or(""));
            assert!(
                columns.next().is_some_and(|r| !r.is_empty()),
                "no reason: {l}"
            );
            (file.to_string(), line.to_string())
        })
        .collect();

    let new: Vec<_> = found.difference(&listed).collect();
    let gone: Vec<_> = listed.difference(&found).collect();
    assert!(
        new.is_empty() && gone.is_empty(),
        "the hitpoints level does not fall with damage; use %life_points: {new:#?}\n\
         listed but gone, take it off: {gone:#?}"
    );
}
