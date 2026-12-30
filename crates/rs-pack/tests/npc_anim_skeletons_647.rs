//! An attackable npc attacks, blocks and dies on its own skeleton, or is a known gap.
//!
//! Every animation frame moves the bones of one skeleton (its frame base). A
//! seq made for another skeleton cannot move the npc's body: the client leaves
//! it standing or tears it apart. The Skeleton fremennik of Olaf's Quest had
//! `param=death_anim,skeleton_update_gorilla_death`, a seq of another
//! skeleton, and vanished without falling. An npc without the param plays the
//! param's default, a human's punch, block or death, which is as wrong on a
//! lizard; a value that names no seq plays nothing.
//!
//! For every npc with an Attack option this compares the skeleton of its
//! attack, defend and death seqs, named or by default, with the skeletons its
//! stance (`bas`) stands and walks on. What is wrong must be in
//! `npc_anim_skeletons_647.known.tsv`, and the test also fails when
//! - a listed npc's row no longer says exactly what is wrong with it, so the
//!   list only shrinks;
//! - an npc listed as `unplaced` gets a spawn on the map or in a script: give
//!   it its animations then.
//!
//! A script's npc is followed to its name through local variables, the
//! arguments and results of procs and labels, enums, params and db tables. Not
//! followed: a name kept in a `%` variable, one of several results assigned at
//! once (`$a, $b = ~proc`), and what a cheat (`debugproc`) is given.
//!
//! The right skeleton is needed, not proof that the seq is the one 2011 used.
//! Two more checks catch a wrong seq of the right skeleton:
//! - no npc attacks or blocks with a seq of its own stance (its walk as a
//!   block);
//! - an attack, block and death set standing next to an npc's stance that no
//!   config or script uses is in `npc_anim_sets_647.known.tsv` (an npc given
//!   another creature's set while its own lies unused).
//!
//! ```text
//! cargo test -p rs-pack --test npc_anim_skeletons_647
//! ```

#![cfg(all(since_647, before_742))]

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

const KNOWN: &str = "tests/npc_anim_skeletons_647.known.tsv";
const PARAMS: [&str; 3] = ["attack_anim", "defend_anim", "death_anim"];

type Sections = HashMap<String, Vec<(String, String)>>;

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
fn sections(scripts: &Path, ext: &str) -> Sections {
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

fn int(d: &[u8], at: usize) -> i64 {
    i64::from(i32::from_be_bytes(d[at..at + 4].try_into().unwrap()))
}

/// The files of a cache group. Its last byte is the number of chunks; before
/// it stand each chunk's file sizes as differences. The number of files is the
/// one whose sizes add up to the rest. A group of one file has no table.
fn split_group(d: &[u8]) -> Vec<Vec<u8>> {
    let chunks = usize::from(*d.last().unwrap());
    let mut count = 1;
    while chunks > 0 && count * chunks * 4 < d.len() {
        let table = d.len() - 1 - count * chunks * 4;
        let mut sizes = Vec::with_capacity(count * chunks);
        for chunk in 0..chunks {
            let mut size = 0;
            for file in 0..count {
                size += int(d, table + (chunk * count + file) * 4);
                sizes.push(size);
            }
        }
        if sizes.iter().all(|s| *s >= 0) && sizes.iter().sum::<i64>() == table as i64 {
            let mut out = vec![Vec::new(); count];
            let mut at = 0;
            for (i, size) in sizes.iter().enumerate() {
                let end = at + *size as usize;
                out[i % count].extend_from_slice(&d[at..end]);
                at = end;
            }
            return out;
        }
        count += 1;
    }
    vec![d.to_vec()]
}

/// The skeletons the frames of each animation group are made for.
struct Frames {
    dir: PathBuf,
    bases: HashMap<String, BTreeSet<u16>>,
}

impl Frames {
    fn group(&mut self, group: &str) -> &BTreeSet<u16> {
        let path = self.dir.join(format!("anim_{group}.anim"));
        self.bases.entry(group.to_string()).or_insert_with(|| {
            split_group(&fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display())))
                .iter()
                .filter(|f| f.len() >= 3)
                .map(|f| u16::from_be_bytes([f[1], f[2]]))
                .collect()
        })
    }

    /// The skeletons a seq's frames (`frame1=animframe_<group>_<file>`) move;
    /// `None` for a name that is no seq.
    fn seq(&mut self, seqs: &Sections, seq: &str) -> Option<BTreeSet<u16>> {
        let mut out = BTreeSet::new();
        for (key, value) in seqs.get(seq)? {
            if let (true, Some(rest)) = (key.starts_with("frame"), value.strip_prefix("animframe_"))
            {
                out.extend(self.group(rest.split('_').next().unwrap()));
            }
        }
        Some(out)
    }
}

