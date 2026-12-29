//! Every varp a 647 script writes and the client draws from is sent to it.
//!
//! The server sends the client only the varps with `transmit=yes`. One without
//! it stays 0 in the client: a loc or npc that takes its form from it never
//! changes on screen, and the new form's options never show. Elemental Workshop
//! II could not be finished that way: the extractor gun with the mind bar in it
//! kept looking empty, without "Take-from".
//!
//! A varp has to be sent when a server script writes it, or a varpbit on it,
//! and the client reads what was written:
//! - a `multivar` in a loc or npc config (the form that is shown),
//! - a `masterquestvarp` or `masterquestvarpbit` in a quest config,
//! - `%name` in a clientscript,
//! - an interface's `onvartransmit` list.
//!
//! Writing one varpbit does not count for the others on the same varp; writing
//! the varp itself counts for all of them.
//!
//! `varp_transmit_647.known.tsv` lists the exceptions, each with its reason.
//! The test also fails on a row that no longer applies, so the list only
//! shrinks.
//!
//! Not seen: a varp that only the engine writes, and a value that is sent but
//! picks the wrong form.
//!
//! ```text
//! cargo test -p rs-pack --test varp_transmit_647
//! ```

#![cfg(since_647)]

use runec::clientscript;
use runec::parser::{Expr, Statement};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

const KNOWN: &str = "tests/varp_transmit_647.known.tsv";

fn files(dir: &Path, exts: &[&str], out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            files(&path, exts, out);
        } else if path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| exts.contains(&e))
        {
            out.push(path);
        }
    }
}

/// Calls `line` with each `key=value` line of the configs with extension
/// `ext`, and the section it is in.
fn configs(scripts: &Path, ext: &str, mut line: impl FnMut(&str, &str, &str)) {
    let mut paths = Vec::new();
    files(scripts, &[ext], &mut paths);
    assert!(!paths.is_empty(), "no .{ext} config");
    for path in paths {
        let text = fs::read_to_string(&path).unwrap();
        let mut section = "";
        for l in text.lines().map(str::trim) {
            if let Some(name) = l.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                section = name;
                line(section, "", "");
            } else if let Some((key, value)) = l.split_once('=')
                && !l.starts_with("//")
            {
                line(section, key, value.trim());
            }
        }
    }
}

fn target(expr: &Expr, out: &mut BTreeSet<String>) {
    match expr {
        // `.%name` writes the second player's.
        Expr::GameVar(name, _) => {
            out.insert(name.trim_start_matches('.').to_string());
        }
        Expr::MultiAssign(targets, _) => targets.iter().for_each(|t| target(t, out)),
        _ => {}
    }
}

/// The vars the statements assign.
fn writes(body: &[Statement], out: &mut BTreeSet<String>) {
    for statement in body {
        match statement {
            Statement::Assignment { target: t, .. } => target(t, out),
            Statement::If {
                body,
                else_if,
                else_body,
                ..
            } => {
                writes(body, out);
                for (_, body, _) in else_if {
                    writes(body, out);
                }
                if let Some(body) = else_body {
                    writes(body, out);
                }
            }
            Statement::While { body, .. } => writes(body, out),
            Statement::Switch { cases, default, .. } => {
                for case in cases {
                    writes(&case.body, out);
                }
                if let Some(body) = default {
                    writes(body, out);
                }
            }
            _ => {}
        }
    }
}

/// The words of `text`: what can be a var's name.
fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .filter(|w| !w.is_empty())
}

#[test]
fn every_written_varp_the_client_reads_is_sent() {
    let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/647");
    let scripts = content.join("scripts");

    let mut sent: HashMap<String, bool> = HashMap::new();
    configs(&scripts, "varp", |name, key, value| {
        let sent = sent.entry(name.to_string()).or_default();
        *sent |= key == "transmit" && value == "yes";
    });
    let mut base: HashMap<String, String> = HashMap::new();
    configs(&scripts, "varpbit", |name, key, value| {
        if key == "basevar" {
            base.insert(name.to_string(), value.to_string());
        }
    });
    assert!(sent.len() > 1000 && base.len() > 1000);

    // What reads each var in the client: one example.
    let mut read: BTreeMap<String, String> = BTreeMap::new();
    let mut reads = |var: &str, by: String| {
        read.entry(var.to_string()).or_insert(by);
    };
    for ext in ["loc", "npc"] {
        configs(&scripts, ext, |name, key, value| {
            if key == "multivar" {
                reads(value, format!("{ext} {name}"));
            }
        });
    }
    configs(&scripts, "quest", |name, key, value| {
        if key == "masterquestvarp" || key == "masterquestvarpbit" {
            let var = value.split(',').next().unwrap();
            reads(var, format!("quest {name}"));
        }
    });
    let mut paths = Vec::new();
    files(&scripts, &["cs2"], &mut paths);
    assert!(paths.len() > 1000);
    for path in &paths {
        let file = path.file_name().unwrap().to_string_lossy();
        // A string can hold a `<...%name...>` too, so this reads the text.
        for line in fs::read_to_string(path).unwrap().lines() {
            for after in line.split("//").next().unwrap().split('%').skip(1) {
                let name = words(after).next().unwrap_or("");
                if after.starts_with(name) && !name.is_empty() {
                    reads(name, file.to_string());
                }
            }
        }
    }
    let mut paths = Vec::new();
    files(&content.join("interfaces"), &["if3"], &mut paths);
    assert!(paths.len() > 500);
    for path in &paths {
        let file = path.file_name().unwrap().to_string_lossy();
        for line in fs::read_to_string(path).unwrap().lines() {
            if let Some(hook) = line.trim().strip_prefix("onvartransmit=")
                && let Some((_, vars)) = hook.rsplit_once('{')
            {
                words(vars).for_each(|var| reads(var, file.to_string()));
            }
        }
    }

    let mut written = BTreeSet::new();
    let mut paths = Vec::new();
    files(&scripts, &["rs2", "gs2"], &mut paths);
    for path in &paths {
        let source = fs::read_to_string(path).unwrap();
        let file = clientscript::parse(&source, path)
            .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        for script in &file.scripts {
            writes(&script.body, &mut written);
        }
    }
    assert!(written.len() > 1000);

    let mut unsent: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (var, by) in &read {
        let varp = base.get(var).unwrap_or(var);
        if sent.get(varp) == Some(&false) && (written.contains(var) || written.contains(varp)) {
            unsent
                .entry(varp.clone())
                .or_default()
                .insert(format!("{var}: {by}"));
        }
    }

    let known = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(KNOWN)).unwrap();
    let mut listed = BTreeSet::new();
    for row in known
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let (varp, reason) = row.split_once('\t').unwrap_or((row, ""));
        assert!(!reason.trim().is_empty(), "{KNOWN}: {varp} has no reason");
        listed.insert(varp.to_string());
    }
    let new: Vec<String> = unsent
        .iter()
        .filter(|(varp, _)| !listed.contains(*varp))
        .map(|(varp, by)| {
            format!(
                "{varp} ({})",
                by.iter().cloned().collect::<Vec<_>>().join(", ")
            )
        })
        .collect();
    let fixed: Vec<&String> = listed
        .iter()
        .filter(|varp| !unsent.contains_key(*varp))
        .collect();
    assert!(
        new.is_empty(),
        "scripts write {} varps that the client reads but is never sent. Check that each value \
         picks the right form, then add transmit=yes to the varp in all.varp:\n  {}",
        new.len(),
        new.join("\n  ")
    );
    assert!(
        fixed.is_empty(),
        "these rows no longer apply; remove them from {KNOWN}: {fixed:?}"
    );
}
