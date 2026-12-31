//! Everything a player can shoot or throw is seen leaving the hand: a weapon
//! has its category, an attack and a range, and a missile is the weapon's own
//! or comes from its ammunition.
//!
//! An obj without these fights unarmed or shoots nothing that can be seen,
//! which 647 did with 94 of its 129 ranged weapons, both slings among them.
//! What stays without is in `WITHOUT`, with why; a listed obj that has been
//! completed fails the test, so the list only shrinks.
//!
//! ```text
//! cargo test -p rs-pack --test ranged_647
//! ```

#![cfg(all(since_647, before_742))]

use std::collections::BTreeMap;
use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

/// Obj, and why it has no attack or no missile.
const WITHOUT: [(&str, &str); 15] = [
    (
        "barrows_karil_weapon_broken",
        "broken: it cannot be fought with",
    ),
    ("godwars2_zaryte_bow_0", "broken: it cannot be fought with"),
    ("mourning_paint_gun", "a quest device, not built"),
    ("mud_pie", "no 2011 source for its throw"),
    (
        "green_salamander",
        "salamanders have no styles yet (plan part)",
    ),
    (
        "orange_salamander",
        "salamanders have no styles yet (plan part)",
    ),
    (
        "red_salamander",
        "salamanders have no styles yet (plan part)",
    ),
    (
        "black_salamander",
        "salamanders have no styles yet (plan part)",
    ),
    (
        "salamander_tar_green",
        "salamanders have no styles yet (plan part)",
    ),
    (
        "salamander_tar_orange",
        "salamanders have no styles yet (plan part)",
    ),
    (
        "salamander_tar_red",
        "salamanders have no styles yet (plan part)",
    ),
    (
        "salamander_tar_black",
        "salamanders have no styles yet (plan part)",
    ),
    ("unlitarrow", "has to be lit before it can be shot"),
    ("dragon_unlitarrow", "has to be lit before it can be shot"),
    (
        "xbows_grapple_tip_bolt_mithril_rope",
        "for the grapple shortcuts, not a fight",
    ),
];
const WEAPONS: [&str; 4] = [
    "weapon_bow",
    "weapon_crossbow",
    "weapon_thrown",
    "weapon_javelin",
];
/// The combat button sets (param_686) that only shoot or throw.
const LAYOUTS: [&str; 8] = ["13", "16", "17", "18", "19", "20", "21", "24"];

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

#[test]
fn everything_shot_or_thrown_has_its_attack_and_missile() {
    let scripts = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/647/scripts");
    let objs = sections(&scripts, "obj");
    let spotanims = sections(&scripts, "spotanim");

    let mut wrong = BTreeSet::new();
    let (mut weapons, mut ammunition) = (0, 0);
    for (obj, keys) in &objs {
        let value = |key: &str| keys.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str());
        let category = value("category").unwrap_or_default();
        // a note has no op and is never worn
        if obj.starts_with("cert_") || value("certtemplate").is_some() {
            continue;
        }
        let mut missing = Vec::new();
        match value("wearpos") {
            Some("righthand") => {
                let ranged = WEAPONS.contains(&category)
                    || value("param_686").is_some_and(|l| LAYOUTS.contains(&l))
                    || (749..775).any(|p| value(&format!("param_{p}")) == Some("ranged"));
                if !ranged {
                    continue;
                }
                weapons += 1;
                if !WEAPONS.contains(&category) {
                    missing.push("category");
                }
                if value("rangeattack_anim").is_none() {
                    missing.push("rangeattack_anim");
                }
                if value("attackrange").is_none() {
                    missing.push("attackrange");
                }
                // bows and crossbows take theirs from the ammunition
                if matches!(category, "weapon_thrown" | "weapon_javelin")
                    && value("proj_travel").is_none()
                {
                    missing.push("proj_travel");
                }
            }
            Some("quiver") => {
                ammunition += 1;
                if value("proj_travel").is_none() {
                    missing.push("proj_travel");
                }
                if matches!(category, "arrows" | "ogre_arrows") && value("proj_launch").is_none() {
                    missing.push("proj_launch");
                }
            }
            _ => continue,
        }
        for param in ["proj_travel", "proj_launch", "proj_launch_double"] {
            if let Some(name) = value(param) {
                assert!(
                    spotanims.contains_key(name),
                    "{obj}: {param} {name} is no spotanim"
                );
            }
        }
        let listed = WITHOUT.iter().any(|(name, _)| name == obj);
        match (missing.is_empty(), listed) {
            (false, false) => wrong.insert(format!("{obj}: no {}", missing.join(", "))),
            (true, true) => wrong.insert(format!("{obj}: complete, take it off WITHOUT")),
            _ => false,
        };
    }
    assert!(
        weapons >= 230 && ammunition >= 230,
        "only {weapons} weapons and {ammunition} ammunition read"
    );
    assert!(
        wrong.is_empty(),
        "{} of {weapons} weapons and {ammunition} ammunition:\n  {}",
        wrong.len(),
        wrong.into_iter().collect::<Vec<_>>().join("\n  ")
    );
}

