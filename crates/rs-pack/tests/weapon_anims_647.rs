//! A weapon attacks and blocks with animations of its own, on the player's skeleton.
//!
//! A swing is a param of the obj, one for each damage type. An obj without it
//! gets the param's default, a punch or a kick, so 647 punched with 127 of its
//! 380 weapons, the abyssal whip among them; and 289's `human_crossbow` is a
//! seq of another skeleton in cache 786, which tears the player apart.
//!
//! For every obj held in the right hand that has an attack or strength bonus,
//! or that the cache gives an op to wield it and combat buttons of a weapon
//! (param_686), this wants an animation for each damage type those buttons
//! offer (answered by `combat_get_weapon_style_data`) and one for its block,
//! all of them seqs on the skeleton of `human_unarmedpunch`.
//! What is wrong must be in `weapon_anims_647.known.tsv`, and the test also
//! fails when a listed row no longer says exactly what is wrong, so the list
//! only shrinks.
//!
//! Two more: a swing whose seq has sounds of its own gets none from the obj, or
//! the player hears two; and a Barrows weapon keeps its bonuses and its swings
//! as it wears down.
//!
//! ```text
//! cargo test -p rs-pack --test weapon_anims_647
//! ```

#![cfg(all(since_647, before_742))]

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

const KNOWN: &str = "tests/weapon_anims_647.known.tsv";
const BONUSES: [&str; 7] = [
    "stabattack",
    "slashattack",
    "crushattack",
    "magicattack",
    "rangeattack",
    "strengthbonus",
    "rangebonus",
];
const STAB: &str = "stabattack_anim";
const SLASH: &str = "slashattack_anim";
const CRUSH: &str = "crushattack_anim";
const RANGE: &str = "rangeattack_anim";
const BLOCK: &str = "defend_anim";
/// Each swing, and the sound the server plays with it.
const SOUNDS: [(&str, &str); 4] = [
    (STAB, "stab_sound"),
    (SLASH, "slash_sound"),
    (CRUSH, "crush_sound"),
    (RANGE, "rangeattack_sound"),
];
/// The cache's words for the op that puts an obj in the hand.
const WIELD: [&str; 4] = ["Wield", "Wear", "Equip", "Hold"];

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

/// Every `[name]` section of the `.ext` configs, with its `key=value` lines;
/// a `param=<name>,<value>` line is kept as `<name>=<value>`.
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
            } else if let (Some(pair), Some(keys)) = (line.split_once('='), out.get_mut(&name)) {
                let (key, value) = match pair {
                    ("param", param) => param.split_once(',').unwrap_or(pair),
                    _ => pair,
                };
                keys.push((key.to_string(), value.trim().to_string()));
            }
        }
    }
    out
}

/// The skeletons (frame bases) a seq moves; `None` for a name that is no seq.
/// Every frame file starts with a flag byte and the id of its skeleton, and a
/// group's first file stands at its start. No group of cache 786 mixes
/// skeletons (npc_anim_skeletons_647 checks it), so that file speaks for all.
fn skeletons(content: &Path, seqs: &Sections, seq: &str) -> Option<BTreeSet<u16>> {
    let mut groups = BTreeSet::new();
    for (key, value) in seqs.get(seq)? {
        if let (true, Some(rest)) = (key.starts_with("frame"), value.strip_prefix("animframe_")) {
            groups.insert(rest.split('_').next().unwrap());
        }
    }
    Some(
        groups
            .iter()
            .map(|group| {
                let path = content.join(format!("animations/anim_{group}.anim"));
                let d = fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
                u16::from_be_bytes([d[1], d[2]])
            })
            .collect(),
    )
}

/// The swings the obj's combat buttons need, as `combat_get_weapon_style_data` answers them.
fn swings(layout: &str, category: &str) -> &'static [&'static str] {
    match (layout, category) {
        ("13" | "16" | "17" | "18" | "19" | "20" | "21" | "24", _)
        | (_, "weapon_bow" | "weapon_crossbow" | "weapon_thrown" | "weapon_javelin") => &[RANGE],
        ("1" | "3" | "10" | "12", _) => &[CRUSH],
        ("2" | "7" | "23", _) => &[SLASH, CRUSH],
        ("4" | "8", _) => &[STAB, CRUSH],
        ("5" | "6" | "9" | "15", _) => &[STAB, SLASH],
        ("11", _) => &[SLASH],
        ("14" | "22" | "25" | "26", _) => &[STAB, SLASH, CRUSH],
        (_, "weapon_blunt") => &[CRUSH],
        (_, "weapon_axe") => &[SLASH, CRUSH],
        (_, "weapon_pickaxe") => &[STAB, CRUSH],
        _ => panic!("param_686 {layout:?}, category {category:?}: which swings are its buttons?"),
    }
}

