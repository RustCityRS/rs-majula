//! An npc that can be attacked can fight, or is a known gap.
//!
//! A level that is not written is the engine's 1: such an npc hits 15 at most, hardly ever through
//! armour, and nearly every blow lands on it. Every npc that the map or a script puts in the world,
//! with an Attack option of its own or on a form it takes (`multinpc`), must
//!
//! - have attack, strength and defence written, and the Ranged or Magic level where its damage type
//!   is one of those, or a reason in `npc_combat_stats_647.known.tsv`;
//! - have levels and life points that give the combat level shown on it by the formula below, or a
//!   reason and source in `npc_combat_stats_647.levels.tsv`;
//! - say what it leaves, with `death_drop` or a death script of its own, or have a row in
//!   `npc_combat_stats_647.drops.tsv`: the default is plain bones.
//!
//! A listed npc that no longer has the fault fails too, so the lists only shrink.
//!
//! # Where the values in `all.npc` come from
//!
//! Lost City's configs (`content/291`, else `content/289`) hold real attack, strength and defence
//! levels, bonuses, damage types and poison. A monster they have under its name at its combat level
//! has theirs, with the 2011 wiki's max hit, speed and aggression where it gives them. The
//! Cockatrice (37) is left out: its row there is the Bloodveld's (76). Lost City's life points stay
//! where they give the combat level and the wiki's do not, until a second dated source has the
//! wiki's; the wiki's number is in the comment. `npc_combat_stats_647.sources.tsv` has every number
//! that has a source, and the second test here compares them.
//!
//! For the others the 2011 wiki gives combat level, life points, max hit, speed and aggression, not
//! the levels. Those are marked STAND-IN and follow this rule:
//!
//! - **Levels.** Attack, strength and defence are the same number, the one for which the combat
//!   level formula, rounded down, gives the npc's combat level:
//!   `(defence + life points / 10) / 4 + 0.325 * (attack + strength)`. A monster the wiki has
//!   fighting with Ranged or Magic has that level too.
//! - **Max hit.** `npc_melee_maxhit` gives `((strength + 9) * (strengthbonus + 64) + 320) / 64`.
//!   `strengthbonus` makes that the wiki's max hit exactly; where no whole bonus does, strength
//!   moves by as little as it can and attack by as much the other way. Without a max hit on the
//!   wiki there is no bonus.
//!   Jagex's own bonus (cache of 7 Nov 2012) comes before a worked one, where Lost City or our
//!   old value agrees with it or the levels are a stand-in. A max hit that then differs from the
//!   wiki is left open (`// OPEN:` in the npc's config), not bent.
//! - **Speed.** The wiki's speed is ten less the ticks between two attacks (its Infobox Monster's
//!   manual, revid 592220), so `attackrate` is ten less the speed. Four is the default.
//! - **Aggression.** An npc the wiki has as aggressive without a condition has `cowardly`: it leaves
//!   a player of more than twice its level alone, as on the wiki's Aggressiveness (revid 518180).
//!   What that page has attacking any player has `aggressive_melee`. `huntrange` is the npc's size,
//!   at most 4, as on most npcs that had the mode before.
//!   Hill Giants and Ice trolls have `cowardly_but_peaceful_place`, `cowardly` but for the places
//!   where the wiki has them peaceful (npc/scripts/peaceful_places.rs2).
//! - Defence bonuses have no source for these and stay 0.
//!
//! Attack ticks and strength bonus are also held against Jagex's own params in cache 742
//! (7 Nov 2012, the last game before the Evolution of Combat), which cache 786 does not have:
//! `param_14` is the ticks (no line: 4), `param_641` ten times the strength bonus. The named
//! params beside them in content/742 are our own copies. `.cache742.tsv` holds the raw ones (the
//! gate's checkout has no content/742); an npc is matched by debugname and name. Those that differ are in the `.jagex.tsv` list.
//!
//! ```text
//! cargo test -p rs-pack --test npc_combat_stats_647
//! ```

#![cfg(all(since_647, before_742))]

#[path = "support/npcs_placed_647.rs"]
mod npcs_placed;

use npcs_placed::{Sections, placed, sections, words};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