/// Weapons with their own missile in cache 786: the worn model, then the launch and flight
/// spotanims that draw that same model, each with the spotanim's model.
const OWN: [(&str, (&str, &str), (&str, &str)); 2] = [
    // Morrigan's javelin
    (
        "model_42613",
        ("morrigans_javelin_launch", "model_42658"),
        ("morrigans_javelin_travel", "model_42567"),
    ),
    // Morrigan's throwing axe (the flight model is the axe spinning)
    (
        "model_42611",
        ("morrigans_taxe_launch", "model_42659"),
        ("morrigans_taxe_travel", "model_42575"),
    ),
];

#[test]
fn a_weapon_with_its_own_missile_uses_it() {
    let scripts = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/647/scripts");
    let objs = sections(&scripts, "obj");
    let spotanims = sections(&scripts, "spotanim");

    let mut wrong = BTreeSet::new();
    for (worn, launch, travel) in OWN {
        for (spotanim, model) in [launch, travel] {
            let found = spotanims
                .get(spotanim)
                .and_then(|keys| keys.iter().find(|(k, _)| k == "model"));
            if found.is_none_or(|(_, v)| v != model) {
                wrong.insert(format!("{spotanim}: not the spotanim of {model}"));
            }
        }
        let mut weapons = 0;
        for (obj, keys) in &objs {
            let value = |key: &str| keys.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str());
            let own = value("manwear") == Some(worn) && value("proj_travel").is_some();
            weapons += usize::from(own);
            for (param, spotanim) in [("proj_launch", launch.0), ("proj_travel", travel.0)] {
                // theirs on them, and on nothing else
                if own != (value(param) == Some(spotanim)) {
                    let has = value(param).unwrap_or("nothing");
                    wrong.insert(format!("{obj}: {param} is {has}"));
                }
            }
        }
        assert!(weapons > 0, "nothing wears {worn}");
    }
    assert!(
        wrong.is_empty(),
        "{} wrong:\n  {}",
        wrong.len(),
        wrong.into_iter().collect::<Vec<_>>().join("\n  ")
    );
}