fn words(s: &str) -> impl Iterator<Item = &str> {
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
fn placed(content: &Path, npcs: &Sections) -> HashSet<String> {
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
    // A Summoning pouch calls its familiar, and `lore_familiar.dbrow` names
    // the npc for each of them.
    let pouches = content.join("scripts/skill_animallore/configs/lore_familiar.dbrow");
    for line in fs::read_to_string(pouches).unwrap().lines() {
        if let Some(npc) = line
            .strip_prefix("data=npc,")
            .or_else(|| line.strip_prefix("data=npc_combat,"))
        {
            out.insert(npc.trim().to_string());
        }
    }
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

fn show(bases: &BTreeSet<u16>) -> String {
    bases
        .iter()
        .map(u16::to_string)
        .collect::<Vec<_>>()
        .join("+")
}

#[test]
fn attackable_npcs_fight_and_die_on_their_own_skeleton() {
    let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/647");
    let scripts = content.join("scripts");
    let npcs = sections(&scripts, "npc");
    let seqs = sections(&scripts, "seq");
    let stances = sections(&scripts, "bas");
    let params = sections(&scripts, "param");
    let placed = placed(&content, &npcs);
    let mut frames = Frames {
        dir: content.join("animations"),
        bases: HashMap::new(),
    };
    let default = |param: &str| {
        let (_, seq) = params[param].iter().find(|(k, _)| k == "default").unwrap();
        seq.clone()
    };
    let defaults = PARAMS.map(default);
    assert_eq!(defaults[2], "human_death");

    // Npc -> what is wrong with it: param short name -> an explanation.
    let mut wrong: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    let mut attackable = 0;
    for (npc, keys) in &npcs {
        if !keys
            .iter()
            .any(|(k, v)| k.len() == 3 && k.starts_with("op") && v.eq_ignore_ascii_case("attack"))
        {
            continue;
        }
        attackable += 1;
        let value = |key: &str| keys.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str());
        let mut stance = BTreeSet::new();
        for (key, value) in value("bas")
            .and_then(|b| stances.get(b))
            .into_iter()
            .flatten()
        {
            if key.contains("anim") {
                for seq in value.split(',') {
                    stance.extend(frames.seq(&seqs, seq.trim()).into_iter().flatten());
                }
            }
        }
        let found = wrong.entry(npc.clone()).or_default();
        if stance.is_empty() {
            found.insert("stance".into(), "no stance to compare with".into());
            continue;
        }
        for (param, default) in PARAMS.iter().zip(&defaults) {
            let named = keys
                .iter()
                .filter(|(k, _)| k == "param")
                .filter_map(|(_, v)| v.split_once(','))
                .find(|(p, _)| p == param)
                .map(|(_, seq)| seq.trim());
            let seq = named.unwrap_or(default);
            let why = match frames.seq(&seqs, seq) {
                Some(on) if !on.is_empty() && on.is_subset(&stance) => continue,
                Some(on) => format!(
                    "{param} {seq}{} is on skeleton {}, its stance on {}",
                    if named.is_none() {
                        " (the default)"
                    } else {
                        ""
                    },
                    show(&on),
                    show(&stance)
                ),
                None => format!("{param} {seq} is no seq, so nothing plays"),
            };
            found.insert(param.trim_end_matches("_anim").into(), why);
        }
    }
    wrong.retain(|_, found| !found.is_empty());
    assert!(attackable > 4000, "only {attackable} attackable npcs read");
    let mixed: Vec<_> = frames.bases.iter().filter(|(_, b)| b.len() > 1).collect();
    assert!(
        mixed.is_empty(),
        "animation groups with frames of several skeletons: compare frame by frame: {mixed:?}"
    );

    let mut listed: BTreeMap<String, (BTreeSet<String>, String)> = BTreeMap::new();
    let mut faults = Vec::new();
    for row in fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(KNOWN))
        .unwrap()
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let cols: Vec<&str> = row.split('\t').collect();
        assert!(
            cols.len() == 4 && matches!(cols[2], "placed" | "unplaced") && !cols[3].is_empty(),
            "{KNOWN}: want npc, params, placed or unplaced, reason: {row:?}"
        );
        let what = cols[1].split(',').map(String::from).collect();
        let row = (what, cols[2].to_string());
        assert!(
            listed.insert(cols[0].to_string(), row).is_none(),
            "{KNOWN}: {} is listed twice",
            cols[0]
        );
    }
    for (npc, found) in &wrong {
        let (known, place) = listed.remove(npc).unwrap_or_default();
        if place == "unplaced" && placed.contains(npc) {
            let all: Vec<_> = found.values().cloned().collect();
            faults.push(format!(
                "{npc}: now in the world, still without its animations: {}",
                all.join("; ")
            ));
            continue;
        }
        for (param, why) in found {
            if !known.contains(param) {
                faults.push(format!("{npc}: {why}"));
            }
        }
        for param in known.iter().filter(|p| !found.contains_key(*p)) {
            faults.push(format!(
                "{npc}: {param} is right now; take it out of {KNOWN}"
            ));
        }
    }
    for npc in listed.keys() {
        faults.push(format!(
            "{npc}: nothing is wrong now; remove its row from {KNOWN}"
        ));
    }
    assert!(
        faults.is_empty(),
        "{} faults (list candidates: every seq on the npc's own skeleton; which one 2011 used \
         needs a source or a marked stand-in):\n  {}",
        faults.len(),
        faults.join("\n  ")
    );
}

