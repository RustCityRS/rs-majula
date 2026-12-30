//! Which npcs content/647 puts in the world: the map's spawns, what a script gives `npc_add` or
//! `npc_changetype`, and the forms of these. A script's npc is followed to its name through local
//! variables, the arguments and results of procs and labels, enums, params and db tables. Not
//! followed: a name kept in a `%` variable, one of several results assigned at once
//! (`$a, $b = ~proc`), and what a cheat (`debugproc`) is given.
//!
//! The same code as in `npc_anim_skeletons_647.rs` of PR #449, which can use this file once both
//! are on main.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

pub type Sections = HashMap<String, Vec<(String, String)>>;

fn files(dir: &Path, ext: &str, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            files(&path, ext, out);
        } else if path.extension().and_then(|e| e.to_str()) == Some(ext) {
            out.push(path);
        }
    }
}

/// Every `[name]` section of the `.ext` configs, with its `key=value` lines.
pub fn sections(scripts: &Path, ext: &str) -> Sections {
    let mut paths = Vec::new();
    files(scripts, ext, &mut paths);
    let mut out = Sections::new();
    for path in paths {
        let mut name = String::new();
        for line in String::from_utf8_lossy(&fs::read(path).unwrap()).lines() {
            let line = line.trim();
            if let Some(h) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                name = h.to_string();
                out.entry(name.clone()).or_default();
            } else if line.starts_with("//") {
            } else if let (Some((key, value)), Some(keys)) =
                (line.split_once('='), out.get_mut(&name))
            {
                keys.push((key.to_string(), value.trim().to_string()));
            }
        }
    }
    out
}

fn pack(content: &Path, kind: &str) -> HashMap<String, String> {
    fs::read_to_string(content.join(format!("pack/{kind}.pack")))
        .unwrap()
        .lines()
        .filter_map(|l| l.split_once('='))
        .map(|(id, name)| (id.to_string(), name.trim().to_string()))
        .collect()
}

pub fn words(s: &str) -> impl Iterator<Item = &str> {
    s.split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
}

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// A script: a proc, a label or a trigger.
struct Script {
    kind: String,
    name: String,
    /// The names of its arguments, `$` included.
    params: Vec<String>,
    body: String,
}

/// The arguments of a call whose `(` starts `text`.
fn arguments(text: &str) -> Vec<String> {
    let (mut depth, mut quoted) = (0, false);
    let mut out = vec![String::new()];
    for c in text.chars() {
        quoted ^= c == '"';
        match c {
            '(' if !quoted => {
                depth += 1;
                if depth == 1 {
                    continue;
                }
            }
            ')' if !quoted => {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            ',' if !quoted && depth == 1 => {
                out.push(String::new());
                continue;
            }
            _ => {}
        }
        out.last_mut().unwrap().push(c);
    }
    out.iter().map(|a| a.trim().to_string()).collect()
}

/// The arguments of every call of `name` (a command, `~proc` or `@label`).
fn calls(body: &str, name: &str) -> Vec<Vec<String>> {
    body.match_indices(name)
        .filter(|(at, _)| !body[..*at].ends_with(is_word))
        .filter_map(|(at, _)| {
            let rest = body[at + name.len()..].trim_start();
            rest.starts_with('(').then(|| arguments(rest))
        })
        .collect()
}

fn scripts_of(text: &str) -> Vec<Script> {
    let mut out: Vec<Script> = Vec::new();
    for line in text.lines() {
        let line = line.split("//").next().unwrap();
        let head = line
            .strip_prefix('[')
            .and_then(|l| l.split_once(']'))
            .and_then(|(head, rest)| Some((head.split_once(',')?, rest)));
        if let Some(((kind, name), rest)) = head {
            let rest = rest.trim_start();
            let args = if rest.starts_with('(') {
                arguments(rest)
            } else {
                Vec::new()
            };
            out.push(Script {
                kind: kind.to_string(),
                name: name.to_string(),
                params: args
                    .iter()
                    .filter_map(|a| a.split_whitespace().last())
                    .map(String::from)
                    .collect(),
                body: rest.to_string(),
            });
        } else if let Some(script) = out.last_mut() {
            script.body.push('\n');
            script.body.push_str(line);
        }
    }
    out
}

/// Follows what a script gives `npc_add` and `npc_changetype` to npc names.
struct Trace<'a> {
    npcs: &'a Sections,
    scripts: &'a [Script],
    enums: &'a Sections,
    /// Param -> its values in any config.
    params: HashMap<String, Vec<String>>,
    /// `table:column` -> its values in any row.
    tables: HashMap<String, Vec<String>>,
    seen: HashSet<(usize, String)>,
    out: HashSet<String>,
}