const KNOWN: &str = "tests/npc_combat_stats_647.known.tsv";
const LEVELS: &str = "tests/npc_combat_stats_647.levels.tsv";
const DROPS: &str = "tests/npc_combat_stats_647.drops.tsv";
const SOURCES: &str = "tests/npc_combat_stats_647.sources.tsv";
/// The rows of each list. Lower a number with each row removed; never raise one.
const KNOWN_ROWS: usize = 14;
const LEVELS_ROWS: usize = 175;
const DROPS_ROWS: usize = 907;
const JAGEX: &str = "tests/npc_combat_stats_647.jagex.tsv";
const CACHE_742: &str = "tests/npc_combat_stats_647.cache742.tsv";
const JAGEX_ROWS: usize = 436;
const COLUMNS: [&str; 18] = [
    "npc",
    "life",
    "attack",
    "strength",
    "defence",
    "hit",
    "ticks",
    "first",
    "ranged",
    "magic",
    "attackbonus",
    "stabdefence",
    "slashdefence",
    "crushdefence",
    "magicdefence",
    "rangedefence",
    "type",
    "sources",
];
fn value<'a>(npcs: &'a Sections, npc: &str, key: &str) -> Option<&'a str> {
    let (_, value) = npcs[npc].iter().find(|(k, _)| k == key)?;
    Some(value)
}

fn has_attack(npcs: &Sections, npc: &str) -> bool {
    npcs[npc]
        .iter()
        .any(|(k, v)| k.len() == 3 && k.starts_with("op") && v.eq_ignore_ascii_case("attack"))
}

/// The npc itself or a form it takes can be attacked.
fn attackable(npcs: &Sections, npc: &str) -> bool {
    has_attack(npcs, npc)
        || npcs[npc]
            .iter()
            .filter(|(k, _)| k.starts_with("multi"))
            .flat_map(|(_, v)| words(v))
            .any(|form| npcs.contains_key(form) && has_attack(npcs, form))
}

/// Attack, strength and defence, and the Ranged or Magic level where its damage type is one of
/// those. A level that is not written is the engine's 1, so one key or param is not enough: the
/// Wild dog had `damagetype` alone.
fn can_fight(npcs: &Sections, npc: &str) -> bool {
    let has = |key: &str| value(npcs, npc, key).is_some();
    let style = match param(npcs, npc, "damagetype") {
        Some("^ranged_style") => has("ranged"),
        Some("^magic_style") => has("magic"),
        _ => true,
    };
    style && has("attack") && has("strength") && has("defence")
}

/// The npcs that stand in the world and can be attacked.
fn monsters(content: &Path, npcs: &Sections) -> BTreeSet<String> {
    let monsters: BTreeSet<String> = placed(content, npcs)
        .into_iter()
        .filter(|npc| npcs.contains_key(npc) && attackable(npcs, npc))
        .collect();
    assert!(
        monsters.len() > 1500,
        "only {} attackable npcs in the world read",
        monsters.len()
    );
    monsters
}

/// The name and combat level a player sees.
fn what(npcs: &Sections, npc: &str) -> String {
    let name = value(npcs, npc, "name").unwrap_or("no name");
    let level = value(npcs, npc, "vislevel").unwrap_or("none");
    format!("{name}, level {level}")
}

/// Holds the found npcs against a known list of `npc<TAB>reason` rows. A found npc without a row
/// fails, and so does a row whose npc is no longer found. `rows` is the list's length, held here so
/// that a new row does not pass by itself.
fn hold(mut found: BTreeMap<String, String>, known: &str, rows: usize) {
    let mut faults = Vec::new();
    let total = found.len();
    let list = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(known)).unwrap();
    let listed = list
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .count();
    if listed != rows {
        faults.push(format!(
            "{known} has {listed} rows, not {rows}: it can only shrink"
        ));
    }
    for row in list
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let (npc, reason) = row.split_once('\t').unwrap_or_default();
        assert!(!reason.is_empty(), "{known}: want npc, reason: {row:?}");
        if found.remove(npc).is_none() {
            faults.push(format!("{npc}: no longer so; remove its row from {known}"));
        }
    }
    for (npc, fault) in found {
        faults.push(format!("{npc} {fault}"));
    }
    assert!(
        faults.is_empty(),
        "{} faults ({total} npcs found; the rule for the values is at the top of this file):\n  {}",
        faults.len(),
        faults.join("\n  ")
    );
}