/// Npc, param, why it may name a seq of the npc's own stance.
const OWN_STANCE: [(&str, &str, &str); 1] = [(
    "plague_frog",
    "attack_anim",
    "bas_274 has only stand, walk, death and explode seqs on this skeleton",
)];
const SETS: &str = "tests/npc_anim_sets_647.known.tsv";

/// The seqs an npc stands, turns, walks and runs with: its `bas` and its own
/// `*anim` keys.
fn stance_seqs<'a>(keys: &'a [(String, String)], stances: &'a Sections) -> BTreeSet<&'a str> {
    let bas = keys
        .iter()
        .filter(|(k, _)| k == "bas")
        .filter_map(|(_, b)| stances.get(b))
        .flatten();
    keys.iter()
        .filter(|(k, _)| k != "param")
        .chain(bas)
        .filter(|(k, _)| k.contains("anim"))
        .flat_map(|(_, v)| v.split(','))
        .map(str::trim)
        .collect()
}

/// The `attack_anim`, `defend_anim` and `death_anim` an npc names.
fn combat_params(keys: &[(String, String)]) -> impl Iterator<Item = (&str, &str)> {
    keys.iter()
        .filter(|(k, _)| k == "param")
        .filter_map(|(_, v)| v.split_once(','))
        .map(|(p, s)| (p, s.trim()))
        .filter(|(p, _)| PARAMS.contains(p))
}