/// Ammunition whose own missile is told by its name: Dungeoneering arrows by tier and poison,
/// sacred clay arrows by class, Treasure Trails god arrows, adamant javelins, brutal arrows. Each launch and
/// flight is the named spotanim at its id in cache 786.
#[test]
fn ammunition_with_its_own_missile_uses_it() {
    let scripts = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/647/scripts");
    let objs = sections(&scripts, "obj");
    let pack = fs::read_to_string(scripts.join("../pack/spotanim.pack")).unwrap();
    let ids: BTreeMap<&str, u32> = pack
        .lines()
        .filter_map(|line| line.split_once('='))
        .map(|(id, name)| (name, id.parse().unwrap()))
        .collect();

    // obj, param, spotanim id, spotanim name
    let mut want: Vec<(String, &str, u32, String)> = Vec::new();
    for tier in 1..=11 {
        for (poison, base, suffixes) in [
            ("", 2466, &["", "_b"][..]),
            (
                "_p",
                2488,
                &["_p", "_pp", "_ppp", "_p_b", "_pp_b", "_ppp_b"][..],
            ),
        ] {
            let id = base + 2 * (tier - 1);
            let name = format!("rand_arrow_{tier}{poison}");
            for suffix in suffixes {
                let obj = format!("rand_arrow_{tier}{suffix}");
                want.push((obj.clone(), "proj_launch", id, format!("{name}_launch")));
                want.push((obj, "proj_travel", id + 1, format!("{name}_travel")));
            }
        }
    }
    for (god, launch, double, travel) in [
        ("guthix", 95, 124, 98),
        ("saradomin", 96, 125, 99),
        ("zamorak", 97, 126, 100),
    ] {
        let obj = format!("trail_{god}_arrow");
        for (param, id, part) in [
            ("proj_launch", launch, "launch"),
            ("proj_launch_double", double, "double_launch"),
            ("proj_travel", travel, "travel"),
        ] {
            want.push((obj.clone(), param, id, format!("{obj}_{part}")));
        }
    }
    for class in 1..=5 {
        let name = format!("sc_arrow_{class}");
        let sets = (1..=5).map(|set| format!("sc_arrows{class}_set{set}"));
        for obj in sets.chain([name.clone()]) {
            want.push((
                obj.clone(),
                "proj_launch",
                1871 + class,
                format!("{name}_launch"),
            ));
            want.push((obj, "proj_travel", 1876 + class, format!("{name}_travel")));
        }
    }
    for obj in [
        "adamant_javelin_p",
        "adamant_javelin__p_5646",
        "adamant_javelin__p_5652",
    ] {
        for (param, part) in [("proj_launch", "launch"), ("proj_travel", "travel")] {
            let name = format!("adamant_javelin_{part}");
            let id = ids[name.as_str()];
            want.push((obj.to_string(), param, id, name));
        }
    }

    // The brutals are blunt: 2011 wiki "Brutal arrows", rev 523793, has every tier look alike.
    for tier in [
        "bronze", "iron", "steel", "black", "mithril", "adamant", "rune",
    ] {
        let obj = format!("zogre_brutal_{tier}");
        for (param, id, part) in [
            ("proj_launch", 403, "launch"),
            ("proj_travel", 404, "travel"),
        ] {
            want.push((obj.clone(), param, id, format!("blunt_arrow_{part}")));
        }
    }

    let mut wrong = BTreeSet::new();
    // only ogre arrows fly the ogre arrow
    for (obj, keys) in &objs {
        let has = |k: &str, v: &str| keys.iter().any(|(key, value)| key == k && value == v);
        if has("proj_travel", "ogre_arrow_travel") && !has("category", "ogre_arrows") {
            wrong.insert(format!("{obj}: borrows ogre_arrow_travel"));
        }
    }
    for (obj, param, id, name) in want {
        let has = objs
            .get(&obj)
            .and_then(|keys| keys.iter().find(|(k, _)| k == param))
            .map(|(_, v)| v.as_str());
        if has != Some(name.as_str()) {
            wrong.insert(format!("{obj}: {param} is {}", has.unwrap_or("nothing")));
        }
        if ids.get(name.as_str()) != Some(&id) {
            wrong.insert(format!("{name}: not spotanim {id}"));
        }
    }
    assert!(
        wrong.is_empty(),
        "{} wrong:\n  {}",
        wrong.len(),
        wrong.into_iter().collect::<Vec<_>>().join("\n  ")
    );
}
