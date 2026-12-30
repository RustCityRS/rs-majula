//! The client's quest list counts a quest complete at a fixed value of its variable
//! (cache 786 clientscript 2193, `ql4_getprogress`). A reward that sets less leaves the
//! quest "in progress" and keeps its items locked: Forgiveness of a Chaos Dwarf set 80
//! where the client asks 90.
#![cfg(all(since_647, before_742))]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// Quests our scripts do not take to the client's completed value yet.
const UNFINISHED: &[&str] = &[
    // Finished: the reward adds 2 to 12 or 13, which this reading does not follow.
    "arenaquest",
    // No reward yet.
    "chosen_quest",
    "eyeglo_quest",
    "hundred_main_quest_var",
    "mdaughter_quest_var",
    "pog_main",
    "regicide_quest",
    "rm_quest",
    "sum1_quest",
    "surok_quest",
    "vkq3_quest",
];

fn files(dir: &Path, ext: &str, out: &mut Vec<PathBuf>) {
    for e in fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            files(&p, ext, out);
        } else if p.extension().is_some_and(|x| x == ext) {
            out.push(p);
        }
    }
}

fn ident(s: &str) -> &str {
    let end = s
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .unwrap_or(s.len());
    &s[..end]
}

/// `(variable, completed value)` from the basic, multi and detail forms.
fn client_values(text: &str) -> Vec<(String, i64)> {
    let mut out = Vec::new();
    for line in text.lines() {
        let Some((_, call)) = line.split_once("~ql4_getprogress_") else {
            continue;
        };
        let Some((form, args)) = call.split_once('(') else {
            continue;
        };
        let args: Vec<&str> = args.split(')').next().unwrap().split(", ").collect();
        let pairs: &[(usize, usize)] = match form {
            "basic" => &[(0, 1)],
            "detail" => &[(0, 2)],
            "multi" => &[(0, 1), (2, 3)],
            _ => continue,
        };
        for &(var, value) in pairs {
            if let (Some(var), Ok(value)) = (args[var].strip_prefix('%'), args[value].parse()) {
                out.push((var.to_string(), value));
            }
        }
    }
    out
}

#[test]
fn every_quest_reward_reaches_the_clients_completed_value() {
    let scripts = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/647/scripts");
    let client = fs::read_to_string(scripts.join("ql4/global/[proc,ql4_getprogress].gs2")).unwrap();

    let mut constants = BTreeMap::new();
    let mut paths = Vec::new();
    files(&scripts, "constant", &mut paths);
    for p in &paths {
        for line in fs::read_to_string(p).unwrap().lines() {
            if let Some((name, value)) = line.strip_prefix('^').and_then(|l| l.split_once('=')) {
                if let Ok(value) = value.split("//").next().unwrap().trim().parse::<i64>() {
                    constants.insert(name.trim().to_string(), value);
                }
            }
        }
    }
    let number = |token: &str| -> Option<i64> {
        match token.trim().strip_prefix('^') {
            Some(name) => constants.get(name).copied(),
            None => token.trim().parse().ok(),
        }
    };

    paths.clear();
    files(&scripts, "rs2", &mut paths);
    let texts: Vec<String> = paths
        .iter()
        .map(|p| fs::read_to_string(p).unwrap())
        .collect();

    // Procs that store one of their arguments: `name -> (variable, argument)`.
    let mut setters = BTreeMap::new();
    for text in &texts {
        let mut proc_args: Option<(&str, Vec<&str>)> = None;
        for line in text.lines() {
            if line.starts_with('[') {
                proc_args = line
                    .strip_prefix("[proc,")
                    .and_then(|l| l.split_once("]("))
                    .map(|(name, a)| {
                        let a = a.split(')').next().unwrap();
                        let a = a.split(',').map(|p| p.rsplit(' ').next().unwrap());
                        (name, a.collect())
                    });
            } else if let (Some((name, args)), Some((var, value))) = (
                &proc_args,
                line.trim()
                    .strip_prefix('%')
                    .and_then(|l| l.split_once(" = ")),
            ) {
                let value = value.split(';').next().unwrap();
                if let Some(i) = args.iter().position(|a| *a == value) {
                    setters.insert(name.to_string(), (ident(var).to_string(), i));
                }
            }
        }
    }

    let mut reached: BTreeMap<String, i64> = BTreeMap::new();
    let mut raise = |var: &str, value: i64| {
        let top = reached.entry(var.to_string()).or_insert(value);
        *top = (*top).max(value);
    };
    for text in &texts {
        for line in text.lines() {
            let line = line.split("//").next().unwrap();
            for (at, _) in line.match_indices('%') {
                let var = ident(&line[at + 1..]);
                let rest = &line[at + 1 + var.len()..];
                if let Some((value, _)) = rest.strip_prefix(" = ").and_then(|r| r.split_once(';')) {
                    if let Some(value) = number(value) {
                        raise(var, value);
                    }
                }
            }
            for (at, _) in line.match_indices('~') {
                let name = ident(&line[at + 1..]);
                if let Some((var, i)) = setters.get(name) {
                    let args = line[at + 1 + name.len()..].strip_prefix('(');
                    let arg = args.and_then(|a| a.split(')').next()?.split(',').nth(*i));
                    if let Some(value) = arg.and_then(number) {
                        raise(var, value);
                    }
                }
            }
        }
    }

    let values = client_values(&client);
    assert!(values.len() > 150, "read {} client values", values.len());
    let mut short: Vec<String> = values
        .iter()
        .filter(|(var, done)| reached.get(var).is_some_and(|top| top < done))
        .map(|(var, done)| format!("{var}: {} of {done}", reached[var]))
        .collect();
    short.sort();
    let new: Vec<&String> = short
        .iter()
        .filter(|s| !UNFINISHED.contains(&s.split(':').next().unwrap()))
        .collect();
    assert!(
        new.is_empty(),
        "below the client's completed value: {new:#?}"
    );
    for name in UNFINISHED {
        assert!(
            short.iter().any(|s| s.split(':').next() == Some(name)),
            "{name} now reaches the client's value: take it off UNFINISHED"
        );
    }
}