#[test]
fn no_npc_attacks_or_blocks_with_its_stance() {
    let scripts = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/647/scripts");
    let npcs = sections(&scripts, "npc");
    let stances = sections(&scripts, "bas");
    let mut found = BTreeSet::new();
    let mut read = 0;
    for (npc, keys) in &npcs {
        let stance = stance_seqs(keys, &stances);
        for (param, seq) in combat_params(keys) {
            read += 1;
            if param != "death_anim" && stance.contains(seq) {
                found.insert((npc.as_str(), param, seq));
            }
        }
    }
    assert!(read > 5000, "only {read} combat params read");
    let mut faults = Vec::new();
    for (npc, param, seq) in &found {
        if !OWN_STANCE.iter().any(|(n, p, _)| n == npc && p == param) {
            faults.push(format!("{npc}: {param} {seq} is part of its own stance"));
        }
    }
    for (npc, param, _) in OWN_STANCE {
        if !found.iter().any(|(n, p, _)| *n == npc && *p == param) {
            faults.push(format!(
                "{npc}: {param} is right now; take it out of OWN_STANCE"
            ));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n  "));
}

#[test]
fn no_unused_combat_set_stands_next_to_a_stance() {
    let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/647");
    let scripts = content.join("scripts");
    let npcs = sections(&scripts, "npc");
    let seqs = sections(&scripts, "seq");
    let stances = sections(&scripts, "bas");
    let names = pack(&content, "seq");
    let ids: HashMap<&str, i64> = names
        .iter()
        .map(|(id, name)| (name.as_str(), id.parse().unwrap()))
        .collect();

    // Every word of every config and script, the seqs' own apart.
    let mut used = HashSet::new();
    let mut todo = vec![scripts.clone()];
    while let Some(dir) = todo.pop() {
        for entry in fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                todo.push(path);
            } else if path.extension().is_some_and(|e| e != "seq") {
                let text = fs::read(path).unwrap();
                used.extend(words(&String::from_utf8_lossy(&text)).map(String::from));
            }
        }
    }

    let mut frames = Frames {
        dir: content.join("animations"),
        bases: HashMap::new(),
    };
    // A seq whose group file is not in the checkout cannot be compared.
    let mut skeletons = |seq: &str| {
        let here = seqs.get(seq).is_some_and(|keys| {
            keys.iter()
                .filter_map(|(_, v)| v.strip_prefix("animframe_"))
                .all(|rest| {
                    let group = rest.split('_').next().unwrap();
                    frames.dir.join(format!("anim_{group}.anim")).exists()
                })
        });
        if here {
            frames.seq(&seqs, seq).unwrap_or_default()
        } else {
            BTreeSet::new()
        }
    };

    // Unused set, seqs in id order -> the first npc it stands next to.
    let mut found: BTreeMap<String, &str> = BTreeMap::new();
    let ordered: BTreeMap<_, _> = npcs.iter().collect();
    for (npc, keys) in ordered {
        let fights = combat_params(keys).next().is_some()
            || keys.iter().any(|(k, v)| {
                k.len() == 3 && k.starts_with("op") && v.eq_ignore_ascii_case("attack")
            });
        if !fights {
            continue;
        }
        let stance = stance_seqs(keys, &stances);
        let near: BTreeSet<i64> = stance
            .iter()
            .filter_map(|s| ids.get(s))
            .flat_map(|id| id - 4..=id + 4)
            .collect();
        let mut on = BTreeSet::new();
        for seq in &stance {
            on.extend(skeletons(seq));
        }
        let (mut set, mut blocks, mut deaths) = (Vec::new(), 0, 0);
        for id in near {
            let Some(seq) = names.get(&id.to_string()) else {
                continue;
            };
            if used.contains(seq) || stance.contains(seq.as_str()) {
                continue;
            }
            let own = skeletons(seq);
            if own.is_empty() || !own.is_subset(&on) {
                continue;
            }
            let priority = seqs[seq].iter().find(|(k, _)| k == "priority");
            match priority.map(|(_, p)| p.as_str()) {
                Some("6") => blocks += 1,
                Some("10") => deaths += 1,
                _ => {}
            }
            set.push(seq.as_str());
        }
        // An attack and a block are both priority 6, a death is 10.
        if blocks >= 2 && deaths >= 1 {
            found.entry(set.join(",")).or_insert(npc.as_str());
        }
    }

    let mut listed = BTreeSet::new();
    let mut faults = Vec::new();
    for row in fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(SETS))
        .unwrap()
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let cols: Vec<&str> = row.split('\t').collect();
        assert!(
            cols.len() == 3 && !cols[2].is_empty(),
            "{SETS}: want seqs, an npc beside them, reason: {row:?}"
        );
        assert!(listed.insert(cols[0].to_string()), "{SETS}: twice: {row:?}");
    }
    for (set, npc) in &found {
        if !listed.remove(set) {
            faults.push(format!("{npc}: unused set {set} next to its stance"));
        }
    }
    for set in listed {
        faults.push(format!(
            "{set}: no longer found; remove its row from {SETS}"
        ));
    }
    assert!(
        faults.is_empty(),
        "{} faults (give the npc its set, or list it with why not):\n  {}",
        faults.len(),
        faults.join("\n  ")
    );
}