#[test]
fn weapons_swing_and_block_with_animations_of_their_own() {
    let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/647");
    let objs = sections(&content.join("scripts"), "obj");
    let seqs = sections(&content.join("scripts"), "seq");
    let player = skeletons(&content, &seqs, "human_unarmedpunch").unwrap();
    assert_eq!(player.len(), 1, "the player's skeleton");

    let mut wrong: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut weapons = 0;
    for (obj, keys) in &objs {
        let value = |key: &str| keys.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str());
        let wielded = value("iop2").is_some_and(|op| WIELD.contains(&op));
        if value("wearpos") != Some("righthand")
            || !BONUSES.iter().any(|b| value(b).is_some())
                && !(wielded && value("param_686").is_some())
        {
            continue;
        }
        weapons += 1;
        let needed = swings(
            value("param_686").unwrap_or_default(),
            value("category").unwrap_or_default(),
        );
        for param in [STAB, SLASH, CRUSH, RANGE, BLOCK] {
            let why = match value(param) {
                None if param == BLOCK || needed.contains(&param) => format!("no {param}"),
                None => continue,
                Some(seq) => match skeletons(&content, &seqs, seq) {
                    None => format!("{param} {seq} is no seq"),
                    Some(on) if on != player => format!("{param} {seq} is on skeleton {on:?}"),
                    Some(_) => continue,
                },
            };
            wrong.entry(obj.clone()).or_default().push(why);
        }
    }
    assert!(weapons >= 1290, "only {weapons} weapons read");

    let mut faults = Vec::new();
    for row in fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(KNOWN))
        .unwrap()
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let cols: Vec<&str> = row.split('\t').collect();
        assert!(
            cols.len() == 3 && !cols[2].is_empty(),
            "{KNOWN}: want obj, what is wrong, reason: {row:?}"
        );
        match wrong.remove(cols[0]) {
            Some(found) if found.join("; ") == cols[1] => {}
            found => faults.push(format!(
                "{}: listed with {:?}, found {:?}; correct {KNOWN}",
                cols[0],
                cols[1],
                found.unwrap_or_default().join("; ")
            )),
        }
    }
    for (obj, found) in &wrong {
        faults.push(format!("{obj}: {}", found.join("; ")));
    }
    assert!(
        faults.is_empty(),
        "{} of {weapons} weapons:\n  {}",
        faults.len(),
        faults.join("\n  ")
    );
}

#[test]
fn a_swing_that_sounds_itself_gets_no_second_sound() {
    let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/647");
    let objs = sections(&content.join("scripts"), "obj");
    let seqs = sections(&content.join("scripts"), "seq");
    let sounds = |seq: &str| {
        seqs.get(seq).is_some_and(|keys| {
            keys.iter().any(|(key, _)| {
                let frame = key.strip_prefix("sound").unwrap_or_default();
                !frame.is_empty() && frame.bytes().all(|b| b.is_ascii_digit())
            })
        })
    };
    assert!(sounds("human_sword_slash") && !sounds("human_blunt_pound"));

    let mut twice = BTreeSet::new();
    for (obj, keys) in &objs {
        let value = |key: &str| keys.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str());
        for (swing, sound) in SOUNDS {
            if let (Some(seq), Some(synth)) = (value(swing), value(sound))
                && sounds(seq)
            {
                twice.insert(format!(
                    "{obj}: {seq} has its sound, and {sound} is {synth}"
                ));
            }
        }
    }
    assert!(
        twice.is_empty(),
        "{} swings sound twice:\n  {}",
        twice.len(),
        twice.into_iter().collect::<Vec<_>>().join("\n  ")
    );
}

/// 2011's wiki, "Template:Barrows repair" (rev 591719): "Barrows equipment does not
/// suffer in performance as it degrades from fully repaired to broken."
#[test]
fn a_barrows_weapon_keeps_its_bonuses_and_swings_as_it_wears_down() {
    let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/647");
    let objs = sections(&content.join("scripts"), "obj");
    let fights = |obj: &str| -> BTreeMap<String, String> {
        let params = [STAB, SLASH, CRUSH, BLOCK, "category", "attackrate"];
        objs[obj]
            .iter()
            .filter(|(k, _)| params.contains(&k.as_str()) || BONUSES.contains(&k.as_str()))
            .cloned()
            .collect()
    };
    for brother in ["ahrim", "dharok", "guthan", "torag", "verac"] {
        let whole = fights(&format!("barrows_{brother}_weapon"));
        assert!(whole.len() > 5, "{brother}'s weapon: {whole:?}");
        for left in [100, 75, 50, 25] {
            let worn = format!("barrows_{brother}_weapon_{left}");
            assert_eq!(fights(&worn), whole, "{worn}");
        }
    }
}

