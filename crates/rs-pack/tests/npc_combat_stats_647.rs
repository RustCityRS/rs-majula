//! An npc that can be attacked can fight, or is a known gap.
//!
//! An npc without any combat value has the engine's 1 for every level: it hits 15 at most, hardly
//! ever through armour, nearly every blow lands on it, and it never attacks first. For every npc
//! that the map or a script puts in the world, with an Attack option of its own or on a form it
//! takes (`multinpc`), this looks for a combat level or a combat param on the npc that stands
//! there, whose values the engine reads. What has none must be in
//! `npc_combat_stats_647.known.tsv` with a reason, and a listed npc that has them fails too, so the
//! list only shrinks.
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
//! - **Speed.** The wiki's speed is ten less the ticks between two attacks (its Infobox Monster's
//!   manual, revid 592220), so `attackrate` is ten less the speed. Four is the default.
//! - **Aggression.** An npc the wiki has as aggressive without a condition has `cowardly`: it leaves
//!   a player of more than twice its level alone, as on the wiki's Aggressiveness (revid 518180).
//!   What that page has attacking any player has `aggressive_melee`. `huntrange` is the npc's size,
//!   at most 4, as on most npcs that had the mode before.
//!   Hill Giants in the Edgeville resource dungeon and Ice trolls in the Chaos Tunnels do not
//!   attack first on the wiki, but do here: that needs a hunt that knows the place.
//! - Defence bonuses have no source for these and stay 0.
//!
//! ```text
//! cargo test -p rs-pack --test npc_combat_stats_647
//! ```

#![cfg(all(since_647, before_742))]

#[path = "support/npcs_placed_647.rs"]
mod npcs_placed;

use npcs_placed::{Sections, placed, sections, words};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

const KNOWN: &str = "tests/npc_combat_stats_647.known.tsv";
const SOURCES: &str = "tests/npc_combat_stats_647.sources.tsv";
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
const PARAMS: [&str; 11] = [
    "damagetype",
    "attackbonus",
    "strengthbonus",
    "rangebonus",
    "rangeattack",
    "magicattack",
    "stabdefence",
    "slashdefence",
    "crushdefence",
    "magicdefence",
    "rangedefence",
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

/// A combat level or a combat param; `attackrate` alone does not make a fight.
fn can_fight(npcs: &Sections, npc: &str) -> bool {
    npcs[npc].iter().any(|(k, v)| match k.as_str() {
        "attack" | "strength" | "defence" | "ranged" | "magic" => true,
        "param" => {
            let param = v.split(',').next().unwrap();
            PARAMS.contains(&param)
        }
        _ => false,
    })
}

#[test]
fn attackable_npcs_in_the_world_can_fight() {
    let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/647");
    let npcs = sections(&content.join("scripts"), "npc");
    let mut without = BTreeMap::new();
    let mut seen = 0;
    for npc in placed(&content, &npcs) {
        if !npcs.contains_key(&npc) || !attackable(&npcs, &npc) {
            continue;
        }
        seen += 1;
        if !can_fight(&npcs, &npc) {
            let name = value(&npcs, &npc, "name").unwrap_or("no name").to_string();
            let level = value(&npcs, &npc, "vislevel").unwrap_or("none").to_string();
            without.insert(npc, format!("{name}, level {level}"));
        }
    }
    assert!(seen > 1500, "only {seen} attackable npcs in the world read");

    let mut faults = Vec::new();
    for row in fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(KNOWN))
        .unwrap()
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let (npc, reason) = row.split_once('\t').unwrap_or_default();
        assert!(!reason.is_empty(), "{KNOWN}: want npc, reason: {row:?}");
        if without.remove(npc).is_none() {
            faults.push(format!(
                "{npc}: has combat values, or cannot be attacked in the world; remove its row \
                 from {KNOWN}"
            ));
        }
    }
    for (npc, what) in without {
        faults.push(format!("{npc} ({what}): no combat values, hits 15 at most"));
    }
    assert!(
        faults.is_empty(),
        "{} faults (the rule for the values is at the top of this file):\n  {}",
        faults.len(),
        faults.join("\n  ")
    );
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
fn ours(npcs: &Sections, npc: &str, column: &str) -> String {
    let level = |key: &str| value(npcs, npc, key).unwrap_or("1").to_string();
    let bonus = |name: &str| param(npcs, npc, name).unwrap_or("0").to_string();
    match column {
        "life" => level("hitpoints"),
        "attack" | "strength" | "defence" | "ranged" | "magic" => level(column),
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
            let ours = ours(&npcs, npc, column);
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