#[test]
fn attackable_npcs_in_the_world_can_fight() {
    let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/647");
    let npcs = sections(&content.join("scripts"), "npc");
    let found = monsters(&content, &npcs)
        .into_iter()
        .filter(|npc| !can_fight(&npcs, npc))
        .map(|npc| {
            let fault = format!("({}): a combat level is not written", what(&npcs, &npc));
            (npc, fault)
        })
        .collect();
    hold(found, KNOWN, KNOWN_ROWS);
}

/// The combat level of the formula at the top of this file, from what `all.npc` writes.
fn combat_level(npcs: &Sections, npc: &str) -> i32 {
    let level = |key: &str| -> i32 { value(npcs, npc, key).map_or(1, |v| v.parse().unwrap()) };
    // In thousandths: 0.325 is 325 and a quarter is 250.
    (250 * (level("defence") + level("hitpoints") / 10)
        + 325 * (level("attack") + level("strength")))
        / 1000
}

/// What `all.npc` says of a monster's levels must give the combat level a player sees on it.
#[test]
fn combat_levels_give_the_combat_level_shown() {
    let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/647");
    let npcs = sections(&content.join("scripts"), "npc");
    let mut found = BTreeMap::new();
    for npc in monsters(&content, &npcs) {
        let Some(shown) = value(&npcs, &npc, "vislevel").and_then(|v| v.parse::<i32>().ok()) else {
            continue;
        };
        // Without levels the npc is the other test's.
        let level = combat_level(&npcs, &npc);
        if shown > 0 && level != shown && can_fight(&npcs, &npc) {
            let fault = format!("({}): its levels give {level}", what(&npcs, &npc));
            found.insert(npc, fault);
        }
    }
    hold(found, LEVELS, LEVELS_ROWS);
}

/// The npcs and categories that have their own death script.
fn death_scripts(dir: &Path, out: &mut BTreeSet<String>) {
    for entry in fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            death_scripts(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs2") {
            let text = String::from_utf8_lossy(&fs::read(path).unwrap()).into_owned();
            out.extend(text.lines().filter_map(|line| {
                let rest = line.strip_prefix("[ai_queue3,")?;
                Some(rest.split_once(']')?.0.trim().to_string())
            }));
        }
    }
}

/// `death_drop` is bones when it is not written, and the default death gives it. A monster without
/// its own death script must say what it leaves, so that bones are a decision.
#[test]
fn what_a_monster_leaves_is_written() {
    let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/647");
    let npcs = sections(&content.join("scripts"), "npc");
    let mut scripts = BTreeSet::new();
    death_scripts(&content.join("scripts"), &mut scripts);
    assert!(scripts.len() > 300, "the death scripts are not read");
    let found = monsters(&content, &npcs)
        .into_iter()
        .filter(|npc| {
            param(&npcs, npc, "death_drop").is_none()
                && !scripts.contains(npc)
                && value(&npcs, npc, "category").is_none_or(|c| !scripts.contains(&format!("_{c}")))
        })
        .map(|npc| {
            let fault = format!("({}): leaves bones by default", what(&npcs, &npc));
            (npc, fault)
        })
        .collect();
    hold(found, DROPS, DROPS_ROWS);
}

/// A value of an npc's `param=<name>,<value>`.
fn param<'a>(npcs: &'a Sections, npc: &str, name: &str) -> Option<&'a str> {
    let mut params = npcs[npc].iter().filter(|(k, _)| k == "param");
    params.find_map(|(_, v)| v.strip_prefix(name)?.strip_prefix(','))
}

/// `npc_melee_maxhit`: the level plus 9 times the bonus plus 64, plus 320, over 64.
fn max_hit(strength: i32, bonus: i32) -> i32 {
    ((strength + 9) * (bonus + 64) + 320) / 64
}