/// The seqs of their own that footage or the stance's frame group shows; the
/// sources are on the objs in `_unpack/all.obj`.
#[test]
fn the_staff_of_light_flagstaff_and_candy_cane_have_their_own_seqs() {
    let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/647");
    let objs = sections(&content.join("scripts"), "obj");
    let want: [(&str, &str, &str); 14] = [
        ("staff_of_light", "category", "weapon_staff"),
        ("staff_of_light", STAB, "seq_15072"),
        ("staff_of_light", SLASH, "seq_15071"),
        ("staff_of_light", BLOCK, "seq_12806"),
        ("redeem_runefestbanner", STAB, "seq_13823"),
        ("redeem_runefestbanner", SLASH, "seq_13823"),
        ("redeem_runefestbanner", CRUSH, "seq_13823"),
        ("redeem_runefestbanner", BLOCK, "seq_13824"),
        ("xmas09_candy_cane", CRUSH, "seq_12662"),
        ("xmas09_candy_cane", BLOCK, "seq_12667"),
        ("staff_of_light", CRUSH, "human_stafforb_pummel"),
        ("rand_staff_45_reward", BLOCK, "human_stafforb_block"),
        // Stand-ins after the gravite staff.
        ("rand_staff_80_reward", BLOCK, "human_stafforb_block"),
        ("rand_catalytic_staff_1_b", BLOCK, "human_stafforb_block"),
    ];
    let wrong: Vec<String> = want
        .iter()
        .filter_map(|&(obj, key, value)| {
            let found = objs[obj].iter().find(|(k, _)| k == key).map(|(_, v)| v);
            (found.map(String::as_str) != Some(value))
                .then(|| format!("{obj}: {key} is {found:?}, want {value}"))
        })
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n  "));
}

/// The third set: footage for the spear and the chinchompas, the rest STAND-INs from
/// the stance's frame group (game files only); sources are on the objs.
#[test]
fn the_spear_chinchompas_vexillum_slings_and_salamanders_swing_and_block_with_their_own() {
    let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/647");
    let objs = sections(&content.join("scripts"), "obj");
    let want: [(&str, &str, &str); 30] = [
        ("godwars_zamorak_spear", STAB, "seq_12006"),
        ("godwars_zamorak_spear", SLASH, "seq_12005"),
        ("chinchompa_captured", BLOCK, "seq_5163"),
        ("chinchompa_big_captured", BLOCK, "seq_5163"),
        ("clan_flag", STAB, "seq_8170"),
        ("clan_flag", SLASH, "seq_8170"),
        ("clan_flag", CRUSH, "seq_8170"),
        ("clan_flag", BLOCK, "seq_8177"),
        ("lumbcat_bow", BLOCK, "seq_14866"),
        ("sling", BLOCK, "seq_14866"),
        ("orange_salamander", STAB, "seq_5247"),
        ("orange_salamander", SLASH, "seq_5247"),
        ("orange_salamander", CRUSH, "seq_5247"),
        ("orange_salamander", "rangeattack_anim", "seq_5247"),
        ("orange_salamander", BLOCK, "seq_1871"),
        ("red_salamander", STAB, "seq_5247"),
        ("red_salamander", SLASH, "seq_5247"),
        ("red_salamander", CRUSH, "seq_5247"),
        ("red_salamander", "rangeattack_anim", "seq_5247"),
        ("red_salamander", BLOCK, "seq_1871"),
        ("black_salamander", STAB, "seq_5247"),
        ("black_salamander", SLASH, "seq_5247"),
        ("black_salamander", CRUSH, "seq_5247"),
        ("black_salamander", "rangeattack_anim", "seq_5247"),
        ("black_salamander", BLOCK, "seq_1871"),
        ("green_salamander", STAB, "seq_5247"),
        ("green_salamander", SLASH, "seq_5247"),
        ("green_salamander", CRUSH, "seq_5247"),
        ("green_salamander", "rangeattack_anim", "seq_5247"),
        ("green_salamander", BLOCK, "seq_1871"),
    ];
    let wrong: Vec<String> = want
        .iter()
        .filter_map(|&(obj, key, value)| {
            let found = objs[obj].iter().find(|(k, _)| k == key).map(|(_, v)| v);
            (found.map(String::as_str) != Some(value))
                .then(|| format!("{obj}: {key} is {found:?}, want {value}"))
        })
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n  "));
}
