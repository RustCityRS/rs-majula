//! A quest journal line carries a note of where its wording comes from.
//!
//! No journal text is made up, and an emulator is no source. A line with words
//! in a journal needs `// Source: ...` at its end or in the comment right above
//! it. The lines without one are counted per file in
//! `journal_sources_647.known.tsv`, a list that only shrinks: a new unsourced
//! line fails, and so does a count that is now too high.
//!
//! ```text
//! cargo test -p rs-pack --test journal_sources_647
//! ```

#![cfg(since_647)]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

const KNOWN: &str = include_str!("journal_sources_647.known.tsv");

fn scripts(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            if path.file_name().is_some_and(|name| name != "_unpack") {
                scripts(&path, out);
            }
        } else if path.extension().is_some_and(|ext| ext == "rs2") {
            out.push(path);
        }
    }
}

/// The string literals of one script line.
fn literals(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current: Option<String> = None;
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match (&mut current, c) {
            (None, '"') => current = Some(String::new()),
            (None, _) => {}
            (Some(_), '"') => out.extend(current.take()),
            (Some(text), '\\') => text.extend(chars.next()),
            (Some(text), _) => text.push(c),
        }
    }
    out
}

/// A literal without its `<...>` tags, `@col@` codes and line breaks.
fn words(literal: &str) -> Vec<String> {
    let mut plain = String::new();
    let mut rest = literal;
    while let Some(c) = rest.chars().next() {
        let tag = match c {
            '<' => rest.find('>').map(|end| end + 1),
            '@' if rest.as_bytes().get(4) == Some(&b'@') => Some(5),
            _ => None,
        };
        match tag {
            Some(len) => {
                plain.push(' ');
                rest = &rest[len..];
            }
            None => {
                plain.push(if c == '|' { ' ' } else { c });
                rest = &rest[c.len_utf8()..];
            }
        }
    }
    plain.split_whitespace().map(str::to_string).collect()
}

/// A line of journal wording: two words or more, and not the standard finish.
fn is_wording(literal: &str) -> bool {
    let words = words(literal);
    words.join(" ") != "QUEST COMPLETE!"
        && words
            .iter()
            .filter(|word| word.chars().any(char::is_alphabetic))
            .count()
            >= 2
}

/// The journal lines of one script that have no source note.
fn unsourced(file_name: &str, source: &str) -> usize {
    let (mut journal, mut noted, mut count) = (false, false, 0);
    for line in source.lines().map(str::trim) {
        if line.starts_with("//") {
            noted |= line.contains("Source:");
            continue;
        }
        if line.starts_with('[') {
            let header = line.split(']').next().unwrap_or(line);
            journal = file_name.contains("journal")
                || header.contains("journal")
                || header.starts_with("[label,questlist_");
            noted = false;
            continue;
        }
        let sourced = noted || line.contains("// Source:");
        noted = false;
        if !journal || sourced {
            continue;
        }
        // The quest's name, the call's first argument, is the cache's.
        let mut found = literals(line);
        if line.contains("quest_journal(\"") && !found.is_empty() {
            found.remove(0);
        }
        count += usize::from(found.iter().any(|literal| is_wording(literal)));
    }
    count
}

#[test]
fn every_new_journal_line_has_a_source_note() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/647/scripts");
    let mut files = Vec::new();
    scripts(&root, &mut files);
    let mut found = BTreeMap::new();
    for path in files {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let count = unsourced(&name, &fs::read_to_string(&path).unwrap());
        if count > 0 {
            let relative = path.strip_prefix(&root).unwrap();
            found.insert(relative.to_string_lossy().replace('\\', "/"), count);
        }
    }
    let known: BTreeMap<String, usize> = KNOWN
        .lines()
        .filter_map(|line| line.split_once('\t'))
        .map(|(file, count)| (file.to_string(), count.trim().parse().unwrap()))
        .collect();

    let mut wrong = Vec::new();
    for (file, &count) in &found {
        let allowed = known.get(file).copied().unwrap_or(0);
        if count > allowed {
            wrong.push(format!(
                "{file}: {count} journal lines without a source note, {allowed} known. \
                 Put `// Source: ...` above each new line."
            ));
        }
    }
    for (file, &allowed) in &known {
        let count = found.get(file).copied().unwrap_or(0);
        if count < allowed {
            wrong.push(format!(
                "{file}: {count} unsourced lines now, {allowed} listed. Lower or remove its \
                 line in journal_sources_647.known.tsv."
            ));
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}
