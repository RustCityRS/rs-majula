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
//! The right skeleton is needed, not proof that the seq is the one 2011 used.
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

/// The npcs that stand in the world: a spawn on the map, a name in a script's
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
    let mut scripts = Vec::new();
    files(&content.join("scripts"), "rs2", &mut scripts);
    for path in scripts {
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
    }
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