impl Trace<'_> {
    fn names(&mut self, values: &[String]) {
        let npcs = self.npcs;
        self.out
            .extend(values.iter().filter(|v| npcs.contains_key(*v)).cloned());
    }

    fn value(&mut self, value: &str, script: usize) {
        let word: String = value
            .chars()
            .enumerate()
            .take_while(|(i, c)| is_word(*c) || *i == 0)
            .map(|(_, c)| c)
            .collect();
        let rest = value[word.len()..].trim_start();
        if let Some(proc) = word.strip_prefix('~') {
            self.results(proc);
        } else if word.starts_with('$') && rest.is_empty() {
            self.variable(&word, script);
        } else if rest.is_empty() {
            self.names(&[word]);
        } else if rest.starts_with('(') {
            let args = arguments(rest);
            let found = if word == "enum" {
                let vals = args.get(2).and_then(|name| self.enums.get(name));
                vals.into_iter()
                    .flatten()
                    .filter(|(k, _)| k == "val" || k == "default")
                    .filter_map(|(_, v)| v.rsplit(',').next())
                    .map(String::from)
                    .collect()
            } else if word == "db_getfield" {
                let column = args.get(1).and_then(|column| self.tables.get(column));
                column.cloned().unwrap_or_default()
            } else if word.ends_with("_param") {
                let param = args.last().and_then(|param| self.params.get(param));
                param.cloned().unwrap_or_default()
            } else {
                Vec::new()
            };
            self.names(&found);
        }
    }

    /// Every npc a proc returns.
    fn results(&mut self, proc: &str) {
        let scripts = self.scripts;
        for (at, script) in scripts.iter().enumerate() {
            if script.kind == "proc"
                && script.name == proc
                && self.seen.insert((at, "return".into()))
            {
                for result in calls(&script.body, "return").iter().flatten() {
                    self.value(result, at);
                }
            }
        }
    }

    /// Everything a variable is set to, or handed over as.
    fn variable(&mut self, var: &str, script: usize) {
        if !self.seen.insert((script, var.to_string())) {
            return;
        }
        let scripts = self.scripts;
        let Script {
            kind,
            name,
            params,
            body,
        } = &scripts[script];
        for (at, _) in body.match_indices(var) {
            let rest = &body[at + var.len()..];
            let before = body[..at].trim_end();
            let last = before.rsplit(|c| !is_word(c)).next().unwrap();
            let statement = before.is_empty()
                || before.ends_with([';', '{', '}', ':'])
                || last.starts_with("def_");
            if let (true, false, Some(set)) = (
                statement,
                rest.starts_with(is_word),
                rest.trim_start().strip_prefix('='),
            ) {
                self.value(set.split(';').next().unwrap().trim(), script);
            }
        }
        let call = match kind.as_str() {
            "proc" => format!("~{name}"),
            "label" => format!("@{name}"),
            _ => return,
        };
        if let Some(nth) = params.iter().position(|p| p == var) {
            for (at, caller) in scripts.iter().enumerate() {
                for args in calls(&caller.body, &call) {
                    if let Some(arg) = args.get(nth) {
                        self.value(arg, at);
                    }
                }
            }
        }
    }
}