/// The value `all.npc` gives an npc for a column of the table.
fn ours(npcs: &Sections, npc: &str, column: &str, ranged: bool) -> String {
    let level = |key: &str| value(npcs, npc, key).unwrap_or("1").to_string();
    let bonus = |name: &str| param(npcs, npc, name).unwrap_or("0").to_string();
    match column {
        "life" => level("hitpoints"),
        "attack" | "strength" | "defence" | "ranged" | "magic" => level(column),
        // `npc_ranged_maxhit` is the same formula over the Ranged level and bonus.
        "hit" if ranged => {
            let level = level("ranged").parse().unwrap();
            max_hit(level, bonus("rangebonus").parse().unwrap()).to_string()
        }
        "hit" => {
            let strength = level("strength").parse().unwrap();
            max_hit(strength, bonus("strengthbonus").parse().unwrap()).to_string()
        }
        "ticks" => param(npcs, npc, "attackrate").unwrap_or("4").to_string(),
        "first" => match value(npcs, npc, "huntmode") {
            Some(_) => "yes".to_string(),
            None => "no".to_string(),
        },
        "type" => {
            let style = param(npcs, npc, "damagetype").unwrap_or("^crush_style");
            style.replace('^', "").replace("_style", "")
        }
        _ => bonus(column),
    }
}

/// Every value a source gives, against `all.npc`. The table is made from the 2011 wiki's pages and
/// Lost City's configs, not from `all.npc`; `-` is a value without a source. `first` is whether it
/// attacks first, `type` its damage type. Lost City's levels stay as they are, so from strength 56,
/// where one bonus is more than one life point, the max hit may be 1 off.
#[test]
fn combat_values_are_those_of_their_sources() {
    let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/647");
    let npcs = sections(&content.join("scripts"), "npc");
    let table = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(SOURCES)).unwrap();
    let mut rows = table.lines();
    let columns: Vec<&str> = rows.next().unwrap().split('\t').collect();
    assert_eq!(columns, COLUMNS);
    let (mut faults, mut checked) = (Vec::new(), 0);
    for row in rows {
        let cells: Vec<&str> = row.split('\t').collect();
        assert_eq!(cells.len(), columns.len(), "{SOURCES}: {row:?}");
        let (npc, sources) = (cells[0], cells[cells.len() - 1]);
        if !npcs.contains_key(npc) {
            faults.push(format!("{npc}: no such npc"));
            continue;
        }
        for (column, want) in columns.iter().zip(&cells).skip(1) {
            if *column == "sources" || *want == "-" {
                continue;
            }
            checked += 1;
            // cells[16]: the damage type.
            let ours = ours(&npcs, npc, column, cells[16] == "ranged");
            // cells[3]: Lost City's strength.
            let near = *column == "hit"
                && cells[3].parse().is_ok_and(|strength: i32| strength > 55)
                && (ours.parse::<i32>().unwrap() - want.parse::<i32>().unwrap()).abs() <= 1;
            if ours != *want && !near {
                faults.push(format!("{npc}: {column} is {ours}, not {want} ({sources})"));
            }
        }
    }
    assert!(checked > 3800, "only {checked} values checked");
    assert!(
        faults.is_empty(),
        "{} values differ from their source:\n  {}",
        faults.len(),
        faults.join("\n  ")
    );
}

#[test]
fn attack_ticks_and_strength_bonus_are_those_of_cache_742() {
    let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/647");
    let npcs = sections(&content.join("scripts"), "npc");
    let table = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(CACHE_742)).unwrap();
    let jagex: BTreeMap<&str, (&str, &str)> = table
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|row| {
            let mut cells = row.split('\t');
            let mut cell = || cells.next().unwrap();
            (cell(), (cell(), cell()))
        })
        .collect();
    let (mut found, mut matched) = (BTreeMap::new(), 0);
    for npc in monsters(&content, &npcs) {
        let Some(&(ticks, strength)) = jagex.get(npc.as_str()) else {
            continue;
        };
        matched += 1;
        let mut faults = Vec::new();
        let have = ours(&npcs, &npc, "ticks", false);
        if have != ticks {
            faults.push(format!("attack ticks {have}, Jagex 2012 has {ticks}"));
        }
        if strength != "-" {
            let theirs: i32 = strength.parse().unwrap();
            let bonus = param(&npcs, &npc, "strengthbonus").unwrap_or("0");
            if bonus.parse::<i32>().unwrap() * 10 != theirs {
                let theirs = f64::from(theirs) / 10.0;
                faults.push(format!("strength bonus {bonus}, Jagex 2012 has {theirs}"));
            }
        }
        if !faults.is_empty() {
            found.insert(npc, faults.join("; "));
        }
    }
    assert!(matched > 1500, "only {matched} npcs matched in cache 742");
    hold(found, JAGEX, JAGEX_ROWS);
}