/// The npcs scripts put in the world under another name than their own.
fn traced(dir: &Path, npcs: &Sections, scripts: &[Script]) -> HashSet<String> {
    let mut params: HashMap<String, Vec<String>> = HashMap::new();
    for ext in ["npc", "obj", "loc", "struct"] {
        let configs = sections(dir, ext);
        for (key, value) in configs.values().flatten() {
            if let (true, Some((param, value))) = (key == "param", value.split_once(',')) {
                params
                    .entry(param.to_string())
                    .or_default()
                    .push(value.to_string());
            }
        }
    }
    let mut tables: HashMap<String, Vec<String>> = HashMap::new();
    for row in sections(dir, "dbrow").values() {
        let table = row.iter().find(|(k, _)| k == "table").map(|(_, t)| t);
        for (key, value) in row {
            if let (Some(table), "data", Some((column, values))) =
                (table, key.as_str(), value.split_once(','))
            {
                tables
                    .entry(format!("{table}:{column}"))
                    .or_default()
                    .extend(values.split(',').map(String::from));
            }
        }
    }
    let mut trace = Trace {
        npcs,
        scripts,
        enums: &sections(dir, "enum"),
        params,
        tables,
        seen: HashSet::new(),
        out: HashSet::new(),
    };
    for (at, script) in scripts.iter().enumerate() {
        for (command, nth) in [
            ("npc_add", 1),
            ("npc_changetype", 0),
            ("npc_changetype_keepall", 0),
        ] {
            for args in calls(&script.body, command) {
                if let Some(npc) = args.get(nth) {
                    trace.value(npc, at);
                }
            }
        }
    }
    // One npc for each way a name is followed, so that none of them stops working unseen.
    for (npc, how) in [
        ("pheasant_7445", "a proc's argument"),
        ("mom2_tumeken_east", "a variable"),
        ("soulbane_final_tolna1", "a proc's result"),
        ("gravestone_zaros_1", "an enum"),
        ("canafis_werewolf_man2", "a param"),
    ] {
        assert!(trace.out.contains(npc), "{npc} is not found through {how}");
    }
    trace.out
}

/// The npcs that stand in the world: a spawn on the map, an npc a script gives
/// `npc_add` or `npc_changetype`, or a form of one of these.
pub fn placed(content: &Path, npcs: &Sections) -> HashSet<String> {
    let names = pack(content, "npc");
    let mut out = HashSet::new();
    let mut maps = Vec::new();
    files(&content.join("maps"), "jm2", &mut maps);
    maps.retain(|p| p.file_name().unwrap().to_str().unwrap().starts_with('n'));
    assert!(!maps.is_empty(), "no npc maps in {}", content.display());
    for path in maps {
        for line in fs::read_to_string(path).unwrap().lines() {
            if let Some(npc) = line
                .split_once(':')
                .and_then(|(_, npc)| npc.split_whitespace().next())
            {
                out.insert(names.get(npc).cloned().unwrap_or_else(|| npc.to_string()));
            }
        }
    }
    let mut paths = Vec::new();
    let mut scripts = Vec::new();
    files(&content.join("scripts"), "rs2", &mut paths);
    for path in paths {
        let text = String::from_utf8_lossy(&fs::read(path).unwrap())
            .lines()
            .map(|l| l.split("//").next().unwrap())
            .collect::<Vec<_>>()
            .join("\n");
        for command in ["npc_add", "npc_changetype"] {
            for (at, _) in text.match_indices(command) {
                let call = text[at..].split(';').next().unwrap();
                out.extend(
                    words(call)
                        .filter(|w| npcs.contains_key(*w))
                        .map(String::from),
                );
            }
        }
        scripts.extend(scripts_of(&text));
    }
    out.extend(traced(&content.join("scripts"), npcs, &scripts));
    let mut todo: Vec<String> = out.iter().cloned().collect();
    while let Some(npc) = todo.pop() {
        for (key, value) in npcs.get(&npc).into_iter().flatten() {
            if key.starts_with("multi") {
                for form in words(value).filter(|w| npcs.contains_key(*w)) {
                    if out.insert(form.to_string()) {
                        todo.push(form.to_string());
                    }
                }
            }
        }
    }
    out
}
